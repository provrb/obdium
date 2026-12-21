"""Builds maker-readings.sqlite from OBDb's vehicle definitions.

    python import_maker_readings.py <folder>

<folder> holds one file per OBDb repository, named after it, e.g.
Toyota-Camry.json, from
https://raw.githubusercontent.com/OBDb/Toyota-Camry/main/signalsets/v3/default.json

OBDb (github.com/OBDb) is licensed under CC BY-SA 4.0, and so is the file
this makes. Preferences > About > Licences carries the credit.

Left out: requests that need a special diagnostic mode, cars that don't talk
CAN, raw bytes, and anything that identifies the car (VIN, serial numbers).

- request: what is sent, and the addresses it uses
- signal: one reading in a reply, and how to work it out
- car, car_signal: which cars have it, how sure that is, for which model
  years it is confirmed and for which it is meant (bit 0 is 1996, NULL is
  every year). A car can have two ways to work out the same bits, each for
  its own years.
- common: which readings are the plain ones every car shares, like the
  transmission temperature
"""

import json
import math
import re
import sqlite3
import sys
from collections import defaultdict
from pathlib import Path

YEARS = range(1996, 2028)
CONFIRMED, OTHER_MODEL, RELATED_MAKE, UNCONFIRMED = range(4)

RAW = re.compile(r"\braw\b|\bbyte\b|\breserved\b|\bunknown\b", re.I)
IDENTITY = re.compile(r"\bvin\b|serial n|identification number|part number", re.I)

# Spelled as backend/src/scalar.rs does where it has the unit, so the user's
# unit preferences apply.
UNITS = {
    "celsius": "°C", "fahrenheit": "°F", "percent": "%", "kilopascal": "kPa", "psi": "PSI",
    "bars": "bar", "volts": "V", "millivolts": "mV", "amps": "A", "milliamps": "mA",
    "ampereHours": "Ah", "kilowatts": "kW", "watts": "W", "kilowattHours": "kWh",
    "kilometers": "km", "miles": "mi", "meters": "m", "centimeters": "cm", "millimeters": "mm",
    "kilometersPerHour": "km/h", "milesPerHour": "mph", "metersPerSecond": "m/s", "rpm": "RPM",
    "degrees": "°", "radians": "rad", "seconds": "s", "minutes": "mins", "hours": "h",
    "milliseconds": "ms", "days": "days", "months": "months", "years": "years",
    "newtonMeters": "Nm", "hertz": "Hz", "ohms": "Ω", "milliohms": "mΩ", "kiloohms": "kΩ", "megaohms": "MΩ",
    "liters": "L", "gallons": "gal", "litersPerHour": "L/h", "grams": "g", "kilograms": "kg",
    "gramsPerSecond": "g/s", "kilogramsPerHour": "kg/h", "gramsPerLiter": "g/L",
    "milligramsPerStroke": "mg/stroke", "metersPerSecondSquared": "m/s²", "gravity": "G",
    "kilowattHoursPer100Kilometers": "kWh/100 km", "kilowattHoursPer100Miles": "kWh/100 mi",
    "scalar": "", "unknown": "", "normal": "", "coulombs": "C", "joules": "J",
}
NO_YES, OFF_ON = {"0": "No", "1": "Yes"}, {"0": "Off", "1": "On"}
BOOLEAN = {
    "noyes": NO_YES, "yesno": {"0": "Yes", "1": "No"},
    "offon": OFF_ON, "onoff": {"0": "On", "1": "Off"},
}

MAKES = {
    "Land": "Land Rover", "Mercedes": "Mercedes-Benz", "Alfa": "Alfa Romeo", "Aston": "Aston Martin",
    "Seat": "SEAT", "Rolls": "Rolls-Royce", "VauxhallOpel": "Vauxhall / Opel", "Citroen": "Citroën", "Skoda": "Škoda",
    "FIAT": "Fiat", "INFINITI": "Infiniti", "NissanInfiniti": "Nissan / Infiniti",
}
HYPHEN = re.compile(
    r"\b(F|E|CX|HR|CR|MX|BR|CH|C|X|S|ZR|UX|NX|RX|e|T) "
    r"(?=(\d|V\b|Z\b|R\b|tron|HR\b|Cross|Class|Type|Series))"
)


def car_of(repository):
    """("Toyota", "Camry"), or an empty model for a whole make."""
    make, _, model = repository.partition("-")
    if make in ("Land", "Alfa", "Aston", "Rolls") and model:
        model = model.partition("-")[2]
    if make == "Mercedes" and model.startswith("Benz"):
        model = model[4:].lstrip("-")
    return MAKES.get(make, make), HYPHEN.sub(lambda m: m[1] + "-", model.replace("-", " "))


