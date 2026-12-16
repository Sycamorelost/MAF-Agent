//! W2.5 可选字段加密 IPC —— 对应 Rust 侧 field_crypt / memory::crypt。

import { invoke } from '@tauri-apps/api/core';

/** 加密状态(默认关闭;不含任何密钥内容)。 */
export interface EncryptionStatus {
  enabled: boolean;
  /** 已加密的记忆条目正文条数 */
  encrypted: number;
  /** 记忆条目总数 */
  total: number;
}

export const encryptionSettingsGet = () => invoke<EncryptionStatus>('encryption_settings_get');

/** 保存开关:开启会加密既有正文,关闭会还原为明文。 */
export const encryptionSettingsSave = (config: { enabled: boolean }) =>
  invoke<EncryptionStatus>('encryption_settings_save', { config });
