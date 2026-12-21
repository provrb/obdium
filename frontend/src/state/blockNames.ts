// What the values in a computer's blocks are, where that is published. The
// car only sends each value's formula, so a name is only used when the value
// is of the kind it says (see blocks.ts). That catches most of what a list
// made for a slightly different computer gets wrong, but not all: two
// percentages look alike. Names not seen on such a car are marked for it, and
// names with no published source say they are not confirmed on any car.
//
// Each line is one block: its number, where it's from ("-" for nowhere, or
// several split by ","), then its values in order, split by "|". A "!" after
// the source marks values seen on a car: "!" for all of them, "!1,2" for those
// places only. A value is "Name:Kind", or several of those split by ";" when
// the computer may have one of a few layouts; the unit the car sends picks.
// An empty value has no published name. A kind left out is the one in USUAL.
// "Plain" is a value with no unit: a count, a state or a text.
//
// Where the values in each computer's blocks are named, by computer and block.
// Drawn from published VAG measuring-block references.
const SOURCES: Record<string, string> = {
  R0: "https://www.ross-tech.com/vag-com/m_blocks/001-009.html",
  R1: "https://www.ross-tech.com/vag-com/m_blocks/010-019.html",
  R2: "https://www.ross-tech.com/vag-com/m_blocks/020-029.html",
  R3: "https://www.ross-tech.com/vag-com/m_blocks/030-049.html",
  R5: "https://www.ross-tech.com/vag-com/m_blocks/050-059.html",
  R6: "https://www.ross-tech.com/vag-com/m_blocks/060-069.html",
  R7: "https://www.ross-tech.com/vag-com/m_blocks/070-079.html",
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
// it gives for where nothing more exact is known. It is not used for diesels
// (see blocks.ts). Blocks marked "!" were seen on a 2.5 like the Golf's, or
// matched its standard readings, so the mark only holds for engine computers
// like its own (ENGINE_FAMILY). Values and blocks for a second bank or a
// sixth cylinder are left out: the 2.5 has neither. Blocks 80 to 82 say who
// the computer is, and are not named here.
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
18 R1|Misfire check, lowest engine speed:Speed|Misfire check, highest engine speed:Speed|Misfire check, lower limit:Percentage|Misfire check, upper limit:Percentage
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
36 R3|Rear oxygen sensor voltage:Voltage|Rear oxygen sensor test:Plain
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
60 R6|Throttle sensor 1:Percentage|Throttle sensor 2:Percentage|Throttle adaptation status:Plain|Operating condition:Plain
61 R6|Engine speed|Supply voltage|Throttle motor drive:Percentage|Loads (A/C, gear, heater):Plain
62 R6|Throttle sensor 1:Percentage|Throttle sensor 2:Percentage|Accelerator pedal sensor 1:Percentage|Accelerator pedal sensor 2:Percentage
63 R6|Accelerator pedal sensor 1:Percentage|Learned kick-down point:Percentage|Kick-down switch:Plain|Kick-down adaptation:Plain
64 R6|Throttle sensor 1, learned closed:Voltage|Throttle sensor 2, learned closed:Voltage|Throttle sensor 1, limp-home gap:Voltage|Throttle sensor 2, limp-home gap:Voltage
66 R6|Vehicle speed|Brake, clutch and cruise switches:Plain|Cruise control set speed:Road speed|Cruise control stalk:Plain
71 R7|Leak test switch:Plain|Leak test fault:Plain|Leak test stage:Plain|Leak test:Plain
70 R7|EVAP purge valve:Percentage|Lambda change in purge test:Percentage||EVAP purge test:Plain
77 R7|Engine speed|Engine air mass:Air flow|Secondary air mass:Air flow;Secondary air mass:Plain|Secondary air test:Plain
90 R9|Engine speed|Exhaust camshaft valve:Percentage;Exhaust camshaft valve:Plain|Exhaust cam advance, target:Angle|Exhaust cam advance, actual:Angle
91 R9|Engine speed|Camshaft valve:Percentage|Intake cam advance, target:Angle|Intake cam advance, actual:Angle
93 F93 !|Engine speed|Cam angle deviation:Angle|Cam adaptation angle, lowest:Angle|Cam adaptation angle, highest:Angle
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
# Further engine blocks, published for the group's petrol engines and not yet
# seen on a 2.5, so none is marked "!". Second bank blocks (49, 78, 98) and
# values are left out, as above.
7 R0|Engine speed|Engine load|Intake manifold pressure:Pressure|Brake booster pressure:Pressure
12 R1|Engine speed|Engine load|Camshaft-to-crankshaft offset 1:Plain|Camshaft-to-crankshaft offset 2:Plain
58 R5|Engine speed|Engine load|Engine mount, right:Plain|Engine mount, left:Plain
75 R7|Engine speed|EGR temperature sensor:Temperature|EGR temperature difference:Temperature|EGR test:Plain
76 R7|Engine speed|Intake manifold pressure:Pressure|EGR valve position:Percentage|EGR valve duty cycle:Percentage
103 R10|Engine speed|Idle air mass:Air flow|Idle air control offset adaptation:Plain|Idle air control test:Plain
105 R10|Engine speed|Engine load|Coolant temperature|Cylinder shut-off:Plain
111 R11|Boost pressure adaptation, speed range 1:Percentage|Boost pressure adaptation, speed range 2:Percentage|Boost pressure adaptation, speed range 3:Percentage|Boost pressure adaptation, speed range 4:Percentage
112 R11|Exhaust gas temperature:Temperature|Exhaust temperature enrichment:Percentage
115 R11|Engine speed|Engine load|Boost pressure, target:Pressure|Boost pressure, actual:Pressure
117 R11|Engine speed|Accelerator pedal:Percentage|Throttle angle|Boost pressure, target:Pressure
118 R11|Engine speed|Intake air temperature|Boost control valve duty cycle:Percentage|Boost pressure before throttle:Pressure
119 R11|Engine speed|Boost control valve adaptation:Percentage|Boost control valve duty cycle:Percentage|Boost pressure before throttle:Pressure
`;

// Block 1's speeds are in a 09G overhaul manual seen only in part, and fit
// the Golf: engine speed with the standard one, the turbine a little slower
// in park, the output still. Blocks with no source ("-") are not confirmed.
const GEARBOX = `
1 -|Engine speed|Turbine speed:Speed|Output speed:Speed
2 -|Transmission RPM (from G182):Speed|G182 Voltage Transmission RPM:Voltage|Transmission output RPM from G195:Speed|G195 Voltage Transmission RPM Output:Voltage
3 -|Driving Manner:Plain|Accelerator pedal position:Percentage|Vehicle Speed:Road speed|Driving Mode:Plain
4 -|Selector Lever Position:Plain|Accelerator pedal position:Percentage|Declination Recognition:Plain|Driving Mode:Plain
5 AT|Gearbox fluid temperature:Temperature
6 AT6 !|Gearbox fluid temperature:Temperature
7 -|Solenoid Valve 5 (N92):Current|Solenoid Valve 9 (N282):Current|Solenoid Valve 3 (N90):Current|Solenoid Valve 10 (N283):Current
8 -|Solenoid Valve 6 (N93):Current|Solenoid Valve 4 (N91):Current|Solenoid Valve 1 Solenoid Valve 2 N88/N89:Plain|Battery Voltage:Voltage
9 -|Brake Pedal Switch:Plain|Kick-Down Switch:Plain|Selector Lever Position:Plain|Multi-Function Switch:Plain
10 -|ATF Temperature:Temperature|ATF Temperature Sensor Voltage:Voltage|Transmission Condition:Plain|Voltage Supply:Voltage
11 -|Brake Pedal Switch Condition (F47):Plain|Locking in P/N Condition:Plain|Speed:Road speed|Selector Lever Position:Plain
12 -|Selector Lever Position:Plain|Tiptronic Recognition:Plain|Driving Mode:Plain|Transferrable Torque:Torque
13 -|Selector Lever Position:Plain|Multi-Function Switch Position:Plain|Tiptronic Recognition:Plain|Transferrable Torque:Torque
14 -|Accelerator pedal position:Percentage||Idle Switch Condition:Plain|Accelerator Pedal Condition:Plain
125 -|Engine:Plain|Brake Electronics:Plain|Instrument Cluster:Plain|All-Wheel-Drive:Plain
`;

const BRAKES = `
1 ABS2|Wheel speed, front left:Road speed|Wheel speed, front right:Road speed|Wheel speed, rear left:Road speed|Wheel speed, rear right:Road speed
2 ABS2||||Parking brake:Plain
3 ABS2|Brake pedal:Plain|Brake warning light:Plain|ABS warning light:Plain|Stability control warning light:Plain
4 ABS,ABS2 !1,2|Steering angle:Angle|Sideways acceleration:Acceleration|Turn rate (yaw):Turn rate
5 ABS,ABS2 !1|Brake pressure:Pressure|Steering angle sensor state:Plain
6 ABS !|Forward acceleration:Acceleration
7 ABS2|Stability control off button:Plain
10 ABS2|Trailer:Plain|Front brake disc wiping:Plain|Driver's door:Plain|Reverse gear:Plain
125 ABS2|Hears the engine:Plain|Hears the steering angle sensor:Plain||Hears the gearbox:Plain
126 ABS2|Hears the instruments:Plain|Hears the gateway:Plain|Hears the immobilizer:Plain|Hears the power steering:Plain
`;

const STEERING = `
1 EPS !||Steering torque:Torque;Steering torque:Plain
2 -|Relay Voltage:Voltage|Battery Voltage (Terminal 30):Voltage|Sensor Supply (G269):Plain|Battery since Term. 30 Recogn.:Plain
3 -|Vehicle Engine Speed:Speed|Vehicle Speed:Plain|Engine running:Plain
4 EPS !||Ignition on:Plain
5 -|Torque Assistance:Torque|Limited Torque Assistance:Torque|Torque Engine:Torque|Torque Stabilizer:Torque
6 -|Temperature Output Stage:Temperature|Actuator:Plain|End Impact:Plain|Angle Straight Ahead:Plain
7 EPS !|Steering angle:Angle
125 -|Brake Electronics (J104):Plain|Engine:Plain|Central Electronics (J519):Plain
126 -|Instrument Cluster (J285):Plain|CAN-Gateway (J533):Plain|Steering Angle Sensor (G85):Plain
`;

// Instrument cluster (address 17), in the Golf-family cluster layout. No
// published source for it was found, so none of it is confirmed.
const INSTRUMENTS = `
1 -|Vehicle speed:Road speed|Engine speed:Speed|Oil pressure switch:Plain|Time of day:Plain
2 -|Odometer:Distance|Fuel level:Volume|Fuel sender resistance:Resistance|Ambient temperature:Temperature
3 -|Coolant temperature:Temperature|Oil level:Plain|Oil temperature:Temperature
4 -|Supply voltage:Voltage
5 -|Service, distance timeout:Plain|Service, time timeout:Plain|Remaining distance to service:Distance|Remaining time to service:Plain
6 -|Min. oil level last interval:Plain|Max. oil level last interval:Plain|Long-term oil level average:Plain
7 -|Fuel gauge 1 resistance:Resistance|Fuel gauge 1 pad resistance:Resistance|Fuel gauge 2 resistance:Resistance|Fuel gauge 2 pad resistance:Resistance
12 -|Adaptation channel:Plain|Mileage since service:Plain|Adaptation channel:Plain|Days since service:Plain
13 -|Adaptation channel:Plain|Mileage minimum:Plain|Adaptation channel:Plain|Mileage maximum:Plain
14 -|Adaptation channel:Plain|Maximum in days:Plain|Adaptation channel:Plain|Minimum in days:Plain
15 -|Adaptation channel:Plain|Oil quality:Plain
16 -|Adaptation channel:Plain|Soot quantity:Plain|Adaptation channel:Plain|Thermal load:Plain
50 -|Odometer:Distance|Engine speed:Speed|Oil temperature:Temperature|Coolant temperature:Temperature
61 -|MFA/MFD buttons:Plain
125 -|Engine electronics:Plain||Brake electronics:Plain
126 -|CAN gateway:Plain|Airbag:Plain|Steering assist:Plain
201 -|Distance pulse count:Plain
202 -||Wheel circumference:Plain
205 -|Fuel gauge 1 resistance:Resistance|Fuel gauge 2 resistance:Resistance
221 -|Service interval, nominal:Plain|Years of driving:Plain|Short-term oil level difference:Plain|Total fuel used:Plain
`;

// Other computers, by address then block. No published source for these
// layouts was found, so none of them is confirmed on any car.
const MORE = `
08 1|Compressor Shut-Off Code:Plain|Engine Speed:Speed|Vehicle Speed:Road speed|Standing Time:Plain
08 2|Compressor:Plain|Compressor:Plain|Compressor Rotations:Plain|Compressor Load:Plain
08 3|Refrigerant Pressure:Pressure|Radiator Fan:Plain|Radiator Fan:Plain|Engine Speed:Speed
08 4|Outside Temp. Unfiltered:Temperature|Outside Temp. Regulation:Temperature|Fresh Air Intake Temperature:Temperature|Coolant Temperature:Temperature
08 5|Left Outlet Blower Temperature:Temperature|Right Outlet Blower Temperature:Temperature|Left Footwell Blower Temp.:Temperature|Right Footwell Blower Temp.:Temperature
08 6|Evaporator Temperature:Temperature|Interior Temperature:Temperature|Left Sunlight:Plain|Right Sunlight:Plain
08 7|Turbine Voltage:Voltage|Turbine Voltage:Voltage|Turbine Load:Percentage|Voltage:Voltage
08 8|Voltage:Voltage||Dimming:Percentage|Country:Plain
08 9|Rear Window:Plain|Rear Window:Plain|Aux. Heater Status:Plain|Aux. Heater Current:Current
08 10|Aux. Heater Request:Plain|Heater OFF:Plain|Back-Up Lights:Plain|Front Wiper:Plain
08 11|Potentiom. Present Value:Plain|Potentiom.:Plain|Min. Position:Plain|Max. Position:Plain
08 12|Potentiom. Present Value:Plain|Potentiom.:Plain|Min. Position:Plain|Max. Position:Plain
08 13|Potentiom. Present Value:Plain|Potentiom.:Plain|Min. Position:Plain|Max. Position:Plain
08 14|Potentiom. Present Value:Plain|Potentiom.:Plain|Min. Position:Plain|Max. Position:Plain
08 15|Potentiom. Present Value:Plain|Potentiom.:Plain|Min. Position:Plain|Max. Position:Plain
08 16|Potentiom. Present Value:Plain|Potentiom.:Plain|Min. Position:Plain|Max. Position:Plain
08 17|Vehicle Derivate:Plain|Convertible Top Status:Plain
08 80|Identification:Plain|Revision:Plain|Production Date:Plain|Manufacturer & Test Stand Number:Plain
09 1|Left Front Parking Light:Percentage|Right Front Parking Light:Percentage|Left Rear Parking Light:Percentage|Right Rear Parking Light:Percentage
09 2|Left Low Beam Headlight:Percentage|Right Low Beam Headlight:Percentage|Left Fog Light:Percentage|Right Fog Light:Percentage
09 3|Left Front Turn Signal:Percentage|Right Front Turn Signal:Percentage|Left Rear Turn Signal:Percentage|Right Rear Turn Signal:Percentage
09 4|Left Side Turn Signal:Percentage|Right Side Turn Signal:Percentage|Left/Right High Beam:Percentage|Xenon-Shutter:Plain
09 5|Left Brake Light:Percentage|Right Brake Light:Percentage|Center Brake Light:Percentage|License Plate Illumination:Percentage
09 6|Instrument Illumination:Percentage|Left Back-Up Light:Percentage|Right Back-Up Light:Percentage|Left Rear Fog Light:Percentage
09 7|Activation Relay:Plain|Activation Relay:Plain|Activation Relay:Plain|Enabling SAD:Plain
09 8|Brightness:Plain|Rain Quantity:Plain|Right Rear Fog Light:Percentage|Footwell Lighting:Percentage
09 9|Terminal 30g Relay:Plain|Dual Washer Pump +:Plain|Dual Washer Pump -:Plain|Heated Rear Windshield:Plain
09 10|Horn:Plain|Enabling of Seat Heating:Plain|Electric Fuel:Plain|Headlight Washer System Relay:Plain
09 11|LED Heated Rear Windshield:Plain|LED Emergency Flasher Button:Percentage|LED Heated Outside Mirror:Plain|Interior Light Dimmed:Percentage
09 12|Coming Home LED:Plain|Heated Outside Mirror:Plain|Rate Action 1:Plain|Rate Action 2:Plain
09 13|Terminal 30:Voltage|Terminal 30:Voltage|Terminal 30:Voltage|Terminal 31:Voltage
09 14|Dimming Potentiometer:Percentage|Coming Home Potentiometer:Percentage
09 15|Terminal 15:Plain|Terminal 50:Plain|Enabling P/N:Plain|Terminal L:Plain
09 16|Light dark:Plain|Lights on:Plain|Front Wiper on:Plain|Wiper turn-around Position Signal:Plain
09 17|Light Switch:Plain|Parking Light Switch:Plain|Low Beam Headlight Switch:Plain|AFL Light Switch:Plain
09 18|Fog Light Switch:Plain|Light Switch Rear Fog Light:Plain|Brake Light Switch:Plain|Back-Up Light Switch:Plain
09 19|Emergency Flasher Button:Plain|Engine Hood:Plain|Heated Rear Windshield Button:Plain|Heated Outside Mirror:Plain
09 20|||Backrest Left:Plain|Backrest Right:Plain
09 21|Rotary Trap LF:Plain|Rotary Trap RF:Plain|Rotary Trap LR:Plain|Rotary Trap RR:Plain
09 22|Rear Lid Main Catch:Plain
09 23|Rotary Light Switch Position:Plain|Coming Home Condition:Plain|Leaving Home Condition:Plain|AFL Condition:Plain
09 24|Steering Column Switch Information via L:Plain|Terminal 15:Plain|Terminal 50:Plain|Wiper Cycle:Plain
09 30|Load Management:Plain|Short-Distance Operations:Plain|Critical Time Fraction:Plain
15 1|Airbag Driver Side:Plain|Airbag Passenger Side:Plain|Belt Tensioner Front Driver Side:Plain|Belt Tensioner Front Pass. Side:Plain
15 2|Belt Tensioner Rear Driver Side:Plain|Belt Tensioner Rear Pass. Side:Plain|Belt Tensioner Rear Center:Plain|Pyrotechnic Igniter Battery Separating:Plain
15 3|Voltage Supply:Voltage|Occupied Seat Sensor Pass. Side:Plain|Belt Inquiry Front Driver Side:Plain|Belt Inquiry Front Pass. Side:Plain
15 4|Belt Inquiry Rear Driver Side:Plain|Belt Inquiry Rear Pass. Side:Plain|Belt Inquiry Rear Center:Plain
15 5|Side Airbag Front Driver Side:Plain|Side Airbag Front Pass. Side:Plain|Side Airbag Rear Driver Side:Plain|Side Airbag Rear Pass. Side:Plain
15 6|Seat Occupation Rear Driver Side:Plain|Seat Occupation Rear Pass. Side:Plain
15 7|Head-Level Airbag Driver Side:Plain|Head-Level Airbag Passenger Side:Plain
15 10|Passenger Airbag Status:Plain|Key Switch:Plain|Key Switch:Plain
15 11|Airbag Front Driver Side:Plain|Airbag Front Pass. Side:Plain|Knee Airbag Driver Side:Plain|Knee Airbag Passenger Side:Plain
15 16|Serial Number:Plain|Serial Number:Plain|Serial Number:Plain|Calibration Status:Plain
15 18|Pressure Sensor:Pressure|Belt Force Sensor:Plain|Acceleration Sensor:Plain
15 19|Workshop Code:Plain|Workshop Code:Plain
15 21|Airbag Driver Side:Plain|Airbag Passenger Side:Plain|Belt Tensioner Driver Side:Plain|Belt Tensioner Passenger Side:Plain
15 22|Belt Tensioner Rear Left:Plain|Belt Tensioner Rear Right:Plain|Belt Tensioner Rear Center:Plain|Pyrotechnic Igniter Battery Separating:Plain
15 25|Side Airbag Driver Side:Plain|Side Airbag Passenger Side:Plain|Side Airbag Rear Left:Plain|Side Airbag Rear Right:Plain
15 27|Head-Level Airbag Driver Side:Plain|Head-Level Airbag Passenger Side:Plain
15 31|Airbag Driver Side:Plain|Airbag Passenger Side:Plain|Knee Airbag Driver's Side:Plain|Knee Airbag Passenger Side:Plain
15 125|Instrument Cluster:Plain|Brake Electronics:Plain
15 225|Instrument Cluster:Plain|Brake Electronics:Plain
16 1|Blinker:Plain|Headlamp Flasher:Plain|High Beam:Plain|Front Wiper:Plain
16 2|Interval Stages:Plain|Wash Front:Plain|Wiping Rear:Plain|Washing Rear:Plain
16 3|Terminal Status:Plain|Horn:Plain|Board Computer:Plain
16 4|Main Switch:Plain|CCS/ACC-Set:Plain|CCS/ACC-Status:Plain
16 5|Selector Lever P Lock Switch:Plain|Selector Lever:Plain|CCS Soleniod:Plain|Ignition Key Removal Lock:Plain
16 6|Communication:Plain|Software Version:Plain|Hardware Version:Plain|Malfunction recognized:Plain
16 7|Vehicle Type:Plain|Vehicle Version:Plain
16 8|Thumb Wheel:Plain|Thumb Wheel:Plain|Tiptronic:Plain|Tiptronic:Plain
16 9|Steering Wheel Buttons:Plain
16 10|Steering Wheel Heater:Plain|Temperature:Temperature|Steering Wheel Heater Output:Plain|Heated Seats:Plain
16 11|Dimming:Percentage|Dimming:Percentage
19 1|Wake-Up Line:Plain|CAN-Comfort Static:Plain|CAN-Infotainment Static:Plain|CAN-Powertrain Static:Plain
19 2|Unlearn Counter:Plain|Transport Mode:Plain
19 10|CAN-Gateway Status:Plain
19 125|Engine Electronics:Plain|Transmission Electronics:Plain|Brake Electronics (J104):Plain|Instrument Cluster (J285):Plain
19 126|Steering Angle Sensor (G85):Plain|Airbag System (J234):Plain|Steering Aid (J500):Plain|Headlight Range (J431):Plain
19 127|All-Wheel-Drive Electronics (J492):Plain||Immobilizer:Plain
19 130|CAN-Comfort Status:Plain|Central Electronics (J519):Plain|Comfort System (J393):Plain|Door Electronics Driver (J386):Plain
19 131|Door Electronics Passenger (J387):Plain|Door Electronics Rear Left (J388):Plain|Door Electronics Rear Right (J389):Plain|Seat Memory Driver (J136):Plain
19 132|Tire Pressure Monitoring (J502):Plain|Steering Wheel Electronics (J527):Plain|Heating/Air Condition (J255):Plain|Parking Aid Electronics (J446):Plain
19 133|Auxiliary Heating (J604):Plain|Convertible Top:Plain|Trailer Electronics (J345):Plain|Seat Memory Passenger (J521):Plain
19 134|Special Vehicle Electronics (J608):Plain
19 140|CAN-Infotainment Status:Plain|Digital Soundsystem:Plain|Telematic:Plain|Navigation:Plain
19 141|TV-Tuner (J415):Plain|Digital Radio:Plain|Analog Radio:Plain|Telephone Electronics:Plain
19 142|Auxiliary Heater (J364):Plain
19 200||Voltage (Terminal 30):Voltage|Voltage (Terminal 15):Voltage
22 1|Brake Light:Plain|Parking Brake:Plain
22 2|Voltage Supply:Voltage|Haldex Oil Temperature:Temperature
22 50|Haldex Oil Temperature:Temperature
22 51|Haldex Clutch Pump:Plain
22 80|Identification:Plain|Revision:Plain|Production Date:Plain|Manufacturer & Test Stand Number:Plain
22 125|Engine:Plain|Brake Electronics:Plain
25 1|Number of adapted Keys:Plain|Reader Coil Status:Plain|Key Status:Plain|Key authorized:Plain
25 2|Authentification:Plain|Key/Transponder Status:Plain|Fixed Code allowed:Plain|Immobilizer Status:Plain
25 3|Login-Lock Tester wrong Login:Plain|Login-Lock CAN-Bus wrong PIN:Plain|Lock Scan Protection Key:Plain|Status Immo-LED:Plain
25 7|Brand (Key) Recognition:Plain
36 1|Longitudinal Seat Adjustment Button:Plain|Longitudinal Seat Adjustment:Plain|Backrest Rake Adjustment Button:Plain|Backrest Rake Adjustment:Plain
36 2|Seat Height Adjustment Button:Plain|Seat Height Adjustment:Plain|Seat Rake Adjustment Button:Plain|Seat Rake Adjustment:Plain
36 3|Lumbar Height Adjustment Button:Plain|Lumbar Height Adjustment:Plain|Lumbar Fore/Aft Adjustment Button:Plain|Lumbar Fore/Aft Adjustment:Plain
36 6|Easy Entry Switch:Plain|Easy Entry Function:Plain
36 7|Memory Position:Plain|Memory Position:Plain|Memory Position:Plain|Memory Position:Plain
36 8|Memory Set-Button:Plain|Memory Function:Plain||Initialisation:Plain
36 9|Voltage:Voltage|Status Terminal X:Plain|Status:Plain|Status Terminal S:Plain
36 10|Driver Door:Plain|Key Number:Plain|Steering Type:Plain|Vehicle Speed:Road speed
36 11|Seat Depth Adjustment Button:Plain|Seat Depth Adjustment:Plain
36 12|Massage Button:Plain|Massage Function:Plain
36 80|Identification:Plain|Revision:Plain|Production Date:Plain|Manufacturer & Test Stand Number:Plain
37 1|Supply Voltage:Voltage||Dimming:Percentage|Status:Plain
37 2|Component:Plain|Mute Status:Plain||Mute Status:Plain
37 3|Location/Type:Plain|Status:Plain
37 4|Location/Type:Plain|Status:Plain
37 5|Location/Type:Plain|Status:Plain
37 6|Location/Type:Plain|Status:Plain
37 7|Type Antenna I:Plain|Component:Plain|Status Antenna I:Plain
37 8|Signal Strength:Plain|Signal Strength Tuner:Plain
37 9|Wake Up Reason:Plain
37 11|Component:Plain|Status CD-Changer:Plain
37 16|Component:Plain|Status GPS-Antenna:Plain
37 17|Component:Plain|Used Satellites:Plain|Visible Satellites:Plain
37 19|Status:Plain|Status Reverse Gear:Plain|Speed Signal:Road speed|Speed Signal:Road speed
37 25|Control Module Status:Plain
37 30|Device Temperature:Temperature|Temperature Status:Temperature|Device Temperature:Temperature
37 33|Location Longitude:Plain
37 34|Location Latitude:Plain
42 1|WR-Button Driver Door:Plain|WR-Button Driver Door:Plain|Window Regulator:Plain|Thermal Protection:Plain
42 2|Window Regulator Comfort Control:Plain|Window Regulator Enabling:Plain|Dimming:Percentage|Vehicle Speed:Road speed
42 3|Voltage:Voltage|Databus Condition:Plain|Ignition:Plain|S-Contact:Plain
42 4|Dimming:Percentage|Interior Door Handle Illumination:Percentage|Ambient Illumination:Percentage|Internal Illumination:Plain
42 5|Locking Unit Driver Door:Plain|Contact Switch Driver Door:Plain|Interior Locking:Plain|Key Switch Driver Door:Plain
42 6|Mirror Selector:Plain|Mirror Turn Signal:Plain|Mirror folded in:Plain|Mirror Request:Plain
42 7|Mirror Adjustment:Plain|Mirror Status Position X:Percentage|Mirror Status Position Y:Percentage|Mirror Supply Potentiometer:Plain
42 8|Inside Door Handle Button:Plain|Outside Door Handle Button:Plain|Mirror Heater:Plain|Mirror Heater Switch:Plain
42 9|Window Regulator:Percentage|Rear Lid Remote:Plain|Fuel Tank Lid:Plain|Child Safety Lock:Plain
42 10|WR-Button Driver Door:Plain|WR-Button Passenger Door:Plain|WR-Button Rear Left Door:Plain|WR-Button Rear Right Door:Plain
42 80|Identification:Plain|Revision:Plain|Production Date:Plain|Manufacturer & Test Stand Number:Plain
46 1|Child Safety:Plain|Interior Locking:Plain|Electric Window Hall Signal:Plain
46 2|WR-Button Drivers Side:Plain|WR-Button Passenger Side:Plain|WR-Button Rear Left:Plain|WR-Button Rear Right:Plain
46 3|Driver Door Key Switch:Plain|Driver Door Rotary Switch:Plain|CL-Feedback Drivers Side:Plain|Safe-Feedback Drivers Side:Plain
46 4|Mirror adjustment:Plain|Mirror selection:Plain|Mirror folding:Plain
46 5|WR-Button Passenger Side:Plain|Interior locking passenger switch:Plain|Mirror folding:Plain
46 6|Central Locking Key Switch Pass.:Plain|Thermal-Protection Rotary Latch:Plain|CL-Feedback Passenger Side:Plain|Safe-Feedback Passenger Side:Plain
46 7|WR-Button Rear Right:Plain|Thermal-Protection Rotary Latch:Plain|CL-Feedback Rear Right:Plain|Safe-Feedback Rear Right:Plain
46 8|WR-Button Rear Left:Plain|Thermal-Protection Rotary Latch:Plain|CL-Feedback Rear Left:Plain|Safe-Feedback Rear Left:Plain
46 9|Instrument illumination:Percentage|Speed Signal:Road speed|Remote control button:Plain|Interior monitor:Plain
46 10|S-Terminal:Plain|Mirror heating:Plain|Rear lid/tailgate:Plain|Ignition:Plain
46 11|Hood contact:Plain|Rear lid/tailgate:Plain|Sliding/tilting sunroof released:Plain|Central Locking Thermal Prot.:Plain
46 12|Status CAN-Databus:Plain|Door Control:Plain|Door Control:Plain|Additional Equipment:Plain
46 13|Permanent code known:Plain|Code within:Plain|Algorithm:Plain
46 14|Key number:Plain
46 15|Last source:Plain|2nd last source:Plain|3rd last source:Plain|4th last source:Plain
46 16|Sounder Status:Plain|Sounder Alarm recognized:Plain|Sounder Output active:Plain
46 17|X-Reference Angle:Angle|Current X-Delta Angle:Angle|Y-Reference Angle:Angle|Current Y-Delta Angle:Angle
46 18|1st Alarm Trigger:Plain|2nd Alarm Trigger:Plain|3rd Alarm Trigger:Plain|Alarm Trigger Counter:Plain
46 19|1st Alarm Trigger:Plain|2nd Alarm Trigger:Plain|3rd Alarm Trigger:Plain|4th Alarm Trigger:Plain
46 20|1st Alarm Source:Plain|2nd Alarm Source:Plain|3rd Alarm Source:Plain|4th Alarm Source:Plain
52 1|WR-Button Passenger Door:Plain|WR-Button Driver Door:Plain|Window Regulator:Plain|Thermal Protection:Plain
52 2|Window Regulator Comfort Control:Plain|Window Regulator Enabling:Plain|Dimming:Percentage|Vehicle Speed:Road speed
52 3|Voltage:Voltage|Databus Condition:Plain|Ignition:Plain|S-Contact:Plain
52 4|Dimming:Percentage|Interior Door Handle Illumination:Percentage|Ambient Illumination:Percentage|Internal Illumination:Plain
52 5|Locking Unit Passenger Door:Plain|Contact Switch Passenger Door:Plain|Interior Locking:Plain|Key Switch Passenger Door:Plain
52 6|Mirror Selector:Plain|Mirror Turn Signal:Plain|Mirror folded in:Plain|Mirror Request:Plain
52 7|Mirror Adjustment:Plain|Mirror Status Position X:Percentage|Mirror Status Position Y:Percentage|Mirror Supply Potentiometer:Plain
52 8|Inside Door Handle Button:Plain|Outside Door Handle Button:Plain|Mirror Heater Switch:Plain
52 9|Window Regulator:Percentage
55 1|Voltage:Voltage|Light:Plain|Vehicle Speed:Road speed|Acceleration:Plain
55 2|Front Sensor:Percentage|Rear Sensor:Percentage|Actuator Motor Activation:Plain|Time Constant:Plain
55 3|Brake:Plain|Brake Status:Plain|Engine:Plain|Engine Status:Plain
55 4|Voltage at Light Input:Voltage|Sensor Voltage Supply:Voltage|Basic Frequency:Plain|Basic Frequency:Plain
55 5|Front Sensor:Plain|Rear Sensor:Plain|Movement Front Suspension:Plain|Movement Rear Suspension:Plain
55 125|Brake Electronics:Plain|CAN-Gateway:Plain|Power Steering:Plain|Engine Electronics:Plain
55 126|Instrument Cluster:Plain|Level Control:Plain
55 225|Brake Electronics:Plain|CAN-Gateway:Plain|Power Steering:Plain|Engine Electronics:Plain
55 226|Instrument Cluster:Plain|Level Control:Plain
56 1|Supply Voltage:Voltage||Dimming:Percentage|Status:Plain
56 2|Component:Plain|Mute Status:Plain||Mute Status:Plain
56 3|Location/Type:Plain|Status:Plain
56 4|Location/Type:Plain|Status:Plain
56 5|Location/Type:Plain|Status:Plain
56 6|Location/Type:Plain|Status:Plain
56 7|Type Antenna I:Plain|Component:Plain|Status Antenna I:Plain
56 8|Signal Strength:Plain|Signal Strength Tuner:Plain
56 9|Wake Up Reason:Plain
56 11|Component:Plain|Status CD-Changer:Plain
56 16|Component:Plain|Status GPS-Antenna:Plain
56 17|Component:Plain|Used Satellites:Plain|Visible Satellites:Plain
56 19|Status:Plain|Status Reverse Gear:Plain|Speed Signal:Road speed|Speed Signal:Road speed
56 25|Control Module Status:Plain
56 30|Device Temperature:Temperature|Temperature Status:Temperature|Device Temperature:Temperature
56 33|Location Longitude:Plain
56 34|Location Latitude:Plain
62 1|WR-Button Rear Left Door:Plain|WR-Button Driver Door:Plain|Window Regulator:Plain|Thermal Protection Rear Left:Plain
62 2|Window Regulator Comfort Control:Plain|Window Regulator Enabling:Plain|Dimming:Percentage|Vehicle Speed:Road speed
62 3|Voltage:Voltage|Databus Condition:Plain|Ignition:Plain|S-Contact:Plain
62 4|Dimming:Percentage|Internal Illumination:Plain|Window Regulator:Percentage|Interior Door Handle Illumination:Percentage
62 5|Interior Locking:Plain|Central Locking Button:Plain
65 1|Wheel Sensor Position:Plain|Wheel Temperature:Temperature|Wheel Pressure:Pressure|Wheel Pressure:Pressure
65 2|Wheel Sensor Position:Plain|Remaining:Plain
65 3|Transmitter Status:Plain
65 4|Wheel Sensor Position:Plain|Wheel Temperature:Temperature|Wheel Pressure:Pressure|Wheel Pressure:Pressure
65 5|Wheel Sensor Position:Plain|Remaining:Plain
65 6|Transmitter Status:Plain
65 7|Wheel Sensor Position:Plain|Wheel Temperature:Temperature|Wheel Pressure:Pressure|Wheel Pressure:Pressure
65 8|Wheel Sensor Position:Plain|Remaining:Plain
65 9|Transmitter Status:Plain
65 10|Wheel Sensor Position:Plain|Wheel Temperature:Temperature|Wheel Pressure:Pressure|Wheel Pressure:Pressure
65 11|Wheel Sensor Position:Plain|Remaining:Plain
65 12|Transmitter Status:Plain
65 16|Wheel Sensor Identification:Plain|Wheel Sensor Status:Plain|Wheel Sensor Battery Status:Plain|Wheel Pressure:Pressure
65 17|Wheel Temperature:Temperature|Wheel Pressure:Pressure|Wheel Acceleration:Plain
65 20|Voltage Supply:Voltage|Vehicle Speed:Road speed|Outside Temperature:Temperature
65 21|Wheel 1:Plain|Wheel 2:Plain|Wheel 3:Plain|Wheel 4:Plain
65 22|Load Setting:Plain
65 23|Wheel 1:Plain|Wheel 2:Plain|Wheel 3:Plain|Wheel 4:Plain
65 24|Wheel 1:Plain|Wheel 2:Plain|Wheel 3:Plain|Wheel 4:Plain
65 25|Tire Set in Use:Plain
69 1|Voltage:Voltage|Status Term. 30:Plain
69 2||Brake Light Switch:Plain
69 3|Turn Signal Rear Left:Plain|Turn Signal Rear Right:Plain|Tail Light Rear Left:Plain|Tail Light Rear Right:Plain
69 4|Brake Lights Rear:Plain|Back-Up Lights Rear:Plain|Rear Fog Lights:Plain
69 5|Swivel Motor deploy:Plain|Swivel Motor retract:Plain
69 6|Status Term. 30:Plain|Max. Current Swivel Motor:Current|Current Swivel Motor:Current|Sensor Swivel Motor:Plain
69 8|Status:Plain|Status Terminal X:Plain||Trailer recognized:Plain
69 9|Turn Signal Left:Plain|Turn Signal Right:Plain|Emergency Flasher Warning Lights:Plain
69 10|Brake Light Switch:Plain
69 11|Side Marking Lights:Plain|Parking Light Left:Plain|Parking Light Right:Plain
69 12|Rear Fog Light:Plain|Back-Up Light:Plain
69 13|Swivel Motor initialised:Plain|Operating Button Search Light:Plain|Operating Button:Plain|Operating Button:Plain
69 14|Voltage Swivel Motor:Voltage|Current Swivel Motor:Current|Current Swivel Motor:Current
72 1|WR-Button Rear Right Door:Plain|WR-Button Driver Door:Plain|Window Regulator:Plain|Thermal Protection Rear Right:Plain
72 2|Window Regulator Comfort Control:Plain|Window Regulator Enabling:Plain|Dimming:Percentage|Vehicle Speed:Road speed
72 3|Voltage:Voltage|Databus Condition:Plain|Ignition:Plain|S-Contact:Plain
72 4|Dimming:Percentage|Internal Illumination:Plain|Window Regulator:Percentage|Interior Door Handle Illumination:Percentage
72 5|Interior Locking:Plain|Central Locking Button:Plain
76 1|Left:Plain|Left Center:Plain|Right Center:Plain|Right:Plain
76 2|Left:Plain|Left Center:Plain|Right Cent.:Plain
76 3|Distance Rear Right:Plain|Distance Rear Left:Plain|Distance:Plain
76 4|Voltage:Voltage|Voltage Status:Voltage|Voltage Supply Sensors:Voltage|Voltage Supply Buzzer:Voltage
76 5|Transmission:Plain|Selected Gear:Plain|Brake Electronics:Plain
76 6|Trailer Recognition:Plain|Trailer Control Module:Plain|Vehicle Speed:Road speed|Speed Shut-Off:Road speed
76 7|Ignition:Plain|System Status Parking Aid:Plain|Acoustical Warning:Plain
77 1|Microphone Voltage:Voltage|Microphone:Plain|Status Microphone:Plain|Status Microphone:Plain
77 2|Mute Voltage:Voltage|Mute Button Voltage:Voltage|Mute Status:Plain|Mute Status:Plain
77 3|Voltage Audio:Voltage|Audio Output:Plain|Status Audio:Plain|Status Audio:Plain
77 4|Voltage Audio:Voltage|Audio Output:Plain|Status Audio:Plain|Status Audio:Plain
77 5|Voltage:Voltage|Supply Voltage:Voltage|Status Voltage Supply:Voltage|Status Voltage Supply:Voltage
77 6|Roadside Assistance Button:Plain|Roadside Assistance Button:Plain
77 7|Emergency Call Button:Plain|Emergency Call Button Status:Plain
77 8|Telephone:Plain|Telephone Status:Plain
77 80|Identification:Plain|Revision:Plain|Production Date:Plain|Manufacturer & Test Stand Number:Plain
`;

/** The engine computers the "!" marks in ENGINE hold for, by how their part
 *  number starts: the 2.5 five-cylinder's (07K 906 032 and 07K 906 055). */
const ENGINE_FAMILY = ["07K"];

export interface Named {
  /** Name and kind, one of each layout it may have. */
  values: ([string, string][] | null)[];
  /** Where it is published. Empty when nowhere: then it is not confirmed. */
  sources: string[];
  /** The places (from 1) seen on a car, not only published. */
  seen: number[];
  /** How the part number of the computer they were seen on starts. A seen
   *  value only counts as seen on computers like it. `null` for any. */
  family: string[] | null;
}

function values(parts: string[]) {
  return parts.map((value) =>
    value.trim()
      ? value.split(";").map((one) => {
          const [name, kind] = one.split(":");
          return [name.trim(), (kind ?? USUAL[name.trim()] ?? "").trim()] as [string, string];
        })
      : null,
  );
}

/** "!" for every named place, "!1,2" for those. */
function seenOf(mark: string | undefined, count: number) {
  if (!mark?.startsWith("!")) return [];
  if (mark === "!") return Array.from({ length: count }, (_, i) => i + 1);
  return mark.slice(1).split(",").map(Number);
}

function parse(table: string, family: string[] | null = null): Record<number, Named> {
  const blocks: Record<number, Named> = {};
  for (const line of table.trim().split("\n")) {
    if (!line.trim() || line.trim().startsWith("#")) continue;
    const [head, ...parts] = line.split("|");
    const [block, source, mark] = head.trim().split(" ");
    blocks[Number(block)] = {
      sources: source.split(",").flatMap((key) => (SOURCES[key] ? [SOURCES[key]] : [])),
      seen: seenOf(mark, parts.length),
      family,
      values: values(parts),
    };
  }
  return blocks;
}

/** Many computers at once: each line is "address block|values", none of
 *  them published. */
function parseModules(table: string): Record<string, Record<number, Named>> {
  const out: Record<string, Record<number, Named>> = {};
  for (const line of table.trim().split("\n")) {
    if (!line.trim() || line.trim().startsWith("#")) continue;
    const [head, ...parts] = line.split("|");
    const [addr, block] = head.trim().split(" ");
    (out[addr] ??= {})[Number(block)] = { sources: [], seen: [], family: null, values: values(parts) };
  }
  return out;
}

/** By computer number, then block. */
export const NAMED: Record<string, Record<number, Named>> = {
  "01": parse(ENGINE, ENGINE_FAMILY),
  "02": parse(GEARBOX),
  "03": parse(BRAKES),
  "17": parse(INSTRUMENTS),
  "44": parse(STEERING),
  ...parseModules(MORE),
};