def applies(rule, year):
    """Whether an OBDb year filter covers `year`. Its decoder's rules."""
    if not rule:
        return False
    first, last = rule.get("from"), rule.get("to")
    if year in (rule.get("years") or []):
        return True
    if first is not None and last is not None:
        return first <= year <= last if first <= last else year >= first or year <= last
    if first is not None:
        return year >= first
    return last is not None and year <= last


def hexadecimal(text, length):
    text = text.upper()
    if not re.fullmatch(f"[0-9A-F]{{{length}}}", text):
        raise ValueError(text)
    return text


def addresses(command):
    """(send to, answers from, extended address, tester), as full CAN ids: 3
    digits for 11 bit, 8 for 29 bit. None if the reply's id isn't known."""
    to, reply = command["hdr"].upper(), (command.get("rax") or "").upper()
    extended, tester = command.get("eax"), command.get("tst")
    extended = hexadecimal(extended, 2) if extended else ""
    if len(to) == 3:
        hexadecimal(to, 3)
        if not reply and "7E0" <= to <= "7E7":
            reply = f"{int(to, 16) + 8:03X}"
        if to == "7DF" or len(reply) != 3:
            return None
        return to, hexadecimal(reply, 3), extended, hexadecimal(tester, 2) if tester else ""
    if len(to) != 4 or extended:
        return None
    priority = hexadecimal(command.get("pri") or "18", 2)
    tester = hexadecimal(tester or "F1", 2)
    if len(reply) <= 2 and to[:2] in ("DA", "DB"):
        if not reply and to[:2] == "DB":
            return None
        reply = f"{priority}DA{tester}{reply or to[2:]}"
    elif len(reply) == 6:
        reply = priority + reply
    if len(reply) != 8:
        return None
    return priority + hexadecimal(to, 4) + tester, hexadecimal(reply, 8), "", tester


def plain(text):
    text = re.sub(r"[\u200b-\u200f\u2028-\u202e\ufeff]", "", text)
    return re.sub(r"\s+", " ", text).strip()


def decoding(fmt):
    """The columns that turn bits into a value, or None if it can't be."""
    length, first = fmt["len"], fmt.get("bix", 0)
    if not 1 <= length <= 32 or first < 0:
        return None
    states, unit = None, fmt.get("unit")
    if "map" in fmt:
        states = {}
        for raw, state in fmt["map"].items():
            # Short codes like PARK read better as their description.
            text = state if isinstance(state, str) else state.get("description") or state["value"]
            states[str(int(raw))] = plain(str(text)).capitalize() if str(text).isupper() else plain(str(text))
        unit = ""
    elif unit in BOOLEAN:
        states, unit = BOOLEAN[unit], ""
    elif unit in UNITS:
        unit = UNITS[unit]
    else:
        return None
    mul, div = fmt.get("mul", 1), fmt.get("div", 1)
    if not div:
        return None
    step = abs(mul / div) or 1
    decimals = 0 if states else max(0, min(3, math.ceil(-math.log10(step) - 1e-9)))
    low, high = fmt.get("min", 0), fmt.get("max", 0)
    if high <= low:
        low = high = None
    return (
        first, length, int(fmt.get("blsb", False)), int(fmt.get("sign", False)),
        mul, div, fmt.get("add", 0), low, high, fmt.get("nullmin"), fmt.get("nullmax"),
        unit, decimals, json.dumps(states, ensure_ascii=False, separators=(",", ":")) if states else None,
    )


def words(states):
    """Words for a reading's values, as SQL that sets them."""
    text = json.dumps({str(raw): word for raw, word in states.items()}, separators=(",", ":"))
    return "unit = '', decimals = 0, states = '" + text.replace("'", "''") + "'"


ORDINALS = ["1st", "2nd", "3rd", *(f"{n}th" for n in range(4, 11))]
FORWARD = dict(enumerate(ORDINALS, 1))

