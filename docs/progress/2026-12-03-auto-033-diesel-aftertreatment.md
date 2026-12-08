# AUTO-033 — Diesel aftertreatment evidence decoders

2026-12-03. IN_PROGRESS. F03.08/F05.01, #21/#23/#26/#33.
Base b661da9930f1db7d139c3de1d0a53bee8aa0ff92.

Detached Mode 01 decoder for documented historical profiles:
- 7A/7B: mask bits 0..2; signed BE differential pressure and unsigned
  inlet/outlet pressure, all 0.01 kPa/tick. Bank determined by PID.
- 7C: four supported temperature slots, bank 1 inlet/outlet then bank 2
  inlet/outlet. Unsigned BE word minus 400 in tenths Celsius.
- 85: bits 0..3, average and demanded reagent rates in 0.005 L/h,
  tank level raw /255 x100%, warning runtime exact u32 seconds.
- 8B: bits 0..6 support, B bits 0..3 status; normalized trigger
  raw /255 x100%, average time minutes and average distance km.
  Reported active/passive type alone does not establish active regen.

Cross-check HTML reference tables:
https://www.dashlogic.com/docs/technical/obdii_pids
https://pelican.clutch.engineering/cars/saej1979/parameters
https://obd2pid.com/pids (7B description conflicts with detailed layout).
DashLogic bit numbering is LSB-first; Pelican reports bit offsets from
the MSB in each byte. Do not copy offsets as masks. DashLogic 85 bit-3
support label says minutes while the data field and Pelican say seconds.
Use seconds for this documented layout, preserve exact raw counter;
other editions require authoritative profile evidence.

Keep pressure independent from soot/ash estimates; pressure depends on
exhaust flow, operating conditions, pressure lines and sensor health.
No universal replacement/regeneration threshold. Normalized trigger
is not soot mass or percent blocked. Average regeneration intervals
are not distance/time since last regeneration. Reagent rate and demand
are distinct; level is not remaining range or verified reagent quality.
No inference of SCR efficiency from unmatched NOx sensors. PID 88/94,
NOx concentrations, manufacturer soot/ash counters and service actions
remain separate research. No forced regeneration, inducement reset,
adaptation, coding or new automatic request. This is read-only parsing.

Reuse bounded ISO-TP parser, exact service/PID/length, strict historical
reserved masks, preserve source width and bytes, reject incomplete batch.
Six authored regression functions including mixed 11/29-bit sources,
signed pressure, real zero vs absent, exact u32, malformed frames,
regeneration state and bank ordering. No dependency or transport edit.
No local pinned Rust/rustfmt/Docker; rule 22 hosted format/CI alternative.
Draft until exact-head checks and independent review. No hardware,
live activation, native port or merge. Preserve #148 and #96/#132.
Rollback by reverting functional commit.
