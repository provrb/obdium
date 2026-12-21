"""Fixes to the trouble code text. import_codes.py runs this after every
import; it can also be run on its own:

    python fix_codes.py

Running it twice changes nothing the second time.

- Titles that are not titles (placeholders like "... for Primary Id" and
  fragments like "Driver Side") are removed. Those codes have no title.
- Typos and doubled spaces in titles are fixed.
- Manufacturer-specific titles that are Ford's meaning start with "Ford: ",
  and GM's own numbers in the generic C0 range start with "GM: ". The app
  shows them as that maker's meaning, not as what the code means on every car.
- Guide sentences that disagree with the title shown, or that say a code can
  be ignored without saying whose advice that is, are reworded.
"""

import json
import re
import sqlite3
from pathlib import Path

# Not titles: list placeholders ("SCP (J1850) Invalid or Missing Data for
# Primary Id") and fragments cut from longer entries.
NOT_TITLES = re.compile(
    r".*\bPrimary Id\b.*|SBDS Interactive Codes|Driver Side|Passenger Side|See Manufacturer|\( open \)|Ignition Spare|SCP"
)

TYPOS = [
    (re.compile(r"\blntake\b"), "Intake"),
    (re.compile(r"\bUnregestered\b"), "Unregistered"),
    (re.compile(r"\bFailied\b"), "Failed"),
    (re.compile(r"\bAuxillary\b"), "Auxiliary"),
    (re.compile(r"\bRMP Increase\b"), "RPM Increase"),
]

# Notes the list's authors left in a few titles.
TITLES = {
    "P1105": "MAF Sensor Out Of Self Test Range",
    "B2465": "Aux Heater Start Counter Overrun/System Locked",
    "B2467": "Aux Heater Cool Down Time Exceeded",
    "B2492": "Already Programmed",
    # J2012 and GM give C0050 the same meaning, so it isn't GM's alone.
    "C0050": "Right Rear Wheel Speed Sensor Circuit",
    # GM's common "stability system disabled" code, shown like C0035.
    "C0561": "Vacuum Sensor A/B Correlation (GM: Stability System Disabled)",
}

# In the generic C0 range but not in the published J2012 lists: these are
# GM's numbers (their guides say so), so the title is GM's meaning.
GM_ONLY = {
    "C0110": "ABS Pump Motor Circuit",
    "C0242": "PCM Indicated Traction Control Malfunction",
    "C0265": "EBCM Relay Circuit",
    "C0300": "Rear Speed Sensor",
    "C0327": "Transfer Case Encoder Circuit",
    "C0710": "Steering Position Signal Malfunction",
}

# The B, C and U manufacturer codes in this database are Ford's list: Ford
# body, chassis and network wording throughout (SCP (J1850), PATS, GEM,
# "Circuit Short To Battery"). The P1 codes are a mix of makers, so only those
# in Ford's own terms are marked, and none that join two meanings with "/".
FORD_WORDS = re.compile(
    "|".join(
        [
            r"\bKOE[OR]\b", r"Self[ -]Test", r"\bSCP\b", r"\bIDM\b", r"\bICP\b", r"\bIPR\b",
            r"\bDPFE\b", r"\bVCRM\b", r"\bPATS\b", r"\bEPC\b", r"\bKAM\b", r"\bCID\b",
            r"\bAICE\b", r"\bTRS\b", r"\bPSP\b", r"\bTFT Sensor\b", r"Lack Of HO2S",
            r"In[- ]Range (?:But|Failure|Low|High)", r"Cylinder Head (?:Temp|Overtemp)",
            r"Cylinder head over temp", r"Electrodrive Fan", r"Fan Secondary", r"High To Low Side",
            r"Injector High Side", r"Multi-faults", r"Inductive Signature", r"Octane Adjust",
            r"Pedal Correlation", r"Variable Cam Timing", r"Misfire Rate Catalyst Damage",
            r"Heated O2 Sensors Swapped", r"Exhaust Not Warm", r"Transmission Transfer Case",
            r"Transmission 4-Wheel Drive", r"Transmission 4WD",
            r"Transmission (?:Automatic 4-Wheel|Mechanical (?:Transfer|4-Wheel)|Automatic Hall)",
            r"Transmission Clutch Interlock", r"Transmission Neutral Safety Switch",
            r"Engine Coolant Level (?:Switch|Lamp)", r"4X4 Initialization", r"Coast Clutch Solenoid",
            r"\bIMRC\b", r"Intake Manifold Runner Control", r"Insufficient Engine Speed",
            r"Fuel Pump Driver Module", r"Electronic Throttle Monitor", r"Injection Control Pressure",
            r"Injector Control Pressure", r"Rough Road Data", r"Vehicle ID Block", r"Fuel Pulse In Range",
            r"\bVFS [A-C]\b",
        ]
    )
)
TWO_MEANINGS = re.compile(r"\S/ |[a-z]/[A-Z]|Battery / 4WD|Chevrolet|Oldsmobile")

