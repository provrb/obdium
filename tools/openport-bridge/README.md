# Tactrix Openport 2.0 bridge

    OBDium -> tcp://127.0.0.1:35000 -> bridge.py -> op20pt32.dll -> car

## Install (once)
1. The official Tactrix Openport driver.
2. Python 3, **32-bit** ("Windows installer (32-bit)" on python.org).
3. This branch of OBDium.

## Run
1. Cable into the car and the PC, ignition ON.
2. `py -3-32 bridge.py` and leave the window open.
3. In OBDium pick `tcp://127.0.0.1:35000`, protocol 6, Connect.

Stop with Ctrl+C. The log is `bridge.log` (it can contain the car's VIN).

## Limits
- CAN 11-bit at 500k and 250k. No K-line, no 29-bit IDs. Generic OBD-II only.
- Not tested with the real DLL, cable or car. Start read-only:
  "Clear codes" really clears them.

## Test without a car
Run `python3 fake_car.py`, then connect OBDium to the same port.
