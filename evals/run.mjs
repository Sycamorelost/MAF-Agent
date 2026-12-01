import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, isAbsolute, relative, resolve, sep, win32 } from 'node:path';
import process from 'node:process';
import { tasks } from './tasks.mjs';

const MAX_OUTPUT_CHARS = 16000;
const VERIFY_TIMEOUT_MS = 15000;
const VALID_CATEGORIES = new Set(['bugfix', 'feature', 'test']);

function assertSafeRelativePath(filePath) {
  if (
    typeof filePath !== 'string'
    || filePath.length === 0
    || filePath.length > 160
    || filePath.includes('\0')
    || filePath.includes('\\')
    || isAbsolute(filePath)
    || win32.isAbsolute(filePath)
  ) {
    throw new Error(`unsafe fixture path: ${String(filePath)}`);
  }
  const segments = filePath.split('/');
  if (segments.some((segment) => !segment || segment === '.' || segment === '..')) {
    throw new Error(`unsafe fixture path: ${filePath}`);
  }
}

function validateTasks() {
  if (!Array.isArray(tasks) || tasks.length < 10 || tasks.length > 20) {
    throw new Error('the evaluation set must contain between 10 and 20 tasks');
  }
  const ids = new Set();
  for (const task of tasks) {
    if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(task.id) || ids.has(task.id)) {
      throw new Error(`invalid or duplicate task id: ${task.id}`);
    }
    ids.add(task.id);
    if (!VALID_CATEGORIES.has(task.category) || !task.title || !task.prompt) {
      throw new Error(`incomplete task definition: ${task.id}`);
    }
    if (!task.files || Object.keys(task.files).length === 0 || !task.reference || !task.verifier) {
      throw new Error(`missing fixture, reference, or verifier: ${task.id}`);
    }
    for (const collection of [task.files, task.reference]) {
      for (const [filePath, content] of Object.entries(collection)) {
        assertSafeRelativePath(filePath);
        if (typeof content !== 'string') throw new Error(`non-string fixture: ${task.id}/${filePath}`);
      }
    }
    if (typeof task.verifier !== 'string') throw new Error(`invalid verifier: ${task.id}`);
  }
}

function takeValue(argv, index, option) {
  const value = argv[index + 1];
  if (value === undefined) throw new Error(`${option} requires a value`);
  return value;
}

function positiveInteger(value, option, minimum, maximum) {
  if (!/^\d+$/.test(value)) throw new Error(`${option} must be an integer`);
  const parsed = Number(value);
  if (parsed < minimum || parsed > maximum) {
    throw new Error(`${option} must be between ${minimum} and ${maximum}`);
  }
  return parsed;
}

function parseArguments(argv) {
  const options = {
    selfTest: false,
    list: false,
    help: false,
    only: new Set(),
    concurrency: 1,
    timeoutMs: 300000,
    reportPath: null,
    runner: process.env.EVAL_RUNNER_CMD ?? '',
  };

  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];
    const inline = argument.match(/^(--only|--concurrency|--timeout|--report|--runner)=(.*)$/s);
    const option = inline?.[1] ?? argument;
    let value = inline?.[2];
    const readValue = () => {
      if (value === undefined) {
        value = takeValue(argv, index, option);
        index += 1;
      }
      return value;
    };

    switch (option) {
      case '--self-test':
        if (inline) throw new Error('--self-test does not take a value');
        options.selfTest = true;
        break;
      case '--list':
        if (inline) throw new Error('--list does not take a value');
        options.list = true;
        break;
      case '--help':
      case '-h':
        if (inline) throw new Error('--help does not take a value');
        options.help = true;
        break;
      case '--only':
        for (const id of readValue().split(',')) {
          const trimmed = id.trim();
          if (!trimmed) throw new Error('--only contains an empty task id');
          options.only.add(trimmed);
        }
        break;
      case '--concurrency':
        options.concurrency = positiveInteger(readValue(), '--concurrency', 1, 8);
        break;
      case '--timeout':
        options.timeoutMs = positiveInteger(readValue(), '--timeout', 1000, 3600000);
        break;
      case '--report':
        options.reportPath = resolve(process.cwd(), readValue());
        break;
      case '--runner':
        options.runner = readValue();
        break;
      default:
        throw new Error(`unknown option: ${argument}`);
    }
  }
  return options;
}

