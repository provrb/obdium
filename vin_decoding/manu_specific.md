# Manufacturer-Specific Information

Part of a VIN means the same thing on every vehicle. The rest is decided by each manufacturer. This page explains which is which, and why some VINs decode into more detail than others.

## How a VIN is put together

| Characters | Name | What it tells you | Decided by |
| --- | --- | --- | --- |
| 1 to 3 | World Manufacturer Identifier (WMI) | Who built the vehicle and where | A shared international standard |
| 4 to 8 | Vehicle descriptor | Model, body style, engine, restraint systems | The manufacturer |
| 9 | Check digit | Used to confirm the VIN is valid | A shared standard, in North America |
| 10 | Model year | The model year | A shared standard |
| 11 | Plant | Which factory built the vehicle | The manufacturer |
| 12 to 17 | Serial number | This vehicle's own number | The manufacturer |

Characters 4 to 8 and 11 are the manufacturer-specific part. A `B` in position 5 can mean one thing on a Chevrolet and something unrelated on a Honda.

## How OBDium decodes it

OBDium can't work out the manufacturer's part from the VIN alone. It looks it up in the vPIC database, which holds the patterns each manufacturer has filed with NHTSA.

That is why details such as airbag locations, the number of cylinders, or traction control only appear when the manufacturer reported them for that model and year.

## Why some VINs show less

- **The vehicle was not sold in the United States.** Manufacturers only file patterns with NHTSA for vehicles sold there. A European or Asian market vehicle may decode down to its manufacturer and year, and no further.
- **The manufacturer reported less.** Some manufacturers file more detail than others, and older model years often have less.
- **The model year is very new.** A vehicle newer than the database that shipped with your version of OBDium may not be in it yet. Updating OBDium can help.

## Manufacturers that share an identifier

Some manufacturer identifiers are shared between brands that belong to the same company. OBDium uses the rest of the VIN to work out the right make. This was improved in a recent update, so if a make looks wrong, make sure you are on the [latest release](https://github.com/provrb/obdium/releases/latest).

## If something looks wrong

If a VIN decodes to the wrong make or model, or is missing details you know are right, please open an [issue](https://github.com/provrb/obdium/issues). Include the first eleven characters of the VIN and what you expected to see. You do not need to share the serial number at the end.
