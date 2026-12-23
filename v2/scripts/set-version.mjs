// Stamps a release version on the CLI, the core and the desktop app.
// Usage: node scripts/set-version.mjs 2.0.0-beta.1   (run `cargo update --workspace` after)
import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2];
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version ?? "")) {
  console.error(`Not a version: '${version ?? ""}'`);
  process.exit(1);
}

const cargoPath = new URL("../Cargo.toml", import.meta.url);
const cargo = readFileSync(cargoPath, "utf8");
const pattern = /(\[workspace\.package\][^[]*?^version = ")[^"]*"/m;
if (!pattern.test(cargo)) {
  console.error("No [workspace.package] version in Cargo.toml");
  process.exit(1);
}
writeFileSync(cargoPath, cargo.replace(pattern, `$1${version}"`));

const tauriPath = new URL("../apps/desktop/src-tauri/tauri.conf.json", import.meta.url);
const tauri = JSON.parse(readFileSync(tauriPath, "utf8"));
tauri.version = version;
writeFileSync(tauriPath, JSON.stringify(tauri, null, 2) + "\n");
