import { resolve } from 'node:path';
import process from 'node:process';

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

export function parseArguments(argv) {
  const options = {
    selfTest: false,
    list: false,
    help: false,
    only: new Set(),
    concurrency: 1,
    timeoutMs: 300000,
    reportPath: null,
    baselinePath: null,
    runner: process.env.EVAL_RUNNER_CMD ?? '',
  };

  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];
    const inline = argument.match(/^(--only|--concurrency|--timeout|--report|--runner|--baseline)=(.*)$/s);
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
      case '--baseline':
        options.baselinePath = resolve(process.cwd(), readValue());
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

export function printHelp() {
  console.log(`Usage:
  node evals/run.mjs --self-test [--only id[,id]] [--concurrency 1]
  node evals/run.mjs --list
  node evals/run.mjs --runner "node /absolute/agent-runner.mjs" [options]

Options:
  --only <ids>          Run selected comma-separated task ids (repeatable)
  --concurrency <1-8>   Parallel tasks; default: 1
  --timeout <ms>        Runner timeout per task; default: 300000
  --report <path>       JSON report path; default: system temporary directory
  --baseline <path>     Compare against a previous report (adds trend fields)
  --self-test           Prove original fixtures fail, then references pass
  --list                List tasks without running them

Real runner:
  Set EVAL_RUNNER_CMD instead of --runner. The command is parsed without a shell.
  Its process receives EVAL_TASK_PATH, EVAL_WORKSPACE, EVAL_RESULT_PATH,
  EVAL_TASK_ID, EVAL_CATEGORY, and EVAL_TIMEOUT_MS.
  It may write {"steps": 2, "tokens": 100, "ranTests": true} to EVAL_RESULT_PATH.
  Missing metrics remain null. A zero exit code is required before verification.
  Tasks with process assertions fail when steps exceed the limit or ranTests is
  required but not reported.`);
}

export function splitCommand(command) {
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
