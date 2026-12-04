# Understanding a Trouble Code

A trouble code looks cryptic, but every part of it means something. This page explains how to read a code and what OBDium shows you when you open one.

## What OBDium shows

Click a code in the **Trouble Codes** panel to open it. You will see:

- **A description** of the fault, from OBDium's offline database.
- **Its status** and what that means: stored, pending, or permanent.
- **Which system** it belongs to, and whether it is generic or manufacturer-specific.
- **When this code was set**, for stored codes. This is the [freeze frame](freeze_frame.md).
- **Explain**, an optional AI explanation for your vehicle. See [Explaining a Code with AI](explain.md).

## Stored, pending, and permanent

| Status | What it means | What to do |
| --- | --- | --- |
| Stored | A confirmed fault. This is usually what turns the check engine light on | Look into it |
| Pending | The vehicle noticed a problem once, but has not confirmed it yet | Keep an eye on it. It becomes stored if it happens again, or goes away if it does not |
| Permanent | A confirmed fault that no scan tool can erase | Fix the cause. It clears itself once the vehicle re-runs its test and passes, which can take a few drives |

## Reading the code itself

Take `P0301` as an example.

**The first letter is the system:**

| Letter | System |
| --- | --- |
| P | Powertrain: engine, transmission, and emissions |
| C | Chassis: brakes, steering, and suspension |
| B | Body: airbags, seats, climate, and so on |
| U | Network: communication between the vehicle's modules |

**The first digit says who defined the code:**

| Digit | Meaning |
| --- | --- |
| 0 | Generic. It means the same on every vehicle |
| 1 | Manufacturer-specific. Its meaning depends on the make |

Digits 2 and 3 can be either, depending on the letter.

**The rest narrows it down.** The third character points to an area, such as fuel and air or ignition, and the last two digits identify the exact fault. In `P0301`, that is a misfire on cylinder 1.

## Manufacturer-specific codes

OBDium tells you when a code is manufacturer-specific. For these codes, the description comes from a general database and may not be right for your make. The same code can mean different things on a Ford and a Volkswagen.

For a manufacturer-specific code, search for the code together with your vehicle's make, or use [Explain](explain.md), which takes your vehicle into account.

## A code is a starting point

A code tells you what the vehicle noticed, not always what is broken. A misfire code could be a spark plug, a coil, an injector, or a vacuum leak. Check the likely causes before replacing parts.

OBDium is a diagnostic aid. For anything that affects safety, have a qualified mechanic confirm the fault.
