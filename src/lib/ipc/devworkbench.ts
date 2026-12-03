//! M4 开发工作台 IPC 包装。

import { invoke } from '@tauri-apps/api/core';
import type { ProjectProfile } from '../devworkbench/types';

export const devProjectProfile = (root: string) =>
  invoke<ProjectProfile>('dev_project_profile', { root });

export const devProjectProfileClearCache = (root?: string | null) =>
  invoke<void>('dev_project_profile_clear_cache', { root: root ?? null });
