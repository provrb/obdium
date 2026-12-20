// What the values in a computer's blocks are, where that is published. The
// car only sends each value's formula, so a name is only used when the value
// is of the kind it says (see blocks.ts). That catches most of what a list
// made for a slightly different computer gets wrong, but not all: two
// percentages look alike. Names not seen on such a car are marked for it.
//
// Each line is one block: its number, where it's from, then its values in
// order, split by "|". A value is "Name:Kind", or several of those split by
// ";" when the computer may have one of a few layouts; the unit the car sends
// picks. An empty value has no published name. A kind left out is the one in
// USUAL. "Plain" is a value with no unit: a count, a state or a text.
//
// Sources, all public; nothing is taken from Ross-Tech's label files:
const SOURCES: Record<string, string> = {
  R0: "https://www.ross-tech.com/vag-com/m_blocks/001-009.html",
  R1: "https://www.ross-tech.com/vag-com/m_blocks/010-019.html",
  R2: "https://www.ross-tech.com/vag-com/m_blocks/020-029.html",
  R3: "https://www.ross-tech.com/vag-com/m_blocks/030-049.html",
  R5: "https://www.ross-tech.com/vag-com/m_blocks/050-059.html",
  R6: "https://www.ross-tech.com/vag-com/m_blocks/060-069.html",
  R7: "https://www.ross-tech.com/vag-com/m_blocks/070-079.html",
  R8: "https://www.ross-tech.com/vag-com/m_blocks/080-085.html",
  R9: "https://www.ross-tech.com/vag-com/m_blocks/090-098.html",
  R99: "https://www.ross-tech.com/vag-com/m_blocks/099-100.html",
  R10: "https://www.ross-tech.com/vag-com/m_blocks/101-109.html",
  R11: "https://www.ross-tech.com/vag-com/m_blocks/110-119.html",
  R12: "https://www.ross-tech.com/vag-com/m_blocks/120-129.html",
  // A 2.5 litre five-cylinder (07K 906 032 T) logging blocks 31 and 32
  F31: "https://forums.ross-tech.com/index.php?threads/24149/",
  // Block 93 on a 2.5 (07K 906 032 BS), answered by Ross-Tech
  F93: "https://forums.ross-tech.com/index.php?threads/23577/",
  // Ross-Tech's automatic gearbox fluid check
  AT: "https://www.ross-tech.com/vag-com/cars/autotrans.html",
  // A fluid change guide for the Golf's six-speed automatic (09G)
  AT6: "https://www.blauparts.com/install_instructions/205-aisin-09g-09m-6spd-audi-vw-transmission-fluid-change-how-to-instructions.pdf",
  // Ross-Tech's wiki on the Golf's ABS (MK60)
  ABS: "http://wiki.ross-tech.com/wiki/index.php/VW_Golf_(1K)_Brake_Electronics_(MK60)",
  // A Golf 5 owner's decoding of the same ABS's blocks
  ABS2: "https://forums.ross-tech.com/index.php?threads/29798/",
  // Ross-Tech's wiki on the Golf's power steering
  EPS: "http://wiki.ross-tech.com/wiki/index.php/VW_Golf_(1K)_Steering_Assist",
};

/** The kind most names are, so the lists needn't say it each time. */
const USUAL: Record<string, string> = {
  "Engine speed": "Speed",
  "Target idle speed": "Speed",
  "Coolant temperature": "Temperature",
  "Intake air temperature": "Temperature",
  "Engine load": "Percentage",
  "Throttle angle": "Percentage",
  "Ignition timing": "Angle",
  "Supply voltage": "Voltage",
  "Injection time": "Time",
  "Vehicle speed": "Road speed",
};

