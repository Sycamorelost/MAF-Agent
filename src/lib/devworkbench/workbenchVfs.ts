//! M4 把 applyChangeSet 引擎接到真实文件系统(会话工作区)。
//!
//! 读写全部走 `lib/ipc/fs.ts`,写/删前自动备份,可回滚。
//!
//! 语义约定(与 fs_read_text 预览分页区分):
//! - 只有“文件不存在”返回 null;
//! - 权限、越界、超限等错误必须抛出,不能伪装成新建文件;
//! - 用 `fs_read_snapshot` 取整份内容,绝不基于截断文本做散列。

import { fsDelete, fsReadSnapshot, fsWriteText } from '../ipc/fs';
import type { Hasher, Vfs } from './apply';
import { defaultHasher } from './apply';

/** 精确读取上限:超过直接报错,不做静默截断。 */
const READ_BYTES = 4 * 1024 * 1024;

/** 构造一个绑定到会话工作区的真实 VFS。 */
export function workbenchVfs(sessionId: string | null): Vfs {
  return {
    async get(path: string) {
      const snapshot = await fsReadSnapshot(path, sessionId, READ_BYTES);
      return snapshot ? snapshot.text : null;
    },
    async put(path: string, content: string) {
      await fsWriteText(path, content, sessionId);
    },
    async delete(path: string) {
      await fsDelete(path, sessionId);
    },
  };
}

/** 真实内容散列(webview 用 crypto.subtle)。 */
export const hashFileContent = defaultHasher;

/** 为一个文件生成基线(FileBaseline):不存在时散列为空。 */
export async function baselineOf(
  path: string,
  vfs: Vfs,
  hash: Hasher = hashFileContent,
): Promise<{ path: string; hash: string; size: number }> {
  const content = await vfs.get(path);
  if (content == null) return { path, hash: '', size: 0 };
  return { path, hash: await hash(content), size: content.length };
}
