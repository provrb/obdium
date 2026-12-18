// The interface's build name. The app keeps its own release number
// (package.json); this names the generation of the interface, the way a
// model has a name beside its version: obdium-<codename>-v<generation>-<channel>.
//
// alterra: the second interface (sidebar, palette, Spaces).
// preview: not a release. Nothing here has been tested on a vehicle.

import pkg from "../../package.json";

export const BUILD = {
  product: "obdium",
  codename: "alterra",
  generation: 2,
  channel: "preview",
  version: pkg.version,
  kind: import.meta.env.DEV ? "dev server" : "built bundle",
} as const;

export const BUILD_ID = `${BUILD.product}-${BUILD.codename}-v${BUILD.generation}-${BUILD.channel}`;

/** What "copy" puts on the clipboard, for a bug report. */
export const BUILD_REPORT = `${BUILD_ID} (OBDium ${BUILD.version}, ${BUILD.kind})`;

/** The name people see. The sidebar and the window carry it; the build name
 *  above is for bug reports (Preferences, About). */
export const NAME = "OBDium Alterra";