// Ross-Tech's layout for the group's petrol engines from about 2000, which
// it gives for where nothing more exact is known. Blocks marked "!" were
// seen on a 2.5 like the Golf's, or matched its standard readings. Values
// for a second bank or a sixth cylinder are left out: the 2.5 has neither.
const ENGINE = `
1 R0 !|Engine speed|Coolant temperature|Lambda correction:Percentage|Basic setting conditions:Plain
2 R0|Engine speed|Engine load|Injection time|Intake air mass:Air flow;Intake manifold pressure:Pressure
3 R0|Engine speed|Intake air mass:Air flow;Intake manifold pressure:Pressure|Throttle angle|Ignition timing
4 R0|Engine speed|Supply voltage|Coolant temperature|Intake air temperature
5 R0|Engine speed|Engine load|Vehicle speed|Operating state:Plain
6 R0|Engine speed|Engine load|Intake air temperature|Altitude correction:Percentage
8 R0|Brake pedal:Plain|Supply voltage
10 R1|Engine speed|Engine load|Throttle angle|Ignition timing
11 R1|Engine speed|Coolant temperature|Intake air temperature|Ignition timing
14 R1|Engine speed|Engine load|Misfires, all cylinders:Plain|Misfire detection:Plain
15 R1|Misfires, cylinder 1:Plain|Misfires, cylinder 2:Plain|Misfires, cylinder 3:Plain|Misfire detection:Plain
18 R1|Misfire check, lowest engine speed:Speed|Misfire check, highest engine speed:Speed|Misfire check, lowest load:Percentage|Misfire check, highest load:Percentage
16 R1|Misfires, cylinder 4:Plain|Misfires, cylinder 5:Plain||Misfire detection:Plain
20 R2|Knock retard, cylinder 1:Angle|Knock retard, cylinder 2:Angle|Knock retard, cylinder 3:Angle|Knock retard, cylinder 4:Angle
21 R2|Knock retard, cylinder 5:Angle
22 R2|Engine speed|Engine load|Knock retard, cylinder 1:Angle|Knock retard, cylinder 2:Angle
23 R2|Engine speed|Engine load|Knock retard, cylinder 3:Angle|Knock retard, cylinder 4:Angle
24 R2|Engine speed|Engine load|Knock retard, cylinder 5:Angle
26 R2|Knock sensor, cylinder 1:Voltage|Knock sensor, cylinder 2:Voltage|Knock sensor, cylinder 3:Voltage|Knock sensor, cylinder 4:Voltage
27 R2|Knock sensor, cylinder 5:Voltage
28 R2|Engine speed|Engine load|Coolant temperature|Knock control test:Plain
30 R3|Front oxygen sensor state:Plain|Rear oxygen sensor state:Plain
31 F31 !|Lambda, actual:Plain|Lambda, target:Plain
32 F31 !|Learned fuel correction, idle:Percentage|Learned fuel correction, part load:Percentage
33 R3|Lambda correction:Percentage|Front oxygen sensor voltage:Voltage
34 R3|Engine speed|Exhaust temperature:Temperature|Front oxygen sensor response:Plain|Front oxygen sensor ageing test:Plain
36 R3|Rear oxygen sensor test:Plain|Rear oxygen sensor voltage:Voltage|Readiness:Plain
37 R3|Engine load|Rear oxygen sensor voltage:Voltage|Rear oxygen sensor correction:Plain;Rear oxygen sensor correction:Time|Rear oxygen sensor test:Plain
41 R3|Front oxygen sensor heater resistance:Resistance|Front oxygen sensor heater:Plain;Front oxygen sensor heater:Percentage|Rear oxygen sensor heater resistance:Resistance|Rear oxygen sensor heater:Plain
43 R3|Engine speed|Exhaust temperature:Temperature|Rear oxygen sensor voltage:Voltage|Rear oxygen sensor ageing test:Plain
48 R3|Catalytic converter heat test mode:Plain|Catalytic converter heat test steps:Plain||Catalytic converter heat test:Plain
46 R3|Engine speed|Catalytic converter temperature:Temperature|Catalytic converter efficiency:Plain|Catalytic converter test:Plain
50 R5|Engine speed|Target idle speed|A/C request:Plain|A/C compressor:Plain
51 R5|Engine speed|Target idle speed|Gear:Plain|Supply voltage
52 R5|Engine speed|Target idle speed|A/C ready:Plain|Rear window heater:Plain
53 R5|Engine speed|Target idle speed|Supply voltage|Alternator load:Percentage
54 R5|Engine speed|Operating state:Plain|Accelerator pedal:Percentage|Throttle angle
55 R5|Engine speed|||Idle loads (A/C, gear, heater, steering):Plain
57 R5|Engine speed|Target idle speed|A/C compressor:Plain|A/C pressure sensor:Percentage
56 R5|Engine speed|Target idle speed||Idle loads (A/C, gear, heater, steering):Plain
60 R6|Throttle sensor 1:Percentage|Throttle sensor 2:Percentage|Throttle adaptation step:Plain|Throttle adaptation:Plain
61 R6|Engine speed|Supply voltage|Throttle motor drive:Percentage|Loads (A/C, gear, heater):Plain
62 R6|Throttle sensor 1:Percentage|Throttle sensor 2:Percentage|Accelerator pedal sensor 1:Percentage|Accelerator pedal sensor 2:Percentage
63 R6|Accelerator pedal sensor 1:Percentage|Learned kick-down point:Percentage|Kick-down switch:Plain|Kick-down adaptation:Plain
64 R6|Throttle sensor 1, learned closed:Voltage|Throttle sensor 2, learned closed:Voltage|Throttle sensor 1, limp-home gap:Voltage|Throttle sensor 2, limp-home gap:Voltage
66 R6|Vehicle speed|Brake, clutch and cruise switches:Plain|Cruise control set speed:Road speed|Cruise control stalk:Plain
71 R7|Leak test switch:Plain|Leak test fault:Plain|Leak test stage:Plain|Leak test:Plain
70 R7|EVAP purge valve:Percentage|Lambda change in purge test:Percentage||EVAP purge test:Plain
77 R7|Engine speed|Engine air mass:Air flow|Secondary air mass:Air flow;Secondary air mass:Plain|Secondary air test:Plain
80 R8|Computer maker:Plain|Date made:Plain|Change status:Plain|Test stand:Plain
81 R8|VIN stored in the engine computer:Plain|Serial number:Plain|Type approval number:Plain
82 R8|Programming tool code:Plain|Date programmed:Plain|Hardware type:Plain|Software type:Plain
90 R9|Engine speed|Exhaust camshaft valve:Percentage;Exhaust camshaft valve:Plain|Exhaust cam advance, target:Angle|Exhaust cam advance, actual:Angle
91 R9|Engine speed|Camshaft valve:Percentage|Intake cam advance, target:Angle|Intake cam advance, actual:Angle
93 F93 !|Engine speed;Intake cam phase:Angle|Cam phase difference:Angle|Cam to crank angle (timing chain stretch):Angle|Largest cam to crank angle:Angle
94 R9|Engine speed|Intake cam position:Angle|Cam timing test:Plain
95 R9|Engine speed|Engine load|Coolant temperature
97 R9|Engine speed|Engine load|Intake temperature:Temperature;Intake manifold pressure:Pressure|Intake manifold flap:Plain
99 R99|Engine speed|Coolant temperature|Lambda correction:Percentage|Lambda control:Plain
100 R99|Readiness:Plain|Coolant temperature||OBD state:Plain
101 R10|Engine speed|Engine load|Injection time|Intake air mass:Air flow;Intake manifold pressure:Pressure
102 R10|Engine speed|Coolant temperature|Intake air temperature|Injection time
104 R10|Engine temperature at start:Temperature|Cold start adaptation 1:Percentage|Cold start adaptation 2:Percentage|Cold start adaptation 3:Percentage
107 R10|Engine speed|Average lambda correction:Percentage||Lambda control test:Plain
110 R11|Engine speed|Coolant temperature|Injection time|Throttle angle
113 R11|Engine speed|Engine load|Throttle angle|Air pressure:Pressure
114 R11|Requested load:Percentage|Requested load, corrected:Percentage|Actual load:Percentage
116 R11|Engine speed|Fuel correction:Percentage|Coolant temperature correction:Percentage|Intake air temperature correction:Percentage
120 R12|Engine speed|Torque asked by traction control:Torque|Engine torque:Torque|Traction control intervening:Plain
122 R12|Engine speed|Torque asked by the gearbox:Torque|Engine torque:Torque|Gearbox intervening:Plain
125 R12|Hears the gearbox:Plain|Hears the brakes:Plain|Hears the instruments:Plain|Hears the climate control:Plain
126 R12|Hears the cruise control:Plain|Hears the steering angle sensor:Plain|Hears the airbag:Plain|Hears the body electrics:Plain
127 R12|Hears the all-wheel drive:Plain|Hears the level control:Plain|Hears the steering wheel:Plain
`;

