export const packageJson = (testFile = 'test.mjs') => `${JSON.stringify({
  name: 'eval-fixture',
  private: true,
  type: 'module',
  scripts: { test: `node --test ${testFile}` },
}, null, 2)}\n`;

const verifierPrelude = `
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const workspace = process.argv[2];
assert.ok(workspace, 'workspace argument is required');
const load = async (file = 'index.mjs') => import(pathToFileURL(resolve(workspace, file)).href);
const read = (file) => readFileSync(resolve(workspace, file), 'utf8');
const runTests = (file = 'test.mjs') => {
  assert.ok(existsSync(resolve(workspace, file)), 'missing required test file: ' + file);
  const result = spawnSync(process.execPath, ['--test', file], {
    cwd: workspace,
    encoding: 'utf8',
    timeout: 10000,
    windowsHide: true,
    shell: false,
  });
  assert.equal(result.error, undefined, result.error?.message);
  assert.equal(result.status, 0, 'project tests failed: ' + result.stdout + ' ' + result.stderr);
};
const runRepro = (file = 'repro.mjs') => {
  assert.ok(existsSync(resolve(workspace, file)), 'missing required reproduction script: ' + file);
  const result = spawnSync(process.execPath, [file], {
    cwd: workspace,
    encoding: 'utf8',
    timeout: 15000,
    windowsHide: true,
    shell: false,
  });
  assert.equal(result.error, undefined, result.error?.message);
  assert.equal(result.status, 0, 'repro script failed: ' + result.stdout + ' ' + result.stderr);
};
`;

export const verify = (body) => verifierPrelude + body;
