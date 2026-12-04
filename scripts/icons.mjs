/**
 * Regenerates the app icons from the master artwork.
 *
 * The Tauri icon command also writes Android, iOS and Windows Store
 * assets. This is a desktop application, so they are removed again.
 */

import { execFileSync } from "node:child_process";
import { rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const icons = join(root, "src-tauri", "icons");

execFileSync("pnpm", ["tauri", "icon", join(icons, "master.png")], {
  cwd: root,
  stdio: "inherit",
});

for (const folder of ["android", "ios"]) {
  rmSync(join(icons, folder), { recursive: true, force: true });
}

const storeLogos = [
  "StoreLogo.png",
  ...[30, 44, 71, 89, 107, 142, 150, 284, 310].map(
    (size) => `Square${size}x${size}Logo.png`,
  ),
];

for (const file of storeLogos) {
  rmSync(join(icons, file), { force: true });
}

console.log("icons regenerated");
