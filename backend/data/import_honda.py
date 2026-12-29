"""Adds Honda and Acura live-data readings to maker-readings.sqlite, decoded from
Honda's own diagnostic tables.

    python import_honda.py hondascan.db [maker-readings.sqlite]

hondascan.db is the decoded table set from HondaDiagnosticSuite
(github.com/huhwhatbruh/HondaDiagnosticSuite), which derives it from Honda's HDS
dealer software for interoperability. Only observed, factual definitions are taken:
each signal is kept only when OBDium's own decoder reproduces HDS's result on fuzzed
inputs, so nothing is guessed. The data goes in its own tables (honda_request,
honda_signal) and is used only for Honda and Acura, so it is easy to tell apart from
the OBDb readings (CC BY-SA 4.0) and to remove.

Trouble-code descriptions are left for later: a shared code's wording depends on the
computer, and HDS's failure-type numbering has to be matched to the wire first, so a
quick mapping would be wrong too often.

Converters OBDium cannot represent exactly (HDS's piecewise maps and the reciprocal
and two-input equations) are left out rather than approximated.
"""

import collections
import json
import random
import sqlite3
import sys

ENGINE = {0x10, 0x11, 0x0E}  # the three addresses a Honda engine computer may sit at


def load_hds(path):
    c = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
    q = c.execute
    fam = {n: f for n, f in q("select name, family from systems")}
    disp = {n: d for n, d, f in q("select name, display, family from systems")}

    def vcan_for(stype, hint):
        if hint and q("select 1 from systems where name=?", (hint,)).fetchone():
            return hint
        r = q(
            "select name from systems where type=? and family='VCAN' "
            "order by name like 'CAN%' desc, name",
            (stype,),
        ).fetchone()
        return r[0] if r else None

    sys_addr = collections.defaultdict(set)
    for a, st, h in q("select address, system_type, db_system_hint from can_addresses"):
        s = vcan_for(st, h)
        if s is not None and 0 <= a <= 0xFF:
            sys_addr[s].add(a)

    conv = {}
    for cid, eq, name, outu in q(
        "select c.id, c.equation, c.name, coalesce(u.name, '') "
        "from converters c left join units u on u.id = c.out_unit"
    ):
        conv[cid] = {"eq": eq, "unit": outu, "coef": [], "states": []}
    for cid, v in q("select converter, value from converter_coefficients order by converter, idx"):
        if cid in conv:
            conv[cid]["coef"].append(v)
    for cid, lo, hi, t in q("select converter, low, high, text from converter_states order by converter, idx"):
        if cid in conv:
            conv[cid]["states"].append((lo, hi, t))

    parts = collections.defaultdict(list)
    meta = {}
    for sy, did, sg, sym, desc, unit, off, mask, convs in q(
        "select system, did, signal, symbol, description, unit, offset, mask, converters "
        "from can_signal_parts"
    ):
        if did >= 0xF000:  # the reserved identification range (VIN, part numbers), not live data
            continue
        parts[(sy, did, sg)].append((off, mask))
        meta[(sy, did, sg)] = dict(system=sy, did=did, symbol=sym, desc=desc, unit=unit, convs=convs)

    return dict(fam=fam, disp=disp, sys_addr=sys_addr, conv=conv, parts=parts, meta=meta)


# --- HDS decode, a faithful port of hondascan livedata.rs -----------------------
def hds_parts(parts, data):
    out = []
    for off, mask in parts:
        if off >= len(data):
            return None
        shift = (mask & -mask).bit_length() - 1 if mask else 0
        out.append((data[off] & mask) >> shift)
    return out


def hds_raw(parts, rp):
    v = 0
    for (off, mask), p in zip(parts, rp):
        v = (v << bin(mask).count("1")) | p
    return v


def hds_decode(parts, cv, data):
    rp = hds_parts(parts, data)
    if rp is None:
        return ("short",)
    if cv is None:
        return ("val", float(hds_raw(parts, rp)))
    if cv["states"]:
        x = float(hds_raw(parts, rp))
        for lo, hi, t in cv["states"]:
            if lo <= x <= hi:
                return ("state", t)
        return ("state", None)
    co = cv["coef"]
    return ("val", co[0] * float(hds_raw(parts, rp)) + co[1])