# Where the replies recorded in OBDb's own test cases show that a definition
# is wrong, or what its values mean. Each is (which signals, what to set, why).
CORRECTIONS = [
    (
        "code IN ('221941', '2219D4') AND to_id = '7E2' AND unit = 'RPM' AND div = 4",
        "div = 8, low = -4096, high = 4095.875",
        "Idling, a 2024 Terrain sends 188A to 189A: 786 rpm, not 1571. A 2018 Encore does the same.",
    ),
    (
        "code = '221942' AND to_id = '7E2' AND unit = 'RPM' AND length = 8",
        "length = 16, div = 8, high = 8191.875",
        "The reply has two bytes. At a quarter of an rpm a 2015 Silverado 2500 would do 250 km/h.",
    ),
    (
        "code = '221942' AND to_id = '14DA18F1' AND unit = 'RPM' AND div = 4",
        "div = 8, low = -4096, high = 4095.875",
        "As above: a 2026 Silverado 2500 would do 200 km/h.",
    ),
    (
        "code = '2219A1' AND to_id = '7E2' AND name = 'Gear ratio' AND div = 1",
        "div = 64, decimals = 2, high = 3.984375, null_low = 0, null_high = 3.984375",
        "40 is 1.00, and the rest are the ratios of each car's gears. First gear can be too high to fit.",
    ),
    (
        "code = '221145' AND unit = 'mV' AND mul = 1 AND div = 1",
        "mul = 1132, div = 255, high = 1132",
        "Warm sensors stop at 200 to 220 of 255. They make about 0.9 V, and GM gives 0 to 1132 mV.",
    ),
    (
        "code = '22115C' AND unit = 'PSI' AND plus = -21.6",
        "null_low = -14.7",
        "Less than a vacuum. Cars without the sensor, like the 1.4 Encore, always send 00.",
    ),
    (
        "code = '222344' AND unit = 'kPa'",
        "null_low = 0",
        "Absolute, so with the engine off it is the air's 90 or so. Cars without the sensor send 00.",
    ),
    (
        "code = '22232C' AND unit = '°C' AND plus = -40",
        "null_low = -39, null_high = 85",
        "A 2018 Encore sends 00, 01 and 98 here: -40, -39 and 112 °C outside.",
    ),
    (
        "code = '22199A' AND length = 8 AND states IS NULL AND name LIKE 'Current gear%'",
        words({**FORWARD, 1: "1st, or not driving"}),
        "The forward gear it has picked, wherever the lever is. A 2024 Terrain standing in park sends 01.",
    ),
    (
        "code = '223201' AND length = 8 AND states IS NULL AND name LIKE 'Current gear%'",
        words({0: "No forward gear", **FORWARD}),
        "The same Terrain sends 00 here.",
    ),
    (
        "code = '221B30' AND length = 8 AND states IS NULL AND name = 'Current gear'",
        "plus = 0, low = 0, high = 255, " + words({1: "Neutral", 2: "Park", 3: "Reverse", **{n + 3: f"Drive, {gear} gear" for n, gear in FORWARD.items()}}),
        "OBDb has the words for the CT4 and others. The rest send the same 01 to 0D, and that Terrain 02.",
    ),
    (
        "code = '221124' AND length = 8 AND name = 'Brake pedal position circuit signal'",
        "first = 4, length = 1, high = 1, name = 'Brake pedal', " + words({0: "Released", 1: "Pressed"}),
        "Transmissions send 00 or 08, and engines 51 or DD and FD. At a steady speed it is 00 and 51.",
    ),
    (
        "code = '22207E' AND name = 'Ignition power mode'",
        words({0: "Off", 1: "Accessory", 2: "On", 3: "Starting"}),
        "GM's power modes. Every car that was driving sends 02.",
    ),
    (
        "code = '222020' AND length = 8 AND name = 'MIL status'",
        words({0: "Off", **{raw: f"Not off (code {raw})" for raw in (64, 128, 160, 192)}}),
        "Only 00 is sure.",
    ),
    ("code = '22199A' AND name = 'Current gear, variant 2'", "name = 'Current gear, transmission'", "Says which is which."),
    ("code = '223201' AND name = 'Current gear, variant 3'", "name = 'Current gear, engine computer'", "As above."),
    ("code = '222862' AND unit = '' AND name = 'Transmission pressure'", "name = 'Transmission pressure (unit unknown)'", ""),
    (
        "code = '222002' AND to_id = '7E2' AND name = 'Longitudinal acceleration' AND first = 8 AND length = 16",
        "first = 0, mul = 1, div = 627.6, low = -52.21, high = 52.21",
        "The third byte is only ever 00 or 01. E-Class replies move in the first two, as on the A 200.",
    ),
    (
        "code = '222002' AND to_id = '7E2' AND name = 'Lateral acceleration' AND mul = 15.625 AND div = 1000",
        "mul = 1, div = 627.6, low = -52.21, high = 52.21",
        "Steps of 1/64 m/s², as on the A 200, not 1/64 G. The longitudinal one reaches 164 steps on an E-Class.",
    ),
    (
        "code = '22208D' AND to_id = '7E0' AND length = 16 AND div = 10 AND unit = 'km'",
        "length = 32, div = 1000, high = 4294967, null_high = NULL",
        "Four bytes of metres. A 2019 Ibiza's last two count up while the first two stay at 143.6 km.",
    ),
    (
        "code = '2121' AND to_id = '7E0' AND first = 0 AND name = 'Cruise control speed'",
        "name = 'Cruise control vehicle speed'",
        "OBDb's id for it is CC_VSS: the car's own speed. The set speed is in the next byte.",
    ),
    ("name LIKE 'Yaw rate%' AND unit = '°'", "unit = '°/s'", "A rate: degrees a second."),
]

