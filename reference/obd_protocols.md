# OBD Protocols Explained

An OBD-II protocol is the language a vehicle speaks over its diagnostic port. There are several, and your vehicle uses one of them. You almost never need to know which, since OBDium works it out for you.

## The short version

Leave **OBD-II Protocol** on **Automatic**. When you connect, the adapter tries each protocol until the vehicle answers, then remembers it.

This page is for when you are curious, or when automatic detection is slow or fails and you want to set the protocol yourself.

## The protocols

These are the options in the **OBD-II Protocol** list on the connection screen.

| Protocol | Commonly used by |
| --- | --- |
| SAE J1850 PWM (41.6k) | Ford vehicles before 2008 |
| SAE J1850 VPW (10.4k) | General Motors vehicles before 2008 |
| ISO 9141-2 (5 baud init) | Chrysler, European, and Asian vehicles, roughly 1996 to 2004 |
| ISO 14230-4 KWP (5 baud init) | European and Asian vehicles, roughly 2003 onwards |
| ISO 14230-4 KWP (fast init) | Same as above, with a quicker start-up |
| ISO 15765-4 CAN (11 bit ID, 500k) | Most vehicles from 2008 onwards |
| ISO 15765-4 CAN (29 bit ID, 500k) | Some vehicles from 2008 onwards, including many Hondas |
| ISO 15765-4 CAN (11 bit ID, 250k) | Less common CAN variant |
| ISO 15765-4 CAN (29 bit ID, 250k) | Less common CAN variant |

The "commonly used by" column is a rule of thumb, not a guarantee. Manufacturers changed over at different times.

## Which one does my vehicle use?

- **2008 or newer, sold in the United States:** CAN. It has been required there since the 2008 model year.
- **Older than that:** it depends on the make. The table above is a starting point.

The easiest way to be sure is to connect on **Automatic** and let the adapter find it. You can then ask the adapter which protocol it settled on by sending `ATDP` in [the terminal](terminal.md).

## When to set it by hand

- **Connecting is slow every time.** Automatic detection tries the protocols one by one. Picking the right one skips the search.
- **Automatic fails on an older vehicle.** Some older vehicles answer slowly, and choosing the protocol directly can help.

If you pick a protocol your vehicle does not use, it will not connect. Switch back to **Automatic** if you are not sure.

## What the names mean

You do not need this to use OBDium, but in case you are wondering:

- **SAE** and **ISO** are the organizations that published each standard.
- **CAN** (Controller Area Network) is the modern standard. It is faster and is what every recent vehicle uses.
- **11 bit** and **29 bit** are the two lengths of address CAN can use.
- **500k** and **250k** are speeds, in bits per second.
- **5 baud init** and **fast init** are two ways of starting a conversation with the vehicle.

## Related

- [Choosing a Port by Hand](../connecting/choosing_port.md)
- [Connected but No Data](../troubleshooting/no_data.md)