# --- OBDium decode, a faithful port of scalar/bits ------------------------------
def obd_decode(o, data):
    if o["first"] + o["length"] > len(data) * 8:
        return ("short",)
    raw = 0
    for k in range(o["length"]):
        bit = o["first"] + k
        raw = (raw << 1) | ((data[bit // 8] >> (7 - bit % 8)) & 1)
    if o["states"] is not None:
        return ("state", o["states"].get(raw))
    return ("val", raw * o["mul"] / o["div"] + o["plus"])


def contiguous(parts):
    """The global MSB-first bit indices the parts cover, in read order, or None when
    they do not form one ascending run (so OBDium's first/length cannot express them)."""
    seq = []
    for off, mask in parts:
        js = [j for j in range(8) if (mask >> j) & 1]
        if not js or js != list(range(js[0], js[-1] + 1)):
            return None
        for j in range(js[-1], js[0] - 1, -1):
            seq.append(off * 8 + (7 - j))
    if seq != list(range(seq[0], seq[0] + len(seq))):
        return None
    return seq


def decimals_for(mul):
    s = f"{mul:.6f}".rstrip("0")
    return min(3, len(s.split(".")[1]) if "." in s else 0)


def to_obd(parts, cv):
    seq = contiguous(parts)
    if seq is None or len(seq) > 32:
        return None
    first, length = seq[0], len(seq)
    if cv is None:
        return dict(first=first, length=length, mul=1.0, div=1.0, plus=0.0,
                    states=None, unit="", decimals=0)
    if cv["states"]:
        st = {}
        for lo, hi, t in cv["states"]:
            if lo != hi or lo != int(lo) or not (0 <= int(lo) <= 2 ** length):
                return None
            st[int(lo)] = t
        return dict(first=first, length=length, mul=1.0, div=1.0, plus=0.0,
                    states=st, unit="", decimals=0)
    if cv["eq"] == 0 and len(cv["coef"]) == 2:
        return dict(first=first, length=length, mul=cv["coef"][0], div=1.0, plus=cv["coef"][1],
                    states=None, unit=cv["unit"], decimals=decimals_for(cv["coef"][0]))
    return None


def valid(parts, cv, o, rng):
    nb = max(off for off, _ in parts) + 1
    for _ in range(40):
        data = [rng.randrange(256) for _ in range(nb + rng.randrange(0, 3))]
        h, d = hds_decode(parts, cv, data), obd_decode(o, data)
        if h[0] != d[0]:
            return False
        if h[0] == "val":
            if (h[1] is None) != (d[1] is None):
                return False
            if h[1] is not None and abs(h[1] - d[1]) > 1e-6 * max(1.0, abs(h[1])):
                return False
        elif h[0] == "state" and h[1] != d[1]:
            return False
    return True


# --- OBDium module names, mirroring frontend state/computers.ts HONDA ------------
MODULE = {
    0x0B: "Shifter", 0x0E: "Engine", 0x10: "Engine", 0x11: "Engine",
    0x1D: "Transmission", 0x1E: "Transmission", 0x26: "Tyre pressure",
    0x28: "Brakes & stability", 0x2A: "Brake booster", 0x2B: "Brake booster",
    0x30: "Steering", 0x53: "Airbag", 0x60: "Instruments", 0x61: "Head-up display",
    0xB0: "Radar", 0xB5: "Front camera", 0xEF: "Gateway",
}


def addresses_for(system, addrs):
    """Where to ask a system. Engine computers get one engine address; add_honda in the
    backend copies their readings to the other two. Everything else is asked at each of
    its non-engine addresses, so whichever one a given car uses is reached."""
    if addrs & ENGINE and ("FI" in system or system in ("CANPGMFI", "CANDIE")):
        return [0x10]
    rest = sorted(addrs - ENGINE) or sorted(addrs)
    return rest


def build(hds, maker_path):
    rng = random.Random(1)
    db = sqlite3.connect(maker_path)
    db.executescript(
        "DROP TABLE IF EXISTS honda_signal; DROP TABLE IF EXISTS honda_request;"
        "CREATE TABLE honda_request (id INTEGER PRIMARY KEY, to_id TEXT, from_id TEXT, code TEXT);"
        "CREATE TABLE honda_signal (id INTEGER PRIMARY KEY, request INTEGER, name TEXT, system TEXT,"
        " first INTEGER, length INTEGER, mul REAL, div REAL, plus REAL, unit TEXT, decimals INTEGER,"
        " states TEXT);"
    )
    req_id = {}
    rows_sig = []

    def request_for(addr, did):
        to = f"18DA{addr:02X}F1"
        code = f"22{did:04X}"
        key = (to, code)
        if key not in req_id:
            req_id[key] = len(req_id)
            db.execute("INSERT INTO honda_request VALUES (?,?,?,?)",
                       (req_id[key], to, f"18DAF1{addr:02X}", code))
        return req_id[key]

    kept = 0
    for k, parts in hds["parts"].items():
        m = hds["meta"][k]
        sy = m["system"]
        if hds["fam"].get(sy) != "VCAN" or sy not in hds["sys_addr"]:
            continue
        first_cid = m["convs"].split(",")[0].strip() if m["convs"] else ""
        cv = hds["conv"].get(int(first_cid)) if first_cid.isdigit() else None
        if m["convs"] and cv is None:
            continue
        if cv and not (cv["states"] or (cv["eq"] == 0 and len(cv["coef"]) == 2)):
            continue
        o = to_obd(parts, cv)
        if o is None or not valid(parts, cv, o, rng):
            continue
        name = (m["desc"] or "").strip() or m["symbol"]
        unit = o["unit"] or ("" if (m["unit"] or "").strip() in ("", "<no units>", "-1") else m["unit"].strip())
        for addr in addresses_for(sy, hds["sys_addr"][sy]):
            rid = request_for(addr, m["did"])
            module = MODULE.get(addr, hds["disp"].get(sy, sy))
            rows_sig.append((rid, name, module, o["first"], o["length"], o["mul"], o["div"],
                             o["plus"], unit, o["decimals"],
                             json.dumps(o["states"]) if o["states"] is not None else None, m["symbol"]))
        kept += 1

    addr_of = dict((rid, to) for (to, _), rid in req_id.items())
    # A signal served by more than one DID at an address is one reading: keep the first.
    seen_field = set()
    collapsed = []
    for row in rows_sig:
        rid, name, module, first, length, mul, div, plus, unit, dec, states, symbol = row
        field = (addr_of[rid], name, first, length, mul, div, plus, states)
        if field in seen_field:
            continue
        seen_field.add(field)
        collapsed.append(row)
    # A reading's name must be unique within its computer: name, then "name (module)",
    # then the symbol, then a number, so it is always resolved.
    by_addr = collections.defaultdict(set)
    final = []
    for rid, name, module, first, length, mul, div, plus, unit, dec, states, symbol in collapsed:
        a = addr_of[rid]
        base = name
        for cand in (base, f"{base} ({module})", f"{base} [{symbol}]",
                     *(f"{base} #{n}" for n in range(2, 99))):
            if cand not in by_addr[a]:
                name = cand
                break
        by_addr[a].add(name)
        final.append((rid, name, module, first, length, mul, div, plus, unit, dec, states))
    db.executemany(
        "INSERT INTO honda_signal (request, name, system, first, length, mul, div, plus, unit,"
        " decimals, states) VALUES (?,?,?,?,?,?,?,?,?,?,?)", final)

    db.execute("CREATE INDEX honda_signal_request ON honda_signal(request)")
    db.commit()
    print(f"signals kept {kept}, signal rows {len(final)}, requests {len(req_id)}")
    db.close()


if __name__ == "__main__":
    hds = load_hds(sys.argv[1])
    build(hds, sys.argv[2] if len(sys.argv) > 2 else "maker-readings.sqlite")