# Numbers whose meaning nobody has written down, and that the recorded replies
# don't explain. They stay, but their names say so.
UNEXPLAINED = [
    ("code = '22135F' AND name = 'MIL cause'", ""),
    ("code = '2220D0' AND name LIKE 'Ignition input%'", ""),
    ("code = '22905C' AND name = 'Hood position'", ""),
    ("code = '222067' AND name = 'Cruise control status'", ""),
    # Was the first bit of a code like 15, 31 or 97 as off or on.
    ("code = '223318' AND name LIKE 'Engine oil pressure control solenoid%'",
     ", first = 0, length = 8, low = 0, high = 255, mul = 1, div = 1, plus = 0, unit = '', decimals = 0, states = NULL"),
]


def correct(db):
    """Applies CORRECTIONS and UNEXPLAINED. Running it again changes nothing more."""
    for where, change, _ in CORRECTIONS:
        db.execute(f"""UPDATE signal SET {change} WHERE id IN (
            SELECT signal.id FROM signal JOIN request ON request.id = signal.request WHERE {where})""")
    for where, change in UNEXPLAINED:
        db.execute(f"""UPDATE signal SET name = name || ' (code, meaning unknown)'{change} WHERE id IN (
            SELECT signal.id FROM signal JOIN request ON request.id = signal.request WHERE {where}
            AND name NOT LIKE '%meaning unknown)')""")


# ------------------------------------------------------------ plain readings