function printHelp() {
  console.log(`Usage:
  node evals/run.mjs --self-test [--only id[,id]] [--concurrency 1]
  node evals/run.mjs --list
  node evals/run.mjs --runner "node /absolute/agent-runner.mjs" [options]

Options:
  --only <ids>          Run selected comma-separated task ids (repeatable)
  --concurrency <1-8>   Parallel tasks; default: 1
  --timeout <ms>        Runner timeout per task; default: 300000
  --report <path>       JSON report path; default: system temporary directory
  --self-test           Prove original fixtures fail, then references pass
  --list                List tasks without running them

Real runner:
  Set EVAL_RUNNER_CMD instead of --runner. The command is parsed without a shell.
  Its process receives EVAL_TASK_PATH, EVAL_WORKSPACE, EVAL_RESULT_PATH,
  EVAL_TASK_ID, EVAL_CATEGORY, and EVAL_TIMEOUT_MS.
  It may write {"steps": 2, "tokens": 100} to EVAL_RESULT_PATH.
  Missing metrics remain null. A zero exit code is required before verification.`);
}

function splitCommand(command) {
  if (typeof command !== 'string' || !command.trim()) {
    throw new Error('a runner is required; use --runner or EVAL_RUNNER_CMD');
  }
  const parts = [];
  let current = '';
  let quote = null;
  let started = false;

  for (let index = 0; index < command.length; index += 1) {
    const char = command[index];
    if (quote) {
      if (char === quote) {
        quote = null;
      } else if (char === '\\' && quote === '"' && command[index + 1] === '"') {
        current += '"';
        index += 1;
      } else {
        current += char;
      }
      started = true;
    } else if (char === '"' || char === "'") {
      quote = char;
      started = true;
    } else if (/\s/.test(char)) {
      if (started) {
        parts.push(current);
        current = '';
        started = false;
      }
    } else {
      current += char;
      started = true;
    }
  }
  if (quote) throw new Error('unclosed quote in runner command');
  if (started) parts.push(current);
  if (parts.length === 0 || parts[0].includes('\0')) throw new Error('invalid runner command');
  return parts;
}

async function writeFixtureFiles(workspace, files) {
  for (const [filePath, content] of Object.entries(files)) {
    assertSafeRelativePath(filePath);
    const destination = resolve(workspace, ...filePath.split('/'));
    const fromWorkspace = relative(workspace, destination);
    if (!fromWorkspace || fromWorkspace.startsWith(`..${sep}`) || fromWorkspace === '..' || isAbsolute(fromWorkspace)) {
      throw new Error(`fixture escapes workspace: ${filePath}`);
    }
    await mkdir(dirname(destination), { recursive: true });
    await writeFile(destination, content, 'utf8');
  }
}

async function materializeTask(task) {
  const root = await mkdtemp(resolve(tmpdir(), 'myagent-eval-'));
  const workspace = resolve(root, 'workspace');
  await mkdir(workspace);
  await writeFixtureFiles(workspace, task.files);
  const taskPath = resolve(root, 'task.json');
  const resultPath = resolve(root, 'runner-result.json');
  const verifierPath = resolve(root, 'verify.mjs');
  const publicTask = {
    id: task.id,
    category: task.category,
    title: task.title,
    prompt: task.prompt,
    workspace,
  };
  await writeFile(taskPath, `${JSON.stringify(publicTask, null, 2)}\n`, 'utf8');
  await writeFile(verifierPath, task.verifier, 'utf8');
  return { root, workspace, taskPath, resultPath, verifierPath };
}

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

