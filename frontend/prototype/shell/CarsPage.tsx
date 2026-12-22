// My cars: every car OBDium has connected to, what you call it, and the Space
// it opens. Its alerts and maker readings come back with it by themselves.

import { Pencil, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { Select } from "../../src/components/Select";
import { scrollFade } from "../../src/lib/scrollFade";
import { useStore } from "../../src/lib/store";
import { Screen } from "../../src/screens/Screen";
import { settings } from "../../src/state/settings";
import { reportMatches, useSearchQuery } from "../../src/state/ui";
import { alerts, removeAlertsFor } from "../space/alerts";
import { cars, carName, carTitle, changeCar, forgetCar, vinText, type Car } from "./cars";
import { Dialog } from "./Dialog";
import { library, relativeTime } from "./library";
import { RenameField } from "./SpaceMenu";

export function CarsPage() {
  const list = useStore(cars, (s) => s.list);
  const current = useStore(cars, (s) => s.current);
  const spaces = useStore(library, (s) => s.spaces);
  const allAlerts = useStore(alerts, (s) => s.list);
  const partial = useStore(settings, (s) => s.values.showPartialVin);
  const q = useSearchQuery("cars");
  // Not by a VIN that is hidden.
  const shown = list.filter((car) => `${carTitle(car)} ${carName(car)} ${partial ? "" : car.vin}`.toUpperCase().includes(q));
  useEffect(() => reportMatches("cars", shown.length), [shown.length, q]);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [forgetting, setForgetting] = useState<Car | null>(null);
  const choices = [{ value: "", label: "Nothing" }, ...[...spaces].sort((a, b) => a.name.localeCompare(b.name)).map((space) => ({ value: space.id, label: space.name }))];

  return (
    <Screen id="cars">
      {forgetting && (
        <Dialog title={`Forget ${carTitle(forgetting)}?`} close={() => setForgetting(null)}>
          <p>This removes its name, its alerts, its last quick scan and the manufacturer PIDs found for it. Your Spaces and recordings stay.</p>
          <footer>
            <button className="btn" data-focus onClick={() => setForgetting(null)}>
              Cancel
            </button>
            <button
              className="btn danger"
              onClick={() => {
                removeAlertsFor(forgetting.id);
                forgetCar(forgetting.id);
                setForgetting(null);
              }}
            >
              Forget
            </button>
          </footer>
        </Dialog>
      )}
      <div className="sp-page">
        <div className="sp-head caps">
          <div>
            <h1>My cars</h1>
            <p>OBDium knows a car again by its VIN, kept on this computer</p>
          </div>
        </div>
        <div className="sp-body fades" ref={scrollFade}>
          {shown.length === 0 ? (
            <div className="sp-note">{q ? "Nothing matches that." : "No cars yet. One is added when you connect to it and it gives its VIN."}</div>
          ) : (
            <div className="sp-rows">
              {shown.map((car) => {
                const own = allAlerts.filter((alert) => alert.car === car.id).length;
                return (
                  <div className="sp-row sp-trash-row" key={car.id}>
                    <span className="sp-row-name">
                      {renaming === car.id ? (
                        <RenameField
                          label="Car name"
                          name={car.name}
                          placeholder={carName(car)}
                          onDone={(name) => {
                            setRenaming(null);
                            if (name !== null) changeCar(car.id, { name: name.trim() });
                          }}
                        />
                      ) : (
                        <span className="sb-two">
                          <b title={carTitle(car)}>{carTitle(car)}</b>
                          <small>
                            {car.name && `${carName(car)} · `}
                            {vinText(car.vin, partial)}
                          </small>
                        </span>
                      )}
                    </span>
                    <span className="sp-row-meta">{own > 0 && `${own} alert${own === 1 ? "" : "s"}`}</span>
                    <span className="sp-row-meta wide">{car.id === current ? "Connected" : `Seen ${relativeTime(car.lastSeen)}`}</span>
                    <span className="sb-opens">
                      When it connects, open
                      <Select
                        label={`Space to open when ${carTitle(car)} connects`}
                        options={choices}
                        value={choices.some((choice) => choice.value === car.openSpace) ? car.openSpace! : ""}
                        onChange={(value) => changeCar(car.id, { openSpace: value || null })}
                      />
                    </span>
                    <button className="btn icon" title="Rename" aria-label={`Rename ${carTitle(car)}`} onClick={() => setRenaming(car.id)}>
                      <Pencil size={14} />
                    </button>
                    <button className="btn icon" title="Forget" aria-label={`Forget ${carTitle(car)}`} onClick={() => setForgetting(car)}>
                      <Trash2 size={14} />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </Screen>
  );
}