# What people look for on any car, whatever its maker calls it. The names,
# units and limits are in backend/src/common.rs. A reading is only matched
# when its name leaves no doubt about what it is: a wrong one is worse than
# none. After each pattern is its rank, 0 being the first choice.
TEMPERATURE, PRESSURE, SPEED = {"°C", "°F"}, {"kPa", "PSI", "bar"}, {"km/h", "mph"}
HYBRID = r"(hv|high voltage|hybrid|traction|drive|ev) battery( pack)?"
GEARBOX = r"(automatic |dual-clutch |continuously variable )?(transmission|gearbox|transaxle|atf|cvt|dct|dsg|at)"
COMMON = [
    ("obd.01.5C", TEMPERATURE, [
        r"(engine )?oil temp(erature)?( sensor)?",
        r"(engine )?oil temp(erature)?( sensor)? (1|2|calculated|estimated|alternate|measured value)"
        r"|(calculated|estimated) (engine )?oil temp(erature)?|sump oil temperature( measured)?",
    ]),
    ("obd.01.A6", {"km", "mi"}, [r"(vehicle |total )?(odometer|mileage)( reading)?", r"odometer (instrument panel|metric|imperial|high resolution|engine computer)"]),
    ("obd.01.2F", {"%"}, [r"fuel (tank )?level( input)?( %)?", r"fuel (remaining|level displayed|level average)"]),
    ("obd.01.46", TEMPERATURE, [r"(ambient|outside|outdoor|exterior)( air)? temp(erature)?", r"(ambient|outside)( air)? temp(erature)? 2"]),
    ("obd.01.5B", {"%"}, [HYBRID + r" (state of charge|soc|charge)( displayed)?"]),
    ("obd.01.B2", {"%"}, [HYBRID + r" (state of health|soh|health)"]),
    ("car.transmission_temperature", TEMPERATURE, [
        GEARBOX + r"( (fluid|oil))? temp(erature)?",
        GEARBOX + r" ((fluid|oil)( temperature)? pan|(fluid |oil )?sump|pan) temp(erature)?"
        "|" + GEARBOX + r"( (fluid|oil))? temperature (1|2|pan|calculated|filtered)",
    ]),
    ("car.oil_pressure", PRESSURE, [
        r"(engine )?oil pressure( sensor| actual( value)?)?",
        r"(engine )?oil pressure (1|2)|calculated (engine )?oil pressure",
    ]),
    ("car.cabin_temperature", TEMPERATURE, [r"(cabin|interior|in-car|inside|in-cabin)( air)? temp(erature)?"]),
    ("car.input_speed", {"RPM"}, [GEARBOX + r" (input|turbine)( shaft)? speed|(input shaft|turbine) speed", GEARBOX + r" input( shaft)? speed 1"]),
    ("car.output_speed", {"RPM"}, [GEARBOX + r" output( shaft)? speed|output shaft speed"]),
    ("car.knock_retard", {"°"}, [r"total knock retard|knock retard( total)?"]),
    ("car.steering_angle", {"°"}, [r"steering( wheel)? angle( sensor)?", r"steering( wheel)? (angle )?position"]),
    ("car.hybrid_battery_voltage", {"V"}, [HYBRID + r" voltage"]),
    ("car.hybrid_battery_current", {"A"}, [HYBRID + r" current"]),
    ("car.hybrid_battery_temperature", TEMPERATURE, [HYBRID + r" temp(erature)?", HYBRID + r" (average temperature|temperature average)"]),
    ("car.lateral_g", {"G"}, [r"lateral (g|acceleration)"]),
    ("car.longitudinal_g", {"G"}, [r"longitudinal (g|acceleration)", r"forward and rearward g"]),
    ("car.yaw_rate", {"°/s"}, [r"yaw rate( value)?( degrees/sec)?"]),
    ("car.cell_voltage_min", {"V"}, [r"cell voltage min(imum)?", r"minimum cell voltage"]),
    ("car.cell_voltage_max", {"V"}, [r"cell voltage max(imum)?", r"maximum cell voltage"]),
    ("car.cell_voltage_avg", {"V"}, [r"(battery )?average cell voltage( value)?", r"cell voltage average", r"average voltage of cells"]),
    ("car.crashes_front", {""}, [r"crashes front"]),
    ("car.crashes_rear", {""}, [r"crashes rear"]),
    ("car.crashes_driver", {""}, [r"crashes driver( side)?"]),
    ("car.crashes_passenger", {""}, [r"crashes passenger( side)?"]),
    ("car.rollovers", {""}, [r"rollovers", r"crashes rollover"]),
    ("car.launch_count", {""}, [r"launch control count"]),
    # A bare "cruise control speed" is the set speed on some cars and the
    # car's own speed on others, so it comes last.
    ("car.cruise_set_speed", SPEED, [
        r"cruise control (set|target) speed|cruise control speed set", r"adaptive cruise (set|regulation) speed",
        r"cruise speed set", r"cruise control speed",
    ]),
    ("car.oil_distance", {"km", "mi"}, [r"distance since (last )?oil change(d)?", r"oil change service distance since last service"]),
    ("car.distance_to_service", {"km", "mi"}, [r"distance to next service"]),
    ("car.oil_life", {"%"}, [r"(engine )?oil life remaining", r"remaining oil life"]),
    ("car.days_to_service", {""}, [r"days to next service"]),
    ("car.dpf_regen_distance", {"km", "mi"}, [r"((diesel |gasoline )?particulate filter )?distance since last (dpf )?regeneration"]),
    ("car.dpf_soot_load", {"g/L"}, [r"(diesel )?particulate filter soot load( closed loop estimate| open loop estimate)?"]),
    ("car.dpf_soot_level", {"%"}, [r"particulate filter soot clogging level", r"(diesel |gasoline )?particulate filter soot load calculated"]),
    ("car.def_level", {"%"}, [r"def level"]),
    ("car.drive_motor_temperature", TEMPERATURE, [r"drive motor temperature( 1| 2)?"]),
    ("car.inverter_temperature", TEMPERATURE, [r"inverter temperature( estimated)?"]),
    ("car.awd_duty", {"%"}, [r"all-wheel drive duty cycle"]),
    # Each sensor its own rank, so a car is always read at the same place.
    ("car.egt", TEMPERATURE, [r"exhaust gas temperature", *(rf"exhaust gas temperature (sensor )?{n}" for n in range(1, 5))]),
    ("car.clutch1_temperature", TEMPERATURE, [r"clutch 1 temperature"]),
    ("car.clutch2_temperature", TEMPERATURE, [r"clutch 2 temperature"]),
    ("car.brake_pressure", PRESSURE, [r"brake pressure", r"brake fluid line hydraulic pressure"]),
    ("car.aux_battery_soh", {"%"}, [r"(aux|auxiliary|12v) battery state of health"]),
    ("car.drive_time_total", {"h"}, [r"total drive time"]),
    ("car.ready_on_time", {"h"}, [r"ready-on time total"]),
]
WHEELS = {("front", "left"): "fl", ("front", "right"): "fr", ("rear", "left"): "rl", ("rear", "right"): "rr"}
# Left over after taking the wheel out of the name.
AT_WHEEL = [
    ("car.tire_pressure_", PRESSURE, [r"(tire|tyre)( current)? pressure", r"outer (tire|tyre) pressure|(tire|tyre) pressure (outer|altitude compensated)"]),
    ("car.tire_temperature_", TEMPERATURE, [r"(tire|tyre) temp(erature)?"]),
    ("car.wheel_speed_", SPEED, [r"wheel speed( sensor)?", r"wheel speed high resolution"]),
]
# Readings whose name fits but whose numbers can't be what it says. They
# stay as maker readings. Each is (which plain reading, which signals, why).
NOT_COMMON = [
    ("car.yaw_rate", "code = '22F010' AND to_id = '730' AND first = 144 AND length = 8", "One byte that stops at 1.275 °/s."),
    ("car.dpf_regen_distance", "code = '221156' AND length = 16 AND div = 1000", "Stops at 65 km."),
    ("car.egt", "code = '221824' AND plus = -2731", "Every value would be below -1196 °C."),
]

