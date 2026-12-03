//! 项目画像卡(§8.1)—— 计划页顶部的紧凑摘要。
//!
//! 只做三件事:说清「这是什么项目 / 有哪些真实脚本 / 缺什么」;
//! 不猜缺失项为可用,不展示 .env 的值(只展示键名)。

import { useEffect } from 'react';
import { useProjectProfileStore } from '../../stores/projectProfile';
import { IconRefresh } from '../icons';

export function ProjectProfileCard({ root }: { root: string | null }) {
  const entry = useProjectProfileStore((s) => (root ? s.byRoot[root] : undefined));
  const load = useProjectProfileStore((s) => s.load);

  useEffect(() => {
    void load(root);
  }, [root, load]);

  if (!root) {
    // 没有工作区时不隐藏整张卡:否则用户会以为"项目画像没做",实际是没有项目可扫
    return (
      <div className="dwb-card">
        <div className="dwb-card-head">
          <span className="dwb-card-title">项目画像</span>
        </div>
        <div className="dwb-muted">未打开工作区。打开项目后这里会显示包管理器、脚本与缺失项。</div>
      </div>
    );
  }
  const profile = entry?.profile ?? null;

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">项目画像</span>
        <span className="sp" />
        {profile && (
          <span className="dwb-card-sub">
            {profile.package_manager}
            {profile.lockfile ? ` · ${profile.lockfile}` : ''}
          </span>
        )}
        <button
          type="button"
          className="icon-btn"
          title="重新扫描项目画像"
          onClick={() => void load(root, true)}
        >
          <IconRefresh size={12} />
        </button>
      </div>

      {entry?.loading && !profile ? <div className="dwb-muted">扫描中…</div> : null}
      {entry?.error ? <div className="dwb-err">{entry.error}</div> : null}
      {!profile && !entry?.loading && !entry?.error ? (
        <div className="dwb-muted">尚未扫描</div>
      ) : null}

      {profile && (
        <>
          <div className="dwb-chips">
            <span className="dwb-chip">{profile.is_monorepo ? 'monorepo' : '单应用'}</span>
            <span className="dwb-chip">{profile.apps.length} 个应用</span>
            {profile.has_agents_md ? <span className="dwb-chip ok">AGENTS.md</span> : null}
            {profile.has_claude_md ? <span className="dwb-chip ok">CLAUDE.md</span> : null}
            {profile.has_skills_dir ? <span className="dwb-chip ok">.myagent/skills</span> : null}
          </div>

          {profile.apps.slice(0, 4).map((app) => (
            <div key={app.dir} className="dwb-app">
              <div className="dwb-app-head">
                <span className="dwb-app-name" title={app.name}>{app.name}</span>
                <span className="dwb-app-dir" title={app.dir}>{app.dir}</span>
              </div>
              <div className="dwb-app-meta">
                {app.frameworks.length > 0 ? app.frameworks.join(' · ') : app.manager}
                {app.port ? ` · 端口 ${app.port}` : ''}
              </div>
              <div className="dwb-chips">
                {Object.keys(app.scripts).length === 0 ? (
                  <span className="dwb-muted">无脚本</span>
                ) : (
                  Object.keys(app.scripts)
                    .slice(0, 8)
                    .map((s) => (
                      <span key={s} className="dwb-chip mono">{s}</span>
                    ))
                )}
              </div>
            </div>
          ))}

          {profile.missing.length > 0 && (
            <div className="dwb-missing">缺失:{profile.missing.join(' · ')}</div>
          )}
          {profile.env_keys.length > 0 && (
            <div className="dwb-muted">
              环境变量(仅键名):{profile.env_keys.slice(0, 8).join(', ')}
              {profile.env_keys.length > 8 ? ` …共 ${profile.env_keys.length} 项` : ''}
            </div>
          )}
        </>
      )}
    </div>
  );
}
