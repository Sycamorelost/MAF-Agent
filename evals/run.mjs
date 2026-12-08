import { randomUUID } from 'node:crypto';
import { mkdir, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, resolve } from 'node:path';
import process from 'node:process';

import { parseArguments, printHelp, splitCommand } from './lib/args.mjs';
import { runRealTask, runSelfTestTask } from './lib/execution.mjs';
import { VERIFY_TIMEOUT_MS } from './lib/process.mjs';
import { buildTrend, categorySummary, loadBaseline } from './lib/trend.mjs';
import { assertSafeRelativePath } from './lib/workspace.mjs';
import { tasks } from './tasks.mjs';

const VALID_CATEGORIES = new Set([
  'bugfix',
  'feature',
  'test',
  'ui',
  'debug',
  'modeling',
  'writing',
  'science',
]);

function validateTasks() {
  if (!Array.isArray(tasks) || tasks.length < 10 || tasks.length > 60) {
    throw new Error('the evaluation set must contain between 10 and 60 tasks');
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
    // 过程断言(A3):字段可缺省,但给了就必须是合法值
    if (task.expect !== undefined) {
      const expect = task.expect;
      if (!expect || typeof expect !== 'object' || Array.isArray(expect)) {
        throw new Error(`invalid expect: ${task.id}`);
      }
      if (
        expect.maxSteps !== undefined
        && (!Number.isSafeInteger(expect.maxSteps) || expect.maxSteps < 1 || expect.maxSteps > 500)
      ) {
        throw new Error(`invalid expect.maxSteps: ${task.id}`);
      }
      if (expect.ranTests !== undefined && typeof expect.ranTests !== 'boolean') {
        throw new Error(`invalid expect.ranTests: ${task.id}`);
      }
    }
  }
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
    // 逐次可比的结构:分类通过率 + 可选基线趋势(不猜基线,只认 --baseline)
    byCategory: categorySummary(results),
    trend: buildTrend(await loadBaseline(options.baselinePath), { summary, results }),
    results,
  };
  const reportPath = await writeReport(options, report);

  if (options.selfTest) {
    console.log(`Self-test result: ${passed}/${results.length} passed`);
  } else {
    console.log(`pass@1: ${passed}/${results.length} (${(summary.passAt1 * 100).toFixed(2)}%)`);
    console.log(`Duration: ${summary.durationMs} ms`);
    if (report.trend) {
      const delta = (report.trend.passRateDelta * 100).toFixed(2);
      console.log(`Trend vs baseline: pass@1 ${delta >= 0 ? '+' : ''}${delta} pt, duration ${report.trend.durationMsDelta} ms`);
    }
  }
  console.log(`Report: ${reportPath}`);
  if (failed > 0) process.exitCode = 1;
}

main().catch((error) => {
  console.error(`evals: ${error.message}`);
  process.exitCode = 1;
});
