// The cars OBDium has been connected to: what you call each one and which
// Space it opens. Kept on this computer only, found again by VIN. Alerts and
// recordings point at a car by an id of its own, never by the VIN.

import { createStore } from "../../src/lib/store";
import { forgetCarCheck } from "../../src/state/carCheck";
import { connection, vehicle, type VehicleDetails } from "../../src/state/connection";
import { forgetCarReadings } from "../../src/state/maker";
import { ui } from "../../src/state/ui";
import { setAlertCar } from "../space/alerts";
import { setRecordingCar } from "../space/recordings";
import { library } from "./library";
import { openSpace } from "./nav";

export interface Car {
  id: string;
  vin: string;
  make: string;
  model: string;
  year: number | null;
  /** What the user calls it. Empty: its year, make and model. */
  name: string;
  /** The Space to open when it connects. */
  openSpace: string | null;
  lastSeen: number;
}

const KEY = "obdium.cars";

function load(): Car[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    if (Array.isArray(saved)) return saved.filter((car) => car && typeof car.id === "string" && typeof car.vin === "string");
  } catch {
    // Starts empty. Each car is added again when it connects.
  }
  return [];
}

export const cars = createStore({
  list: load(),
  /** The one connected now. Null for the demo, or before the VIN is read. */
  current: null as string | null,
});

const titleCase = (text: string) => text.toLowerCase().replace(/\b\p{L}/gu, (c) => c.toUpperCase());

/** Year, make and model. The backend sends "??" for what it can't tell. */
export function carName(details: Pick<VehicleDetails, "make" | "model" | "year"> | null) {
  const model = details?.model === "??" ? "" : details?.model;
  if (!details || !details.make || details.make === "??") return "Unknown vehicle";
  return [details.year, titleCase(details.make), model].filter(Boolean).join(" ");
}

/** What the user calls it, or year, make and model. */
export const carTitle = (car: Car) => car.name || carName(car);

/** Follows the "Show partial VIN" preference: the serial part is hidden. */
export function vinText(vin: string | undefined, partial: boolean) {
  if (!vin) return "VIN not read";
  const upper = vin.toUpperCase();
  return "VIN " + (partial ? upper.slice(0, 6) + "•".repeat(Math.max(0, upper.length - 6)) : upper);
}

function save(list: Car[]) {
  cars.set({ list });
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    // Remembered until the app closes.
  }
}

export function changeCar(id: string, change: Partial<Pick<Car, "name" | "openSpace">>) {
  save(cars.get().list.map((car) => (car.id === id ? { ...car, ...change } : car)));
}

/** Forgets one, its scans and the maker readings found for it. */
export function forgetCar(id: string) {
  const car = cars.get().list.find((one) => one.id === id);
  if (!car) return;
  forgetCarReadings(car.vin);
  forgetCarCheck(car.vin);
  save(cars.get().list.filter((one) => one.id !== id));
  if (cars.get().current === id) use(null);
}

function use(id: string | null) {
  if (cars.get().current === id) return;
  cars.set({ current: id });
  setAlertCar(id);
  setRecordingCar(id);
}

let seen = "";
vehicle.subscribe(() => {
  const { details } = vehicle.get();
  if (!details) {
    seen = "";
    return use(null);
  }
  // The demo's car isn't anyone's, and the details come again when the
  // ignition does.
  if (!details.vin || connection.get().demo || details.vin === seen) return;
  seen = details.vin;
  const { list } = cars.get();
  const known = list.find((car) => car.vin === details.vin);
  const car: Car = {
    ...(known ?? { id: crypto.randomUUID(), vin: details.vin, name: "", openSpace: null }),
    make: details.make,
    model: details.model,
    year: details.year,
    lastSeen: Date.now(),
  };
  save([car, ...list.filter((one) => one !== known)]);
  use(car.id);

  // Only from where a connection starts. Anywhere else, someone is busy.
  const { screen } = ui.get();
  const space = car.openSpace && library.get().spaces.some((one) => one.id === car.openSpace) ? car.openSpace : null;
  if (space && (screen === "home" || screen === "connect-settings" || screen === "dashboard")) openSpace(space);
});
