// Writes a release's version into the files the launcher reads its own from. In git they keep the development version, which never
// updates itself (releases.rs is_dev_version).
// Run: node scripts/set-version.mjs <x.y.z>   (.github/workflows/release.yml)
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const version = process.argv[2] ?? '';
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`not a version: "${version}"`);
const set = (file, pattern, text) => {
  const path = fileURLToPath(new URL(`../src-tauri/${file}`, import.meta.url));
  const old = readFileSync(path, 'utf8');
  if (!pattern.test(old)) throw new Error(`no version in ${file}`);
  writeFileSync(path, old.replace(pattern, text));
};
set('tauri.conf.json', /"version": "[^"]*"/, `"version": "${version}"`);
set('Cargo.toml', /^version = "[^"]*"/m, `version = "${version}"`);
