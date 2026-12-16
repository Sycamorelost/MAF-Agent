//! Tauri IPC 封装,统一类型与错误处理。
//!
//! 按领域拆分为子模块,本文件仅做聚合导出,保持 `import * as ipc from './ipc'` 兼容。

export * from './types';
export * from './session';
export * from './message';
export * from './attachment';
export * from './doc';
export * from './projects';
export * from './rules';
export * from './checkpoints';
export * from './git';
export * from './hunks';
export * from './impact';
export * from './island';
export * from './review';
export * from './memory';
export * from './memoryCompose';
export * from './provider';
export * from './usage';
export * from './websearch';
export * from './export';
export * from './notes';
export * from './noteTemplates';
export * from './docVersions';
export * from './fs';
export * from './automation';
export * from './diagnostics';
export * from './encryption';
export * from './deliverable';
export * from './design';
export * from './decision';
export * from './task';
export * from './tutorial';
export * from './subagent';
