//! M4 开发工作台契约 —— ProjectProfile / DevPlan / ChangeSet。
//!
//! 全部为纯类型 + 纯函数,不发 IPC,可在 jsdom 下测试。

export interface AppInfo {
  dir: string;
  name: string;
  manager: string;
  scripts: Record<string, string>;
  frameworks: string[];
  port: number | null;
}

export interface ProjectProfile {
  root: string;
  package_manager: string;
  lockfile: string | null;
  is_monorepo: boolean;
  apps: AppInfo[];
  missing: string[];
  has_agents_md: boolean;
  has_claude_md: boolean;
  has_skills_dir: boolean;
  env_keys: string[];
  env_sample: string | null;
  generated_at_ms: number;
  cache_key: string;
}

// ============ DevPlan(§8.2 Plan 只读阶段产物) ============

export type DevTaskStatus = 'planned' | 'running' | 'done' | 'failed' | 'skipped';

export interface DevTask {
  id: string;
  title: string;
  /** 涉及文件(相对工作区) */
  files: string[];
  /** 依赖的任务 id */
  depends_on: string[];
  /** 执行命令(可选;有则需审批) */
  command?: string;
  /** 验收标准 */
  acceptance: string[];
  risk?: string;
  rollback?: string;
  status: DevTaskStatus;
}

export interface DevPlan {
  goal: string;
  constraints: string[];
  /** 不可触碰范围 */
  out_of_scope: string[];
  tasks: DevTask[];
}

// ============ ChangeSet(§8.2 Act 受控执行) ============

export interface FileBaseline {
  path: string;
  /** 基线内容散列(sha256 hex) */
  hash: string;
  size: number;
}

export interface ChangeSet {
  id: string;
  plan_id: string;
  created_at_ms: number;
  files: FileBaseline[];
  status: 'open' | 'conflicted' | 'applied' | 'rolledback';
}

export interface ConflictReport {
  path: string;
  expected_hash: string;
  current_hash: string;
  reason: string;
}

/** 检测写前冲突:当前散列与基线不一致的文件。 */
export function detectConflicts(
  changeset: ChangeSet,
  current: Record<string, string>,
): ConflictReport[] {
  const out: ConflictReport[] = [];
  for (const f of changeset.files) {
    const cur = current[f.path];
    if (cur == null) {
      out.push({
        path: f.path,
        expected_hash: f.hash,
        current_hash: '',
        reason: '文件已不存在',
      });
      continue;
    }
    if (cur !== f.hash) {
      out.push({
        path: f.path,
        expected_hash: f.hash,
        current_hash: cur,
        reason: '文件在创建变更集后被修改',
      });
    }
  }
  return out;
}

/** 计划里被声明为任务文件、但不在不可触碰范围中的路径集合。 */
export function plannedPaths(plan: DevPlan): string[] {
  const set = new Set<string>();
  for (const t of plan.tasks) {
    for (const f of t.files) set.add(normalizePath(f));
  }
  return [...set];
}

/** 任务依赖拓扑排序;检测环与悬空依赖。 */
export function topoSortTasks(tasks: DevTask[]): {
  order: DevTask[];
  cycle: string[];
  dangling: string[];
} {
  const byId = new Map(tasks.map((t) => [t.id, t]));
  const dangling: string[] = [];
  for (const t of tasks) {
    for (const dep of t.depends_on) {
      if (!byId.has(dep)) dangling.push(`${t.id} → ${dep}`);
    }
  }

  const visited = new Set<string>();
  const inStack = new Set<string>();
  const order: DevTask[] = [];
  const cycle: string[] = [];

  const dfs = (id: string): boolean => {
    if (inStack.has(id)) {
      cycle.push(id);
      return false;
    }
    if (visited.has(id)) return true;
    const task = byId.get(id);
    if (!task) return true;
    inStack.add(id);
    let ok = true;
    for (const dep of task.depends_on) {
      if (!dfs(dep)) ok = false;
    }
    inStack.delete(id);
    visited.add(id);
    order.push(task);
    return ok;
  };

  for (const t of tasks) dfs(t.id);
  return { order, cycle, dangling };
}

/** 校验计划结构:至少一个任务、每个任务有验收标准。 */
export function validatePlan(plan: DevPlan): string[] {
  const problems: string[] = [];
  if (!plan.goal.trim()) problems.push('计划缺少目标');
  if (plan.tasks.length === 0) problems.push('计划没有任何任务');
  for (const t of plan.tasks) {
    if (!t.title.trim()) problems.push(`任务 ${t.id} 缺少标题`);
    if (t.acceptance.length === 0) problems.push(`任务 ${t.id} 缺少验收标准`);
  }
  const { cycle, dangling } = topoSortTasks(plan.tasks);
  if (cycle.length > 0) problems.push(`任务依赖存在环: ${cycle.join(' → ')}`);
  if (dangling.length > 0) problems.push(`任务依赖不存在: ${dangling.join(', ')}`);
  return problems;
}

export function normalizePath(p: string): string {
  return p.replace(/\\/g, '/').replace(/^\.\//, '').toLowerCase();
}
