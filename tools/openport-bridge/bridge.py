"""ELM327 -> J2534 bridge: lets OBDium use a Tactrix Openport 2.0.

OBDium <-> tcp://127.0.0.1:35000 <-> this script <-> op20pt32.dll <-> car

Needs 32-bit Python on Windows (the Tactrix DLL is 32-bit), nothing else.
Supports CAN 11-bit at 500k and 250k. No K-line, no 29-bit IDs.
"""
import argparse
import ctypes as C
import logging
import socket
import struct
import sys
import time

log = logging.getLogger("bridge")

# --- J2534 04.04 constants ---
ISO15765 = 6
FLOW_CONTROL_FILTER = 3
FRAME_PAD = 0x40
TX_MSG_TYPE, START_OF_MESSAGE, TX_DONE = 0x01, 0x02, 0x08
READ_VBATT, CLEAR_RX_BUFFER = 0x03, 0x08
ERR_TIMEOUT, ERR_NO_FLOW_CONTROL, ERR_BUFFER_EMPTY = 0x09, 0x17, 0x10
FUNCTIONAL_ID, FIRST_PHYSICAL_ID = 0x7DF, 0x7E0


class J2534Error(Exception):
    def __init__(self, func, code, text=""):
        super().__init__(f"{func} failed: 0x{code:02X} {text}")
        self.code = code


class Msg(C.Structure):
    _fields_ = [("ProtocolID", C.c_ulong), ("RxStatus", C.c_ulong),
                ("TxFlags", C.c_ulong), ("Timestamp", C.c_ulong),
                ("DataSize", C.c_ulong), ("ExtraDataIndex", C.c_ulong),
                ("Data", C.c_ubyte * 4128)]


def make_msg(can_id, payload=b""):
    raw = struct.pack(">I", can_id) + payload
    m = Msg(ProtocolID=ISO15765, TxFlags=FRAME_PAD, DataSize=len(raw))
    C.memmove(m.Data, raw, len(raw))
    return m


def find_dll():
    """Read the Tactrix DLL path from the J2534 registry entry."""
    import winreg
    base = r"SOFTWARE\PassThruSupport.04.04"
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, base) as root:
        for i in range(winreg.QueryInfoKey(root)[0]):
            name = winreg.EnumKey(root, i)
            if "openport" in name.lower():
                with winreg.OpenKey(root, name) as key:
                    return winreg.QueryValueEx(key, "FunctionLibrary")[0]
    raise RuntimeError("Openport not found in registry. Install the Tactrix "
                       "driver or pass --dll PATH.")


class Openport:
    """The car side: ISO 15765 (CAN) through the J2534 DLL."""

    def __init__(self, dll_path):
        self.dll = C.WinDLL(dll_path)
        self.device = None
        self.channel = None

    def _call(self, name, *args, ok=(0,)):
        code = getattr(self.dll, name)(*args)
        if code not in ok:
            text = C.create_string_buffer(256)
            self.dll.PassThruGetLastError(text)
            raise J2534Error(name, code, text.value.decode(errors="replace"))
        return code

    def _open(self):
        if self.device is None:
            device = C.c_ulong()
            self._call("PassThruOpen", None, C.byref(device))
            self.device = device

    def connect(self, baud):
        self.disconnect()
        self._open()
        channel = C.c_ulong()
        self._call("PassThruConnect", self.device, ISO15765, 0, baud,
                   C.byref(channel))
        self.channel = channel
        # One flow-control filter per engine/transmission/etc. ECU address.
        mask = make_msg(0xFFFFFFFF)
        for n in range(8):
            pattern = make_msg(FIRST_PHYSICAL_ID + 8 + n)   # ECU -> us
            flow = make_msg(FIRST_PHYSICAL_ID + n)          # us -> ECU
            filter_id = C.c_ulong()
            self._call("PassThruStartMsgFilter", channel, FLOW_CONTROL_FILTER,
                       C.byref(mask), C.byref(pattern), C.byref(flow),
                       C.byref(filter_id))

    def disconnect(self):
        if self.channel is not None:
            self.dll.PassThruDisconnect(self.channel)
            self.channel = None

    def close(self):
        self.disconnect()
        if self.device is not None:
            self.dll.PassThruClose(self.device)
            self.device = None

    def voltage(self):
        self._open()
        millivolts = C.c_ulong()
        self._call("PassThruIoctl", self.device, READ_VBATT, None,
                   C.byref(millivolts))
        return millivolts.value / 1000

    def clear_rx(self):
        self._call("PassThruIoctl", self.channel, CLEAR_RX_BUFFER, None, None)

    def send(self, can_id, payload):
        msg = make_msg(can_id, payload)
        count = C.c_ulong(1)
        self._call("PassThruWriteMsgs", self.channel, C.byref(msg),
                   C.byref(count), 1000)

    def read(self, timeout_ms):
        """One message as (can_id, rx_status, payload), or None."""
        msg = Msg()
        count = C.c_ulong(1)
        self._call("PassThruReadMsgs", self.channel, C.byref(msg),
                   C.byref(count), timeout_ms,
                   ok=(0, ERR_TIMEOUT, ERR_BUFFER_EMPTY))
        if not count.value or msg.DataSize < 4:
            return None
        data = bytes(msg.Data[:msg.DataSize])
        return struct.unpack(">I", data[:4])[0], msg.RxStatus, data[4:]