PRESSED, RELEASED = {"on", "yes", "pressed", "applied", "buckled"}, {"off", "no", "released", "unbuckled"}
# A list of patterns is in rank order, as above.
SWITCHES = [
    ("car.brake_pedal", r"(foot brake|brake (pedal|switch|on/off switch|light switch))( pressed| applied)?( main switch)?", ("Released", "Pressed")),
    ("car.parking_brake", r"(parking brake|handbrake)( state| applied| engaged)?", ("Off", "On")),
    ("car.seatbelt_driver", r"driver seat ?belt( latched)?", ("Unbuckled", "Buckled")),
    ("car.seatbelt_passenger", r"(front )?passenger seat ?belt( latched)?", ("Unbuckled", "Buckled")),
    ("car.seatbelt_rear_left", r"rear left seat ?belt( latched)?", ("Unbuckled", "Buckled")),
    ("car.seatbelt_rear_right", r"rear right seat ?belt( latched)?", ("Unbuckled", "Buckled")),
    ("car.seatbelt_rear_centre", r"rear (centre|middle) seat ?belt( latched)?", ("Unbuckled", "Buckled")),
    ("car.door_driver", r"driver door (open|ajar)( estimated)?", ("Closed", "Open")),
    ("car.door_passenger", r"(front )?passenger door (open|ajar)( estimated)?", ("Closed", "Open")),
    ("car.door_rear_left", r"rear left door (open|ajar)( estimated)?", ("Closed", "Open")),
    ("car.door_rear_right", r"rear right door (open|ajar)( estimated)?", ("Closed", "Open")),
    ("car.high_beam", r"high beams?|high beam (on|status)|headlight high beam", ("Off", "On")),
    ("car.defog", r"defog( light)?( on)?|defogging", ("Off", "On")),
    ("car.ac", r"a/c compressor( state)?|air conditioning (compressor|on)|a/c (state|status)", ("Off", "On")),
    # Engaged, not armed. The indicator can be lit while it is only armed.
    ("car.cruise_on", [r"(adaptive )?cruise control (active|activated)", r"cruise control on"], ("Off", "On")),
    ("car.turn_left", r"left turn signal( on)?", ("Off", "On")),
    ("car.turn_right", r"right turn signal( on)?", ("Off", "On")),
    # Not the light in the switch, which can blink with them.
    ("car.hazards", r"hazard lights?( on)?", ("Off", "On")),
    ("car.brake_lights", r"brake lights?( on)?", ("Off", "On")),
    ("car.fog_rear", r"rear fog light( on)?", ("Off", "On")),
    ("car.low_beam", r"low beams?( on)?|headlight low beam", ("Off", "On")),
    ("car.trunk", r"trunk (open|ajar)", ("Closed", "Open")),
    ("car.hood", r"bonnet open|hood (open|ajar)", ("Closed", "Open")),
    ("car.rear_window", r"rear window open", ("Closed", "Open")),
    ("car.hill_descent", r"hill descent control( active)?", ("Off", "On")),
    ("car.charge_port", r"charging lid open", ("Closed", "Open")),
    ("car.reverse_lights", r"reverse lights?( on)?|reversing lights?( on)?", ("Off", "On")),
]
PLACES = {
    "p": "Park", "park": "Park", "r": "Reverse", "reverse": "Reverse", "rear": "Reverse",
    "n": "Neutral", "neutral": "Neutral", "d": "Drive", "drive": "Drive", "eco": "Drive",
    "l": "Low", "low": "Low", "manual": "Manual", "no forward gear": "No gear",
}
NUMBERED = {word: i + 1 for i, word in enumerate(
    ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"])}


def ordinal(number):
    return f"{number}{ {1: 'st', 2: 'nd', 3: 'rd'}.get(number, 'th') }"


def gears(states):
    """What each code says about the lever and about the gear, or None when
    a word isn't about either."""
    lever, gear = {}, {}
    for code, word in states.items():
        word = word.lower()
        if word in ("unknown", "fault"):
            continue
        if word == "1st, or not driving":
            lever, gear[code] = None, "1st, or not driving"
            continue
        if word in PLACES:
            gear[code] = PLACES[word]
            if lever is not None:
                lever[code] = PLACES[word]
            continue
        found = re.fullmatch(r"(?:drive,? )?(?:gear )?(?:(\d+)(?:st|nd|rd|th)?|([a-z]+))(?: gear)?", word)
        number = found and (int(found[1]) if found[1] else NUMBERED.get(found[2], 0))
        if not number or number > 10:
            return None
        gear[code] = ordinal(number)
        if lever is not None:
            lever[code] = "Drive"
    return lever, gear


def simple(name):
    """The name without what tells two of the same name apart."""
    name = re.sub(r" #\d+$", "", name.lower()).replace("?", "")
    return " ".join(re.sub(r"[(),:]", " ", name).split())


def common(name, unit, states):
    """The plain readings this is: (id, rank, words or None)."""
    name = simple(name)
    if re.search(r"gear|shift|selector|transmission range", name) and not re.search(
            r"command|target|next|request|ratio|desired|indicat|button|paddle|lock|variant|var\.", name):
        if states:
            found = gears(states)
            if not found:
                return
            lever, gear = found
            numbered = sum(word[0].isdigit() for word in gear.values())
            if lever and len({"Park", "Reverse", "Neutral", "Drive"} & set(lever.values())) >= 3:
                yield "car.gear_lever", int(numbered > 0), lever
            if numbered >= 3:
                yield "car.gear", int(len(gear) == numbered), gear
        elif unit == "" and re.fullmatch(r"(current |selected |transmission )?gear( engaged| position)?", name):
            # Numbers nobody named: only worth something as a last resort.
            yield "car.gear", 2, {"0": "No gear"} | {str(n): ordinal(n) for n in range(1, 11)}
        return
    if states:
        said = {code: word.lower() for code, word in states.items()}
        if len(said) != 2 or not set(said.values()) <= PRESSED | RELEASED:
            return
        for key, patterns, (off, on) in SWITCHES:
            for rank, pattern in enumerate([patterns] if isinstance(patterns, str) else patterns):
                if re.fullmatch(pattern, name):
                    yield key, rank, {code: on if word in PRESSED else off for code, word in said.items()}
        return
    for key, units, patterns in COMMON:
        for rank, pattern in enumerate(patterns):
            if unit in units and re.fullmatch(pattern, name):
                yield key, rank, None
    parts = name.split()
    where = WHEELS.get((next((p for p in parts if p in ("front", "rear")), ""), next((p for p in parts if p in ("left", "right")), "")))
    if where:
        rest = " ".join(p for p in parts if p not in ("front", "rear", "left", "right"))
        for key, units, patterns in AT_WHEEL:
            for rank, pattern in enumerate(patterns):
                if unit in units and re.fullmatch(pattern, rest):
                    yield key + where, rank, None


def match(db):
    """Says which readings are the plain ones. Can be run again."""
    db.execute("DROP TABLE IF EXISTS common")
    db.execute("""CREATE TABLE common (signal INTEGER NOT NULL, id TEXT NOT NULL, rank INTEGER NOT NULL,
                  states TEXT, PRIMARY KEY (signal, id)) WITHOUT ROWID""")
    wrong = {(signal, key) for key, where, _ in NOT_COMMON for (signal,) in db.execute(
        f"SELECT signal.id FROM signal JOIN request ON request.id = signal.request WHERE {where}")}
    rows = db.execute("SELECT id, name, unit, states FROM signal").fetchall()
    for signal, name, unit, states in rows:
        for key, rank, said in common(name, unit, states and json.loads(states)):
            if (signal, key) in wrong:
                continue
            db.execute("INSERT OR IGNORE INTO common VALUES (?, ?, ?, ?)",
                       (signal, key, rank, said and json.dumps(said, ensure_ascii=False, separators=(",", ":"))))


def main(folder, target):
    found, skipped, confirmed = [], defaultdict(int), defaultdict(set)
    for path in sorted(Path(folder).glob("*.json")):
        if path.stem == "SAEJ1979":
            continue
        make, model = car_of(path.stem)
        for command in json.loads(path.read_text(encoding="utf8")).get("commands", []):
            service, pid = next(iter(command["cmd"].items()))
            if service not in ("21", "22"):
                skipped["not a reading request"] += 1
                continue
            if "din" in command:
                skipped["special diagnostic mode"] += 1
                continue
            address = None if "proto" in command and "15765" not in command["proto"] else addresses(command)
            if address is None:
                skipped["no usable address"] += 1
                continue
            request = (*address, service + hexadecimal(pid, len(pid)))
            for signal in command["signals"]:
                name = plain(signal["name"])
                if signal.get("hidden") or RAW.search(name) or IDENTITY.search(name) or not name:
                    skipped["raw or identifying"] += 1
                    continue
                how = decoding(signal["fmt"])
                if how is None:
                    skipped["can't be worked out"] += 1
                    continue
                fits = [y for y in YEARS if not command.get("filter") or applies(command["filter"], y)]
                years = [y for y in fits if not applies(command.get("dbgfilter"), y)] if not command.get("dbg") else []
                if years:
                    confirmed[request, how].add(make)
                system = plain(signal.get("path", "").split(".")[0]) or "Other"
                found.append((make, model, request, (name[0].upper() + name[1:], system, how), years, fits))

    # One entry per way of working out the same bits, with the years it is
    # confirmed for and the years it is meant for. A car can change how it
    # sends them from one model year to the next, like a Golf's wheel speeds in
    # tenths up to 2020 and hundredths after. backend/src/maker.rs picks the
    # one for the car's year.
    ways = {}
    for make, model, request, signal, years, fits in found:
        makes = confirmed[request, signal[2]]
        status = CONFIRMED if years else OTHER_MODEL if make in makes else RELATED_MAKE if makes else UNCONFIRMED
        key = (make, model, request, signal[2])
        mask, meant = (sum(1 << (y - YEARS[0]) for y in ys) for ys in (years, fits))
        kept = ways.get(key)
        if kept is None or status < kept[0]:
            ways[key] = [status, mask, meant, signal]
        elif kept[0] == status:
            kept[1] |= mask
            kept[2] |= meant

    # Of the same bits: every way that is confirmed, and of the rest the
    # surest, and any other that is meant for years none of those are.
    every_year = sum(1 << (y - YEARS[0]) for y in YEARS)
    places = defaultdict(list)
    for key, kept in ways.items():
        places[key[:3], key[3][:2]].append((key, kept))
    best = {}
    for entries in places.values():
        covered, chosen = 0, False
        for key, kept in sorted(entries, key=lambda entry: entry[1][0]):
            status, _, meant, _ = kept
            if status == CONFIRMED or not chosen or (meant != every_year and meant & ~covered):
                best[key] = kept
                covered, chosen = covered | meant, True

    target = Path(target)
    target.unlink(missing_ok=True)
    db = sqlite3.connect(target)
    db.executescript("""
        CREATE TABLE request (id INTEGER PRIMARY KEY, to_id TEXT NOT NULL, from_id TEXT NOT NULL,
            extended TEXT NOT NULL, tester TEXT NOT NULL, code TEXT NOT NULL);
        CREATE TABLE signal (id INTEGER PRIMARY KEY, request INTEGER NOT NULL, name TEXT NOT NULL,
            system TEXT NOT NULL, first INTEGER NOT NULL, length INTEGER NOT NULL, little INTEGER NOT NULL,
            signed INTEGER NOT NULL, mul REAL NOT NULL, div REAL NOT NULL, plus REAL NOT NULL,
            low REAL, high REAL, null_low REAL, null_high REAL, unit TEXT NOT NULL,
            decimals INTEGER NOT NULL, states TEXT);
        CREATE TABLE car (id INTEGER PRIMARY KEY, make TEXT NOT NULL, model TEXT NOT NULL);
        CREATE TABLE car_signal (car INTEGER, signal INTEGER, status INTEGER NOT NULL,
            years INTEGER NOT NULL, fits INTEGER, PRIMARY KEY (car, signal)) WITHOUT ROWID;
    """)
    requests, signals, cars = {}, {}, {}
    for (make, model, request, _), (status, years, fits, signal) in sorted(best.items(), key=lambda item: str(item[0])):
        r = requests.setdefault(request, len(requests) + 1)
        s = signals.setdefault((r, signal), len(signals) + 1)
        c = cars.setdefault((make, model), len(cars) + 1)
        # Most are meant for every year: NULL.
        db.execute("INSERT INTO car_signal VALUES (?, ?, ?, ?, ?)", (c, s, status, years, None if fits == every_year else fits))
    db.executemany("INSERT INTO request VALUES (?, ?, ?, ?, ?, ?)", [(i, *r) for r, i in requests.items()])
    db.executemany(
        f"INSERT INTO signal VALUES ({', '.join('?' * 18)})",
        [(i, r, name, system, *how) for (r, (name, system, how)), i in signals.items()],
    )
    db.executemany("INSERT INTO car VALUES (?, ?, ?)", [(i, *c) for c, i in cars.items()])
    correct(db)
    match(db)
    db.commit()
    db.execute("VACUUM")
    db.close()
    print(f"{len(best)} readings, {len(signals)} different, {len(requests)} requests, {len(cars)} cars")
    print(dict(skipped), f"{target.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main(sys.argv[1], Path(__file__).with_name("maker-readings.sqlite"))
