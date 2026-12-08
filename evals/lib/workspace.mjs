import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, isAbsolute, relative, resolve, sep, win32 } from 'node:path';

export function assertSafeRelativePath(filePath) {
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

export async function writeFixtureFiles(workspace, files) {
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

export async function materializeTask(task) {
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
    // 过程断言预算对 runner 公开:让代理知道轮次上限,断言才有意义
    expect: task.expect ?? null,
    uiChecks: task.uiChecks ?? null,
    debugEvidence: task.debugEvidence ?? null,
  };
  await writeFile(taskPath, `${JSON.stringify(publicTask, null, 2)}\n`, 'utf8');
  await writeFile(verifierPath, task.verifier, 'utf8');
  return { root, workspace, taskPath, resultPath, verifierPath };
}

export async function cleanUp(root) {
  if (!root) return null;
  try {
    await rm(root, { recursive: true, force: true, maxRetries: 3, retryDelay: 100 });
    return null;
  } catch (error) {
    return `temporary directory cleanup failed: ${error.message}`;
  }
}

