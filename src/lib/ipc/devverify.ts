//! M5 本机 HTTP 健康探测 IPC 包装(对应 Rust dev_http_probe)。

import { invoke } from '@tauri-apps/api/core';

export interface HttpProbe {
  url: string;
  ok: boolean;
  status: number | null;
  latency_ms: number;
  error: string | null;
}

/** 仅允许回环地址(127.0.0.1 / localhost / [::1])。 */
export const devHttpProbe = (
  url: string,
  timeoutMs = 3000,
  expectStatus: number[] | null = null,
) =>
  invoke<HttpProbe>('dev_http_probe', {
    url,
    timeoutMs,
    expectStatus,
  });
