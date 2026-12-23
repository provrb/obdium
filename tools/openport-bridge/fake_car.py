"""Test only: runs the bridge against a simulated car on TCP port 35000."""
import bridge

class FakeCar:
    VIN = b"WBA8E9G50GNT12345"
    def __init__(self): self.queue = []
    def connect(self, baud): self.baud = baud
    def disconnect(self): pass
    def close(self): pass
    def voltage(self): return 12.4
    def clear_rx(self): self.queue = []
    def send(self, can_id, req):
        table = {b"\x01\x00": b"\x41\x00\xBE\x3F\xA8\x13", b"\x01\x0C": b"\x41\x0C\x0C\x80",
                 b"\x09\x02": b"\x49\x02\x01" + self.VIN, b"\x03": b"\x43\x01\x03\x01",
                 b"\x04": b"\x44"}
        if self.baud == 500000 and req in table:
            self.queue.append((0x7E8, 0, table[req]))
    def read(self, ms): return self.queue.pop(0) if self.queue else None

if __name__ == "__main__":
    bridge.serve(FakeCar(), 35000)