def elm_frames(can_id, payload, headers, spaces):
    """Rebuild the CAN frames an ELM327 would print for one ECU reply."""
    if len(payload) <= 7:
        frames = [bytes([len(payload)]) + payload]
    else:
        frames = [bytes([0x10 | len(payload) >> 8, len(payload) & 0xFF]) + payload[:6]]
        for i, start in enumerate(range(6, len(payload), 7), 1):
            frames.append(bytes([0x20 | i & 0x0F]) + payload[start:start + 7])
    sep = " " if spaces else ""
    if not headers:
        if len(payload) <= 7:
            return [sep.join(f"{b:02X}" for b in payload)]
        lines = [f"{len(payload):03X}"]
        for i, f in enumerate(frames):
            data = f[2:] if i == 0 else f[1:]
            lines.append(f"{i & 0x0F:X}:{sep}" + sep.join(f"{b:02X}" for b in data))
        return lines
    return [sep.join([f"{can_id:03X}"] + [f"{b:02X}" for b in f]) for f in frames]


class Elm:
    """The app side: answers ELM327 commands."""
    VERSION = "ELM327 v1.5"
    BAUDS = {6: 500000, 8: 250000}

    def __init__(self, car):
        self.car = car
        self.reset()

    def reset(self):
        self.echo, self.linefeeds, self.headers, self.spaces = True, True, False, True
        self.protocol = 0      # what the app asked for (0 = auto)
        self.active = None     # protocol we are connected on

    def handle(self, line):
        """Takes one command, returns the text to write back (with prompt)."""
        cmd = line.replace(" ", "").upper()
        echo = self.echo
        try:
            lines = self._at(cmd[2:]) if cmd.startswith("AT") else self._obd(cmd)
        except (J2534Error, OSError) as e:
            log.error("%s", e)
            self.active = None
            self.car.close()
            lines = ["CAN ERROR"]
        eol = "\r\n" if self.linefeeds else "\r"
        return (line + eol if echo else "") + eol.join(lines) + eol + eol + ">"

    def _at(self, arg):
        if arg in ("Z", "WS", "D"):
            self.reset()
            return [self.VERSION] if arg != "D" else ["OK"]
        if arg == "I":
            return [self.VERSION]
        if arg == "RV":
            return [f"{self.car.voltage():.1f}V"]
        if arg in ("DP", "DPN"):
            number = self.active or self.protocol
            if arg == "DPN":
                return [str(number)]
            names = {6: "ISO 15765-4 (CAN 11/500)", 8: "ISO 15765-4 (CAN 11/250)"}
            return [names.get(number, "AUTO")]
        if arg[:1] in "ELHS" and arg[1:] in ("0", "1"):
            name = {"E": "echo", "L": "linefeeds", "H": "headers", "S": "spaces"}[arg[0]]
            setattr(self, name, arg[1] == "1")
            return ["OK"]
        if arg.startswith(("SP", "TP")):
            digit = arg[2:].lstrip("A") or "0"
            if digit not in "0123456789":
                return ["?"]
            self.protocol, self.active = int(digit), None
            return ["OK"]
        if arg.startswith(("AT", "ST", "AL", "CAF", "M")):   # timing etc.: harmless
            return ["OK"]
        return ["?"]           # never claim to support what we don't

    def _obd(self, cmd):
        # A trailing single digit ("010C1") is the ELM "expected replies" hint.
        if len(cmd) % 2:
            cmd = cmd[:-1]
        try:
            request = bytes.fromhex(cmd)
        except ValueError:
            return ["?"]
        if not 1 <= len(request) <= 7:
            return ["?"]

        if self.active is None:
            if self.protocol == 0:
                candidates = [6, 8]
            elif self.protocol in self.BAUDS:
                candidates = [self.protocol]
            else:
                return ["UNABLE TO CONNECT"]
            for number in candidates:
                self.car.connect(self.BAUDS[number])
                # Probe with the harmless 0100, never with the user's request.
                try:
                    found = self._request(b"\x01\x00")
                except J2534Error as e:
                    log.warning("protocol %d: %s", number, e)
                    continue
                if found:
                    self.active = number
                    break
            else:
                self.car.disconnect()
                return ["UNABLE TO CONNECT"]

        replies = self._request(request)
        if not replies:
            return ["NO DATA"]
        out = []
        for can_id, payload in sorted(replies, key=lambda r: r[0]):
            out += elm_frames(can_id, payload, self.headers, self.spaces)
        return out

    def _request(self, request):
        sid = request[0]
        self.car.clear_rx()
        try:
            self.car.send(FUNCTIONAL_ID, request)
        except J2534Error as e:
            if e.code != ERR_NO_FLOW_CONTROL:
                raise
            self.car.send(FIRST_PHYSICAL_ID, request)   # engine ECU only

        replies = []
        now = time.monotonic()
        deadline, hard_stop = now + 1.0, now + 8.0
        while time.monotonic() < min(deadline, hard_stop):
            msg = self.car.read(20)
            if msg is None:
                continue
            can_id, status, payload = msg
            if status & (TX_MSG_TYPE | TX_DONE) or not 0x7E8 <= can_id <= 0x7EF:
                continue
            if status & START_OF_MESSAGE:               # long reply on its way
                deadline = time.monotonic() + 2.0
                continue
            if len(payload) >= 3 and payload[0] == 0x7F and payload[1] == sid:
                if payload[2] == 0x78:                  # "busy, please wait"
                    deadline = time.monotonic() + 5.0
                    continue
            elif not payload or payload[0] != sid + 0x40:
                continue                                # late reply to old request
            replies.append((can_id, payload))
            deadline = time.monotonic() + 0.1           # give other ECUs a moment
        return replies


