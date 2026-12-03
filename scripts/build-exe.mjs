// Local build: compile the frontend + Rust and drop the portable exe into build\.
// Bundling is disabled on purpose: releases are built on GitHub as an NSIS
// installer, and the local portable build must not need updater signing keys.
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const build = spawnSync("npx tauri build --no-bundle", {
  cwd: root,
  stdio: "inherit",
  shell: true,
});

if (build.status !== 0) process.exit(build.status ?? 1);

const exe = resolve(root, "src-tauri/target/release/slider.exe");
if (!existsSync(exe)) {
  console.error(`Not found: ${exe}`);
  process.exit(1);
}

const target = resolve(root, "build/Slider.exe");
mkdirSync(dirname(target), { recursive: true });
copyFileSync(exe, target);
console.log(`\nPortable build: ${target}`);
