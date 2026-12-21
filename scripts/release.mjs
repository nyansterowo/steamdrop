import { execSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const { version } = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
const target = resolve(root, process.env.CARGO_TARGET_DIR || join("src-tauri", "target"), "release");
const out = join(root, "release");
const portable = join(out, "SteamDrop");

execSync("npx tauri build", { cwd: root, stdio: "inherit" });

mkdirSync(portable, { recursive: true });
copyFileSync(join(target, "bundle", "nsis", `SteamDrop_${version}_x64-setup.exe`), join(out, "SteamDrop-setup.exe"));
copyFileSync(join(target, "steamdrop.exe"), join(portable, "SteamDrop.exe"));
copyFileSync(join(root, "src-tauri", "steam_api64.dll"), join(portable, "steam_api64.dll"));

const zip = join(out, "SteamDrop-portable.zip");
rmSync(zip, { force: true });
execSync(`powershell -NoProfile -Command "Compress-Archive -Path '${portable}\\*' -DestinationPath '${zip}'"`, { stdio: "inherit" });

console.log(`\nSteamDrop ${version}\n  ${join(out, "SteamDrop-setup.exe")}\n  ${zip}`);
