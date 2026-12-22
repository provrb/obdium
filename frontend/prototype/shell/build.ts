// The interface's build name: obdium-<codename>-v<generation>-<channel>. The app keeps its own
// release number (package.json).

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

/** What "copy" puts on the clipboard. */
export const BUILD_REPORT = `${BUILD_ID} (OBDium ${BUILD.version}, ${BUILD.kind})`;

/** The name people see. The sidebar and the window carry it; the build name
 *  above is for bug reports (Preferences, About). */
export const NAME = "OBDium Alterra";
