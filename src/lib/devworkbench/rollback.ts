//! M4 按 ChangeSet 回滚 —— 复用已有 backups(§8.2.6)。
//!
//! 不新建快照体系:ChangeSet 只记录"何时开始写",回滚时取该时刻之后
//! 由本会话产生的备份逐条还原。这样回滚与手动撤销走同一条可靠链路。

import { fsBackupList, fsRestore, type FsBackup } from '../ipc/fs';
import type { ChangeSet } from './types';

export interface RollbackResult {
  changeSetId: string;
  restored: number;
  failed: { id: string; rel: string; error: string }[];
  /** 没有找到可回滚备份时的说明 */
  note?: string;
}

/** 解析备份 created 时间(ISO 字符串)→ 毫秒;无法解析返回 0。 */
export function backupTime(created: string): number {
  const t = Date.parse(created);
  return Number.isFinite(t) ? t : 0;
}

/** 选出属于某变更集的备份:同一会话 + 创建时间不早于变更集创建时间。 */
export function pickBackupsForChangeSet(
  backups: FsBackup[],
  changeSet: ChangeSet,
): FsBackup[] {
  return backups.filter((b) => {
    if (!b.existed) return false; // 新建文件没有旧内容可还原,删除由文件系统侧处理
    return backupTime(b.created) >= changeSet.created_at_ms;
  });
}

/**
 * 回滚一个变更集:按备份逆序还原。
 * 单条失败只记录,不中断其余还原(避免一部分文件永久留在新状态)。
 */
export async function rollbackChangeSet(
  changeSet: ChangeSet,
  sessionId: string | null,
): Promise<RollbackResult> {
  const all = await fsBackupList(sessionId).catch(() => [] as FsBackup[]);
  const targets = pickBackupsForChangeSet(all, changeSet);
  if (targets.length === 0) {
    return {
      changeSetId: changeSet.id,
      restored: 0,
      failed: [],
      note: '未找到该变更集之后的备份,可能已被手动撤销或未产生写入',
    };
  }

  let restored = 0;
  const failed: RollbackResult['failed'] = [];
  // 逆序:后写的先还原,减少中间态
  for (const b of [...targets].reverse()) {
    try {
      await fsRestore(b.id, sessionId);
      restored += 1;
    } catch (e) {
      failed.push({ id: b.id, rel: b.rel, error: e instanceof Error ? e.message : String(e) });
    }
  }
  return { changeSetId: changeSet.id, restored, failed };
}

/** 批量回滚(逆序处理变更集,后执行的先撤销)。 */
export async function rollbackChangeSets(
  changeSets: ChangeSet[],
  sessionId: string | null,
): Promise<RollbackResult[]> {
  const out: RollbackResult[] = [];
  for (const cs of [...changeSets].reverse()) {
    out.push(await rollbackChangeSet(cs, sessionId));
  }
  return out;
}
