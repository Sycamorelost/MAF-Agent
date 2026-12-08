//! C2 设计一致性卡(计划页)—— 扫描工作区 CSS 里的硬编码颜色/字号/间距/圆角。

import { useState } from 'react';
import { fsList, fsReadText } from '../../lib/ipc/fs';
import {
  SKIP_DIRS,
  scanCssTokens,
  summarizeTokens,
  type TokenViolation,
} from '../../lib/devworkbench/designTokens';

const MAX_FILES = 40;

async function collectCss(dir: string, sessionId: string, out: string[], depth: number): Promise<void> {
  if (depth > 4 || out.length >= MAX_FILES) return;
  const entries = await fsList(dir, sessionId);
  for (const e of entries) {
    if (out.length >= MAX_FILES) return;
    if (e.is_dir) {
      if (!SKIP_DIRS.has(e.name) && !e.name.startsWith('.')) {
        await collectCss(e.rel, sessionId, out, depth + 1);
      }
    } else if (/\.css$/i.test(e.name)) {
      out.push(e.rel);
    }
  }
}

export function DesignTokenCard({ sessionId }: { sessionId: string }) {
  const [hits, setHits] = useState<TokenViolation[] | null>(null);
  const [scanned, setScanned] = useState(0);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const scan = async () => {
    setBusy(true);
    setErr(null);
    const files: string[] = [];
    try {
      await collectCss('src', sessionId, files, 0);
    } catch {
      // 没有 src 目录时退回工作区根目录(只看一层,避免扫描整个仓库)
      try {
        const root = await fsList('', sessionId);
        for (const e of root) if (!e.is_dir && /\.css$/i.test(e.name)) files.push(e.rel);
      } catch (e) {
        setErr(e instanceof Error ? e.message : String(e));
      }
    }
    const found: TokenViolation[] = [];
    for (const file of files) {
      try {
        const text = await fsReadText(file, 0, 60_000, sessionId);
        found.push(...scanCssTokens(file, text));
      } catch {
        // 单文件读取失败不影响其余文件
      }
    }
    setScanned(files.length);
    setHits(found);
    setBusy(false);
  };

  const summary = hits ? summarizeTokens(hits) : null;

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">设计一致性</span>
        {summary ? (
          <span className={`dwb-chip ${summary.total > 0 ? 'warn' : 'ok'}`}>
            {summary.total > 0 ? `${summary.total} 处硬编码` : '通过'}
          </span>
        ) : null}
        <span className="sp" />
        <button type="button" className="btn xs" disabled={busy} onClick={() => void scan()}>
          {busy ? '扫描中…' : '扫描 CSS'}
        </button>
      </div>

      {err ? (
        <div className="dwb-err" role="alert">
          {err}
        </div>
      ) : null}
      {!hits ? (
        <div className="dwb-muted">
          扫描 src 下的 CSS(最多 {MAX_FILES} 个文件),检查颜色、字号、间距、圆角是否走设计令牌。
        </div>
      ) : hits.length === 0 ? (
        <div className="dwb-ok">已扫描 {scanned} 个文件:没有发现硬编码颜色/字号/间距/圆角。</div>
      ) : (
        <>
          <div className="dwb-muted">
            扫描 {scanned} 个文件 · 颜色 {summary?.color} · 字号 {summary?.['font-size']} · 间距{' '}
            {summary?.spacing} · 圆角 {summary?.radius}
          </div>
          <ul className="scn-issue-list">
            {hits.slice(0, 30).map((h, i) => (
              <li key={`${h.file}-${h.line}-${i}`} className="warn">
                <span className="scn-issue-kind">{h.kind}</span>
                <code className="plan-file" title={h.snippet}>
                  {h.file}:{h.line}
                </code>
                <span>{h.value}</span>
              </li>
            ))}
          </ul>
          {hits.length > 30 ? <div className="dwb-muted">其余 {hits.length - 30} 处未展开</div> : null}
        </>
      )}
    </div>
  );
}
