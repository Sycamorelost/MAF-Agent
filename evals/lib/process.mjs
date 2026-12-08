import { spawn } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import process from 'node:process';

const MAX_OUTPUT_CHARS = 16000;
export const VERIFY_TIMEOUT_MS = 15000;

function limitedAppender() {
  let value = '';
  let truncated = false;
  return {
    append(chunk) {
      if (truncated) return;
      value += chunk.toString('utf8');
      if (value.length > MAX_OUTPUT_CHARS) {
        value = `${value.slice(0, MAX_OUTPUT_CHARS)}\n...[output truncated]`;
        truncated = true;
      }
    },
    value: () => value,
  };
}

export async function runProcess(command, args, { cwd, env = process.env, timeoutMs }) {
  const startedAt = Date.now();
  return new Promise((resolveResult) => {
    let child;
    let finished = false;
    let timedOut = false;
    let processError = null;
    let timer = null;
    const stdout = limitedAppender();
    const stderr = limitedAppender();

    const finish = (exitCode, signal) => {
      if (finished) return;
      finished = true;
      clearTimeout(timer);
      resolveResult({
        exitCode,
        signal,
        timedOut,
        error: processError?.message ?? null,
        stdout: stdout.value(),
        stderr: stderr.value(),
        durationMs: Date.now() - startedAt,
      });
    };

    try {
      child = spawn(command, args, {
        cwd,
        env,
        shell: false,
        windowsHide: true,
        stdio: ['ignore', 'pipe', 'pipe'],
      });
    } catch (error) {
      processError = error;
      finish(null, null);
      return;
    }

    timer = setTimeout(() => {
      timedOut = true;
      child.kill();
    }, timeoutMs);

    child.stdout.on('data', stdout.append);
    child.stderr.on('data', stderr.append);
    child.on('error', (error) => {
      processError = error;
      finish(null, null);
    });
    child.on('close', (exitCode, signal) => finish(exitCode, signal));
  });
}

function processSucceeded(result) {
  return !result.timedOut && !result.error && result.exitCode === 0;
}

export function processFailure(result, label, timeoutMs) {
  if (result.timedOut) return `${label} timed out after ${timeoutMs} ms`;
  if (result.error) return `${label} error: ${result.error}`;
  if (result.exitCode !== 0) {
    return `${label} exited with code ${String(result.exitCode)}${result.signal ? ` (${result.signal})` : ''}`;
  }
  return null;
}

export async function verifyTask(materialized) {
  const result = await runProcess(
    process.execPath,
    [materialized.verifierPath, materialized.workspace],
    { cwd: materialized.workspace, timeoutMs: VERIFY_TIMEOUT_MS },
  );
  return { ...result, passed: processSucceeded(result) };
}

export async function readMetrics(resultPath) {
  let source;
  try {
    source = await readFile(resultPath, 'utf8');
  } catch (error) {
    if (error.code === 'ENOENT') return { steps: null, tokens: null, ranTests: null, error: null };
    return { steps: null, tokens: null, ranTests: null, error: `cannot read runner result: ${error.message}` };
  }

  try {
    const result = JSON.parse(source);
    if (!result || Array.isArray(result) || typeof result !== 'object') {
      throw new Error('result must be a JSON object');
    }
    const metrics = {};
    for (const key of ['steps', 'tokens']) {
      const value = result[key];
      if (value === undefined || value === null) {
        metrics[key] = null;
      } else if (!Number.isSafeInteger(value) || value < 0) {
        throw new Error(`${key} must be a non-negative safe integer or null`);
      } else {
        metrics[key] = value;
      }
    }
    // 过程断言(A3):ranTests 由 runner 上报,缺省为 null(不猜测)
    const ranTests = result.ranTests;
    if (ranTests === undefined || ranTests === null) {
      metrics.ranTests = null;
    } else if (typeof ranTests !== 'boolean') {
      throw new Error('ranTests must be a boolean or null');
    } else {
      metrics.ranTests = ranTests;
    }
    return { ...metrics, error: null };
  } catch (error) {
    return { steps: null, tokens: null, ranTests: null, error: `invalid runner result: ${error.message}` };
  }
}
