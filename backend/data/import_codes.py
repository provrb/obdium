"""Adds the OBDex trouble code data to code-descriptions.sqlite.

    python import_codes.py generic.min.json

Get the file from https://foerbsnavi.github.io/OBDex/generic.min.json
(github.com/foerbsnavi/OBDex, public domain, CC0-1.0).

- codes: descriptions OBDium already has are kept, with the bank and sensor
  added where they had none. Missing ones are added.
- guides: what each standard code means, its causes and its symptoms, in
  English. Rebuilt from scratch every time.
- Then the fixes in fix_codes.py, so a new import keeps them.
"""

import json
import re
import sqlite3
import sys
from pathlib import Path

from fix_codes import fix

LIKELIHOOD = {"high": 0, "medium": 1, "low": 2}
BANK = re.compile(r" \(Bank \d[^()]*\)$")


def clean(text):
    """One line of plain text."""
    text = re.sub(r"\s+", " ", text).strip()
    if any(ord(c) < 32 for c in text) or re.search(r"<[a-zA-Z/!]", text):
        raise ValueError(f"not plain text: {text[:80]}")
    return text


def summary(text):
    """Without OBDex's notes about corrections to its own titles."""
    text = re.sub(r"(?<=\.) The (?:previous|former) obdex titles?\b.*?\.(?= [A-Z]|$)", "", clean(text))
    return text.replace("checked for obdex ", "checked ")


def title(text):
    """"System Too Lean Bank 1" -> "System Too Lean (Bank 1)", like the rest."""
    return re.sub(r",? (Bank \d(?: (?:Sensor|Unit|Catalyst) \w+)?)$", r" (\1)", clean(text))


entries = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
con = sqlite3.connect(Path(__file__).with_name("code-descriptions.sqlite"))
con.execute("DROP TABLE IF EXISTS guides")
con.execute("CREATE TABLE guides (id VARCHAR(5) NOT NULL PRIMARY KEY, guide TEXT NOT NULL)")

before = con.execute("SELECT count(*) FROM codes").fetchone()[0]
for entry in entries:
    code = entry["code"]
    if not re.fullmatch(r"[PCBU][0-3][0-9A-F]{3}", code):
        raise ValueError(f"not a code: {code}")
    causes = sorted(entry.get("common_causes", []), key=lambda c: LIKELIHOOD[c["likelihood"]])
    guide = {
        "summary": summary(entry["description"]["en"]),
        "causes": [{"likelihood": c["likelihood"], "cause": clean(c["label"]["en"])} for c in causes],
        "symptoms": [clean(s["en"]) for s in entry.get("symptoms", [])],
    }
    new = title(entry["title"]["en"])
    con.execute("INSERT OR IGNORE INTO codes (id, desc) VALUES (?, ?)", (code, new))
    # Keep OBDium's wording, but say which bank and sensor when OBDex does.
    bank = BANK.search(new)
    old = con.execute("SELECT desc FROM codes WHERE id = ?", (code,)).fetchone()[0]
    if bank and "(GM" not in old:
        con.execute("UPDATE codes SET desc = ? WHERE id = ?", (BANK.sub("", old) + bank.group(), code))
    con.execute("INSERT INTO guides VALUES (?, ?)", (code, json.dumps(guide, ensure_ascii=False, separators=(",", ":"))))

after = con.execute("SELECT count(*) FROM codes").fetchone()[0]
fixed = fix(con)
con.commit()
con.execute("VACUUM")
con.close()
print(f"{after - before} descriptions added, {len(entries)} guides")
print("fixed: " + ", ".join(f"{what}: {n}" for what, n in fixed.items()))