def serve_client(client, elm):
    """Answers one connected app until it disconnects."""
    buffer = bytearray()
    while True:
        chunk = client.recv(256)
        if not chunk:
            return
        for byte in chunk:
            if byte == 0x0D:
                line = buffer.decode("ascii", errors="ignore").strip()
                buffer.clear()
                # A web page can also reach 127.0.0.1. Hang up on HTTP before
                # anything in its body can be read as a car command.
                if "HTTP/" in line.upper():
                    log.warning("Refused an HTTP request")
                    return
                if line:
                    reply = elm.handle(line)
                    log.info("%-8s -> %r", line, reply)
                    client.sendall(reply.encode("ascii"))
            elif byte not in (0x00, 0x0A):
                buffer.append(byte)
            if len(buffer) > 64:        # no ELM command is this long
                return


def serve(car, port):
    """Listens on this PC only and serves one app at a time."""
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as server:
        server.bind(("127.0.0.1", port))
        server.listen()
        server.settimeout(0.5)          # keeps Ctrl+C working on Windows
        log.info("Bridge ready. In OBDium pick tcp://127.0.0.1:%d", port)
        while True:
            try:
                client, _ = server.accept()
            except socket.timeout:
                continue
            with client:
                client.settimeout(None)
                try:
                    serve_client(client, Elm(car))
                except OSError as e:
                    log.info("App disconnected: %s", e)
                finally:
                    car.disconnect()


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=int, default=35000)
    ap.add_argument("--dll", help="path to op20pt32.dll (default: from registry)")
    args = ap.parse_args()

    logging.basicConfig(level=logging.INFO, format="%(asctime)s %(message)s",
                        handlers=[logging.StreamHandler(),
                                  logging.FileHandler("bridge.log", encoding="utf-8")])
    if struct.calcsize("P") != 4:
        sys.exit("Run this with 32-bit Python: the Tactrix DLL is 32-bit.")

    car = Openport(args.dll or find_dll())
    try:
        serve(car, args.port)
    except KeyboardInterrupt:
        pass
    finally:
        car.close()


if __name__ == "__main__":
    main()