async function runProcess(command, args, { cwd, env = process.env, timeoutMs }) {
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

function processFailure(result, label, timeoutMs) {
  if (result.timedOut) return `${label} timed out after ${timeoutMs} ms`;
  if (result.error) return `${label} error: ${result.error}`;
  if (result.exitCode !== 0) {
    return `${label} exited with code ${String(result.exitCode)}${result.signal ? ` (${result.signal})` : ''}`;
  }
  return null;
}

async function verifyTask(materialized) {
  const result = await runProcess(
    process.execPath,
    [materialized.verifierPath, materialized.workspace],
    { cwd: materialized.workspace, timeoutMs: VERIFY_TIMEOUT_MS },
  );
  return { ...result, passed: processSucceeded(result) };
}

async function readMetrics(resultPath) {
  let source;
  try {
    source = await readFile(resultPath, 'utf8');
  } catch (error) {
    if (error.code === 'ENOENT') return { steps: null, tokens: null, error: null };
    return { steps: null, tokens: null, error: `cannot read runner result: ${error.message}` };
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
    return { ...metrics, error: null };
  } catch (error) {
    return { steps: null, tokens: null, error: `invalid runner result: ${error.message}` };
  }
}

async function cleanUp(root) {
  if (!root) return null;
  try {
    await rm(root, { recursive: true, force: true, maxRetries: 3, retryDelay: 100 });
    return null;
  } catch (error) {
    return `temporary directory cleanup failed: ${error.message}`;
  }
}

async function runRealTask(task, options, runner) {
  const startedAt = Date.now();
  let materialized = null;
  const result = {
    id: task.id,
    category: task.category,
    title: task.title,
    passed: false,
    durationMs: 0,
    steps: null,
    tokens: null,
    runner: null,
    verification: null,
    error: null,
  };

  try {
    materialized = await materializeTask(task);
    result.runner = await runProcess(runner[0], runner.slice(1), {
      cwd: materialized.workspace,
      timeoutMs: options.timeoutMs,
      env: {
        ...process.env,
        EVAL_TASK_PATH: materialized.taskPath,
        EVAL_WORKSPACE: materialized.workspace,
        EVAL_RESULT_PATH: materialized.resultPath,
        EVAL_TASK_ID: task.id,
        EVAL_CATEGORY: task.category,
        EVAL_TIMEOUT_MS: String(options.timeoutMs),
      },
    });
    const metrics = await readMetrics(materialized.resultPath);
    result.steps = metrics.steps;
    result.tokens = metrics.tokens;
    const runnerFailure = processFailure(result.runner, 'runner', options.timeoutMs);
    if (runnerFailure || metrics.error) {
      result.error = [runnerFailure, metrics.error].filter(Boolean).join('; ');
    } else {
      result.verification = await verifyTask(materialized);
      const verificationFailure = processFailure(result.verification, 'verification', VERIFY_TIMEOUT_MS);
      result.passed = !verificationFailure;
      result.error = verificationFailure;
    }
  } catch (error) {
    result.error = `evaluation error: ${error.message}`;
  } finally {
    const cleanupFailure = await cleanUp(materialized?.root);
    if (cleanupFailure) {
      result.passed = false;
      result.error = [result.error, cleanupFailure].filter(Boolean).join('; ');
    }
    result.durationMs = Date.now() - startedAt;
  }
  return result;
}

async function runSelfTestTask(task) {
  const startedAt = Date.now();
  let materialized = null;
  const result = {
    id: task.id,
    category: task.category,
    title: task.title,
    passed: false,
    durationMs: 0,
    steps: null,
    tokens: null,
    initial: null,
    reference: null,
    error: null,
  };

  try {
    materialized = await materializeTask(task);
    result.initial = await verifyTask(materialized);
    const originalFailedCleanly = !result.initial.passed
      && !result.initial.timedOut
      && !result.initial.error
      && result.initial.exitCode !== null;

    await rm(materialized.workspace, { recursive: true, force: true });
    await mkdir(materialized.workspace);
    await writeFixtureFiles(materialized.workspace, task.files);
    await writeFixtureFiles(materialized.workspace, task.reference);
    result.reference = await verifyTask(materialized);

    result.passed = originalFailedCleanly && result.reference.passed;
    if (!originalFailedCleanly) {
      result.error = result.initial.passed
        ? 'original fixture unexpectedly passed verification'
        : 'original fixture did not fail with a normal verification exit';
    } else if (!result.reference.passed) {
      result.error = processFailure(result.reference, 'reference verification', VERIFY_TIMEOUT_MS);
    }
  } catch (error) {
    result.error = `self-test error: ${error.message}`;
  } finally {
    const cleanupFailure = await cleanUp(materialized?.root);
    if (cleanupFailure) {
      result.passed = false;
      result.error = [result.error, cleanupFailure].filter(Boolean).join('; ');
    }
    result.durationMs = Date.now() - startedAt;
  }
  return result;
}

async function runWithConcurrency(selectedTasks, concurrency, worker) {
  const results = new Array(selectedTasks.length);
  let nextIndex = 0;
  let completed = 0;
  const lane = async () => {
    while (nextIndex < selectedTasks.length) {
      const index = nextIndex;
      nextIndex += 1;
      const result = await worker(selectedTasks[index]);
      results[index] = result;
      completed += 1;
      const status = result.passed ? 'PASS' : 'FAIL';
      console.log(`[${completed}/${selectedTasks.length}] ${status} ${result.id} (${result.durationMs} ms, steps=${String(result.steps)}, tokens=${String(result.tokens)})`);
      if (!result.passed && result.error) console.log(`  ${result.error}`);
    }
  };
  await Promise.all(Array.from({ length: Math.min(concurrency, selectedTasks.length) }, lane));
  return results;
}

async function writeReport(options, report) {
  const reportPath = options.reportPath ?? resolve(
    tmpdir(),
    'myagent-evals',
    `report-${new Date().toISOString().replace(/[:.]/g, '-')}-${process.pid}-${randomUUID().slice(0, 8)}.json`,
  );
  await mkdir(dirname(reportPath), { recursive: true });
  await writeFile(reportPath, `${JSON.stringify(report, null, 2)}\n`, { encoding: 'utf8', flag: 'wx' });
  return reportPath;
}

function selectedTasks(options) {
  const selected = options.only.size === 0
    ? tasks
    : tasks.filter((task) => options.only.has(task.id));
  if (selected.length !== options.only.size && options.only.size > 0) {
    const found = new Set(selected.map((task) => task.id));
    const unknown = [...options.only].filter((id) => !found.has(id));
    throw new Error(`unknown task id(s): ${unknown.join(', ')}`);
  }
  return selected;
}

async function main() {
  validateTasks();
  const options = parseArguments(process.argv.slice(2));
  if (options.help) {
    printHelp();
    return;
  }
  if (options.list) {
    for (const [index, task] of tasks.entries()) {
      console.log(`${String(index + 1).padStart(2, ' ')}. ${task.id} [${task.category}] ${task.title}`);
    }
    console.log(`Total: ${tasks.length}`);
    return;
  }
  if (options.only.size > 0 && options.list) return;

  const selected = selectedTasks(options);
  let runner = null;
  if (!options.selfTest) runner = splitCommand(options.runner);

  console.log(`${options.selfTest ? 'Self-test' : 'Evaluation'}: ${selected.length} task(s), concurrency=${options.concurrency}`);
  const startedAt = Date.now();
  const results = await runWithConcurrency(
    selected,
    options.concurrency,
    (task) => options.selfTest ? runSelfTestTask(task) : runRealTask(task, options, runner),
  );
  const passed = results.filter((result) => result.passed).length;
  const failed = results.length - passed;
  const summary = {
    total: results.length,
    passed,
    failed,
    ...(options.selfTest ? {} : { passAt1: results.length ? passed / results.length : 0 }),
    durationMs: Date.now() - startedAt,
  };
  const report = {
    mode: options.selfTest ? 'self-test' : 'evaluation',
    generatedAt: new Date().toISOString(),
    node: process.version,
    concurrency: options.concurrency,
    timeoutMs: options.selfTest ? VERIFY_TIMEOUT_MS : options.timeoutMs,
    summary,
    results,
  };
  const reportPath = await writeReport(options, report);

  if (options.selfTest) {
    console.log(`Self-test result: ${passed}/${results.length} passed`);
  } else {
    console.log(`pass@1: ${passed}/${results.length} (${(summary.passAt1 * 100).toFixed(2)}%)`);
    console.log(`Duration: ${summary.durationMs} ms`);
  }
  console.log(`Report: ${reportPath}`);
  if (failed > 0) process.exitCode = 1;
}

main().catch((error) => {
  console.error(`evals: ${error.message}`);
  process.exitCode = 1;
});