# Guide text: (code, old, new). The old text must be there, or the new.
GUIDE_TEXT = [
    # Says OBDex corrected its own title; OBDium's title is worded differently.
    ("P0801", " The title was updated to the current J2012 wording with '/Open'.", ""),
    ("P2062", "J2012 keeps this title deliberately broad:", "J2012 keeps this code deliberately broad:"),
    # "Can be ignored" is one maker's advice for its own models.
    (
        "P2539",
        ", and the code can be ignored if the engine-running test and the MIL are clean.",
        "; on those vans Ford says the code can be ignored if the engine-running test and the MIL are clean.",
    ),
    (
        "U031B",
        "With exactly these two part numbers Audi says the code can be ignored",
        "On those cars, with exactly these two part numbers, Audi says the code can be ignored",
    ),
    (
        "P0CA4",
        "In that case it is one of several ghost entries produced by charger software, found without any customer complaint, and the bulletin says it can be ignored.",
        "On those Audi models it is one of several false entries made by charger software, and Audi's bulletin says it can be ignored there.",
    ),
    (
        "U0663",
        "as a history entry caused by software that sets no lamp and can be ignored unless it is current.",
        "as a history entry caused by software. It sets no lamp, and GM says that on those models it can be ignored unless it is current.",
    ),
    (
        "U065F",
        "as a history code from software anomalies that turns on no lamp and may be ignored; if it is current, normal diagnosis applies.",
        "as a history code from software anomalies that turns on no lamp. GM says that on those models it may be ignored; if it is current, normal diagnosis applies.",
    ),
    (
        "U0210",
        "There U0210 is one of many history codes caused by software anomalies; they set no MIL or message and are simply ignored,",
        "On those GM models U0210 is one of many history codes caused by software anomalies; they set no MIL or message and GM says to ignore them,",
    ),
    (
        "U0229",
        "may be stored, should be ignored and lights no warning.",
        "may be stored on those cars; GM says to ignore it, and it lights no warning.",
    ),
    ("U0288", "where it affects nothing and may be ignored.", "where it affects nothing and GM says it may be ignored."),
    ("U0254", "The bulletin allows ignoring the code on its own,", "Subaru's bulletin allows ignoring the code on those cars,"),
    ("U0137", "and it can then be ignored (SSM 50418)", "and Ford says it can then be ignored there (SSM 50418)"),
]

# OBDex's C0300 is about an ABS inlet valve, a meaning no maker documents for
# this number. GM's rear speed sensor is the one in use, and is the title.
GUIDES = {
    "C0300": {
        "summary": "C0300 appears in none of the published J2012 lists. GM uses the number: it is among the chassis keywords of PIP5094, and AA1Car's GM table calls it Rear Speed Sensor Malfunction, listed in the same block as the transfer case motor codes C0306 to C0315.",
        "causes": [{"likelihood": "medium", "cause": "On GM 4WD trucks, rear speed sensor fault in the transfer case system"}],
        "symptoms": [],
    },
}


def manufacturer_specific(code):
    """P1xxx, P30xx-P33xx, and B/C/U 1xxx-2xxx (SAE J2012)."""
    return (code[0] == "P" and (code[1] == "1" or (code[1] == "3" and code[2] in "0123"))) or (
        code[0] in "BCU" and code[1] in "12"
    )


def fords(code, title):
    if code[0] in "BCU":
        return True
    return bool(FORD_WORDS.search(title)) and not TWO_MEANINGS.search(title)


def fix(con):
    """Applies every fix. Returns how many rows each one changed."""
    counts = dict.fromkeys(["not titles", "typos", "spaces", "titles", "ford", "gm", "guides"], 0)
    for code, title in con.execute("SELECT id, desc FROM codes").fetchall():
        # The fixes work on the title without the label added last time.
        labelled = title.startswith("Ford: ")
        text = title.removeprefix("Ford: ")
        if NOT_TITLES.fullmatch(text.strip()):
            con.execute("DELETE FROM codes WHERE id = ?", (code,))
            counts["not titles"] += 1
            continue

        new = text
        for typo, right in TYPOS:
            new = typo.sub(right, new)
        counts["typos"] += new != text

        spaced = re.sub(r"\s+", " ", new).strip()
        counts["spaces"] += spaced != new
        new = spaced

        if code in TITLES and new != TITLES[code]:
            new = TITLES[code]
            counts["titles"] += 1
        if code in GM_ONLY and new != "GM: " + GM_ONLY[code]:
            new = "GM: " + GM_ONLY[code]
            counts["gm"] += 1
        if manufacturer_specific(code) and fords(code, new):
            new = "Ford: " + new
            counts["ford"] += not labelled

        if new != title:
            con.execute("UPDATE codes SET desc = ? WHERE id = ?", (new, code))

    for code, old, new in GUIDE_TEXT:
        row = con.execute("SELECT guide FROM guides WHERE id = ?", (code,)).fetchone()
        guide = json.loads(row[0])
        if old in guide["summary"]:
            guide["summary"] = guide["summary"].replace(old, new)
            con.execute("UPDATE guides SET guide = ? WHERE id = ?", (dumps(guide), code))
            counts["guides"] += 1
        elif new and new not in guide["summary"]:
            # OBDex changed the text: look at the new wording before importing.
            raise ValueError(f"{code}: guide text not found: {old[:60]}")
    for code, guide in GUIDES.items():
        changed = con.execute("UPDATE guides SET guide = ? WHERE id = ? AND guide != ?", (dumps(guide), code, dumps(guide)))
        counts["guides"] += changed.rowcount
    return counts


def dumps(guide):
    return json.dumps(guide, ensure_ascii=False, separators=(",", ":"))


if __name__ == "__main__":
    con = sqlite3.connect(Path(__file__).with_name("code-descriptions.sqlite"))
    counts = fix(con)
    con.commit()
    con.execute("VACUUM")
    con.close()
    print(", ".join(f"{what}: {n}" for what, n in counts.items()))
