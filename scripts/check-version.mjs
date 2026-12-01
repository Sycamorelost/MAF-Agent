#!/usr/bin/env node
/**
 * 版本一致性检查：package.json / src-tauri/Cargo.toml / src-tauri/tauri.conf.json
 * 三处版本必须相同，否则发布产物与 CHANGELOG 会对不上。
 */
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const root = resolve(process.cwd());
const pkg = JSON.parse(readFileSync(resolve(root, 'package.json'), 'utf8'));

const cargo = readFileSync(resolve(root, 'src-tauri/Cargo.toml'), 'utf8');
const cargoVersion = (cargo.match(/^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m) || [])[1];

const tauri = JSON.parse(readFileSync(resolve(root, 'src-tauri/tauri.conf.json'), 'utf8'));
const tauriVersion = tauri.version;

const rows = [
  ['package.json', pkg.version],
  ['src-tauri/Cargo.toml', cargoVersion],
  ['src-tauri/tauri.conf.json', tauriVersion],
];

const versions = new Set(rows.map(([, v]) => v).filter(Boolean));
const ok = rows.every(([, v]) => !!v) && versions.size === 1;

for (const [file, v] of rows) {
  console.log(`${v ? (ok ? '✓' : '✗') : '✗'} ${file}: ${v || '(未找到)'}`);
}

if (!ok) {
  console.error('[version] 版本不一致或缺失,发布前必须统一。');
  process.exit(1);
}
console.log(`[version] 三处版本一致: ${[...versions][0]}`);
