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
- car, car_signal: which cars have it, how sure that is, and for which model
  years it is confirmed (bit 0 is 1996)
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
        return first <= year <= last if first < last else year >= first or year <= last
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
                years = [
                    y for y in YEARS
                    if (not command.get("filter") or applies(command["filter"], y))
                    and not applies(command.get("dbgfilter"), y)
                ] if not command.get("dbg") else []
                if years:
                    confirmed[request, how].add(make)
                system = plain(signal.get("path", "").split(".")[0]) or "Other"
                found.append((make, model, request, (name[0].upper() + name[1:], system, how), years))

    # One entry per place in a reply: where a car has two ways to read the
    # same bits, the surer one.
    best = {}
    for make, model, request, signal, years in found:
        makes = confirmed[request, signal[2]]
        status = CONFIRMED if years else OTHER_MODEL if make in makes else RELATED_MAKE if makes else UNCONFIRMED
        key = (make, model, request, signal[2][0], signal[2][1])
        mask = sum(1 << (y - YEARS[0]) for y in years)
        kept = best.get(key)
        if kept is None or status < kept[0]:
            best[key] = [status, mask, signal]
        elif kept[0] == status == CONFIRMED and kept[2] == signal:
            kept[1] |= mask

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
            years INTEGER NOT NULL, PRIMARY KEY (car, signal)) WITHOUT ROWID;
    """)
    requests, signals, cars = {}, {}, {}
    for (make, model, request, _, _), (status, years, signal) in sorted(best.items(), key=lambda item: str(item[0])):
        r = requests.setdefault(request, len(requests) + 1)
        s = signals.setdefault((r, signal), len(signals) + 1)
        c = cars.setdefault((make, model), len(cars) + 1)
        db.execute("INSERT INTO car_signal VALUES (?, ?, ?, ?)", (c, s, status, years))
    db.executemany("INSERT INTO request VALUES (?, ?, ?, ?, ?, ?)", [(i, *r) for r, i in requests.items()])
    db.executemany(
        f"INSERT INTO signal VALUES ({', '.join('?' * 18)})",
        [(i, r, name, system, *how) for (r, (name, system, how)), i in signals.items()],
    )
    db.executemany("INSERT INTO car VALUES (?, ?, ?)", [(i, *c) for c, i in cars.items()])
    db.commit()
    db.execute("VACUUM")
    db.close()
    print(f"{len(best)} readings, {len(signals)} different, {len(requests)} requests, {len(cars)} cars")
    print(dict(skipped), f"{target.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main(sys.argv[1], Path(__file__).with_name("maker-readings.sqlite"))
