# Adapter reset identification — 2026-12-01

AUTO-017 / F03.02 / #19 / #33. Baseline 4ba62051.
Sources: [MeatPi ELM327 commands](https://docs.meatpi.com/wican-usb/reference/elm327-commands/), [ELM327-emulator documented OBDLink SX reset](https://ircama.github.io/ELM327-emulator/), [ELM-USB commands](https://www.obdtester.com/elm-usb-commands). Independently authored validation and synthetic fixtures.

- Previously any formatted ATZ response (including empty or error text) became elm_version, and initialization could continue. Require a recognized complete banner, permit leading NUL/CR/LF and one exact echo, reject extra lines, malformed versions and error text. Initial ELM327, documented ELM-USB and STN identification forms only; no authenticity claim and other adapter-specific banners may require fixtures.
- Reset clears old protocol, freeze-frame flag, identification and capability evidence. Any initialization failure disconnects, including direct init() calls. No automatic replay, extra vehicle request, or write command.
- Four regression functions cover compatible banners, invalid responses, stopping before ATE0, and direct initialization cleanup. No dependencies.
- Candidate: legacy backend only; coordinate port into extracted backend/core/src/obd.rs during native migration. Local pinned formatter/compilation unavailable; exact-head CI/review and physical adapter validation pending. No general recovery or hardware compatibility claim.
