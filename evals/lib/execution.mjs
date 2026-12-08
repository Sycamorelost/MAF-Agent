import { mkdir, rm } from 'node:fs/promises';

import { evaluateProcessChecks, processFailures } from './assertions.mjs';
import { VERIFY_TIMEOUT_MS, processFailure, readMetrics, runProcess, verifyTask } from './process.mjs';
import { cleanUp, materializeTask, writeFixtureFiles } from './workspace.mjs';

export async function runRealTask(task, options, runner) {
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
    ranTests: null,
    processChecks: null,
    runner: null,
    verification: null,
    error: null,
    uiChecks: task.uiChecks ?? null,
    debugEvidence: task.debugEvidence ?? null,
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
    result.ranTests = metrics.ranTests;
    // 过程断言:结果正确不代表过程合规(轮次超限 / 没跑测试)
    result.processChecks = evaluateProcessChecks(task.expect, metrics);
    const processFailureText = processFailures(result.processChecks);
    const runnerFailure = processFailure(result.runner, 'runner', options.timeoutMs);
    if (runnerFailure || metrics.error) {
      result.error = [runnerFailure, metrics.error].filter(Boolean).join('; ');
    } else {
      result.verification = await verifyTask(materialized);
      const verificationFailure = processFailure(result.verification, 'verification', VERIFY_TIMEOUT_MS);
      result.passed = !verificationFailure && processFailureText.length === 0;
      result.error = [verificationFailure, ...processFailureText].filter(Boolean).join('; ') || null;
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

export async function runSelfTestTask(task) {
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
    ranTests: null,
    processChecks: null,
    initial: null,
    reference: null,
    error: null,
    uiChecks: task.uiChecks ?? null,
    debugEvidence: task.debugEvidence ?? null,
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
