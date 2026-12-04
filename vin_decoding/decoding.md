# Decoding a VIN

A VIN (vehicle identification number) is the 17-character code unique to every vehicle. The **VIN Decoding** panel turns one into details about that vehicle, such as its make, model, year, engine, and safety equipment.

Decoding works fully offline and does not need a vehicle or an adapter. You can decode any VIN, not just your own.

## Decode a VIN

1. Open the **VIN Decoding** panel.
2. Type or paste the 17-character VIN.
3. Click **Decode**.

Each detail OBDium finds appears as its own card. Details that are not known for that vehicle are left out, so some VINs show more cards than others.

## Where to find a VIN

- On the dashboard, at the bottom of the windshield on the driver's side
- On a sticker inside the driver's door frame
- On your registration and insurance documents

When you are connected to a vehicle, OBDium also reads its VIN and shows it at the top of the app.

A VIN never contains the letters I, O, or Q, since they look too much like 1 and 0. If yours seems to, check it again.

## What you can learn

What is shown depends on the vehicle, but can include:

- Make, model, and model year
- Manufacturer and where the vehicle was built
- Body style, doors, and drive type
- Engine details, such as the number of cylinders and fuel type
- Safety equipment, such as airbag locations and traction control

## Searching the results

A decoded VIN can produce a lot of cards. Type in the search box at the top of the app to show only the ones that match, for example `airbag` or `engine`.

## Exporting the results

Click **Export** to save the decoded details to a file. The button becomes available once a VIN has been decoded.

## Where the data comes from

OBDium decodes VINs using a local copy of the vPIC database from the United States' National Highway Traffic Safety Administration (NHTSA). It ships with the app and is unpacked the first time you open it, which is why OBDium needs more storage than you might expect. See [System Requirements](../before_you_start/system_requirements.md).

Since the data is from NHTSA, vehicles sold in the United States decode most completely. See [Manufacturer-Specific Information](manu_specific.md) for what to expect from other vehicles.

## If a VIN will not decode

- Check that it is exactly 17 characters, with no spaces.
- Check for characters that are easy to confuse, such as `S` and `5`, or `B` and `8`.
- Vehicles built before 1981 do not use the 17-character format and can't be decoded.
- A vehicle that was never sold in the United States may decode only partly, or not at all.

## Hiding your VIN

Your VIN identifies your vehicle, so you may not want it in a screenshot. Turn on **Show partial VIN** in [Preferences](../reference/preferences.md) to show only its first six characters at the top of the app.