// Block 1's speeds are in a 09G overhaul manual seen only in part, and fit
// the Golf: engine speed with the standard one, the turbine a little slower
// in park, the output still.
const GEARBOX = `
1 -|Engine speed|Turbine speed:Speed|Output speed:Speed
5 AT|Gearbox fluid temperature:Temperature
6 AT6 !|Gearbox fluid temperature:Temperature
`;

const BRAKES = `
1 ABS2|Wheel speed, front left:Road speed|Wheel speed, front right:Road speed|Wheel speed, rear left:Road speed|Wheel speed, rear right:Road speed
2 ABS2||||Parking brake:Plain
3 ABS2|Brake pedal:Plain|Brake warning light:Plain|ABS warning light:Plain|Stability control warning light:Plain
4 ABS !|Steering angle:Angle|Sideways acceleration:Acceleration|Turn rate (yaw):Turn rate
5 ABS !|Brake pressure:Pressure|Steering angle sensor state:Plain
6 ABS !|Forward acceleration:Acceleration
7 ABS2|Stability control off button:Plain
10 ABS2|Trailer:Plain|Front brake disc wiping:Plain|Driver's door:Plain|Reverse gear:Plain
125 ABS2|Hears the engine:Plain|Hears the steering angle sensor:Plain||Hears the gearbox:Plain
126 ABS2|Hears the instruments:Plain|Hears the gateway:Plain|Hears the immobilizer:Plain|Hears the power steering:Plain
`;

const STEERING = `
1 EPS !||Steering torque:Torque;Steering torque:Plain
4 EPS !||Ignition on:Plain
7 EPS !|Steering angle:Angle
`;

export interface Named {
  /** Name and kind, one of each layout it may have. */
  values: ([string, string][] | null)[];
  source: string | null;
  /** Seen on a car like this one, not only published as usual. */
  seen: boolean;
}

function parse(table: string): Record<number, Named> {
  const blocks: Record<number, Named> = {};
  for (const line of table.trim().split("\n")) {
    const [head, ...values] = line.split("|");
    const [block, source, mark] = head.trim().split(" ");
    blocks[Number(block)] = {
      source: SOURCES[source] ?? null,
      seen: mark === "!",
      values: values.map((value) =>
        value.trim()
          ? value.split(";").map((one) => {
              const [name, kind] = one.split(":");
              return [name.trim(), (kind ?? USUAL[name.trim()] ?? "").trim()] as [string, string];
            })
          : null,
      ),
    };
  }
  return blocks;
}

/** By computer number, then block. */
export const NAMED: Record<string, Record<number, Named>> = {
  "01": parse(ENGINE),
  "02": parse(GEARBOX),
  "03": parse(BRAKES),
  "44": parse(STEERING),
};
