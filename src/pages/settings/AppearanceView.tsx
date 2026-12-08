//! 设置 · 外观 —— 字体大小缩放 + 预制主题切换 + 首页提示语。
//! 字体大小只缩放字号 token(-font-*),不改布局间距;主题切换通过 data-theme 覆盖 CSS 变量。

import { useEffect, useState } from 'react';
import { applyUiScale, loadUiScale, UI_SCALE_DEFAULT, UI_SCALE_MAX, UI_SCALE_MIN } from '../../lib/uiScale';
import {
  applyContentWidth,
  loadContentWidth,
  CONTENT_W_DEFAULT,
  CONTENT_W_MAX,
  CONTENT_W_MIN,
  CONTENT_W_STEP,
} from '../../lib/contentWidth';
import { useThemeStore, THEMES, type ThemeKey } from '../../stores/theme';
import { IconCheck } from '../../components/icons';
import * as ipc from '../../lib/ipc';
import IslandPinsCard from './IslandPinsCard';

/** 预设档位(百分比)。 */
const PRESETS: { pct: number; label: string }[] = [
  { pct: 90, label: '小' },
  { pct: 100, label: '标准' },
  { pct: 110, label: '大' },
  { pct: 120, label: '特大' },
];

/** 正文列宽预设(px)。 */
const WIDTH_PRESETS: { w: number; label: string }[] = [
  { w: 620, label: '窄' },
  { w: 720, label: '标准' },
  { w: 820, label: '宽' },
  { w: 960, label: '超宽' },
];

export function AppearanceView() {
  const [pct, setPct] = useState(() => Math.round(loadUiScale() * 100));
  const [contentW, setContentW] = useState(() => loadContentWidth());
  const theme = useThemeStore((s) => s.theme);
  const applyTheme = useThemeStore((s) => s.applyTheme);

  // 首页提示语:留空 = 使用默认「Question For Truth」
  const [homePrompt, setHomePrompt] = useState('');
  const [promptSaved, setPromptSaved] = useState(false);

  useEffect(() => {
    ipc
      .getSettings()
      .then((s) => setHomePrompt(s.home_prompt ?? ''))
      .catch(() => {});
  }, []);

  const onChange = (next: number) => {
    const applied = Math.round(applyUiScale(next / 100) * 100);
    setPct(applied);
  };

  /** 正文宽度:正文列与输入卡共用 --content-w,实时生效并持久化。 */
  const onChangeWidth = (next: number) => {
    setContentW(applyContentWidth(next));
  };

  const onPickTheme = (t: ThemeKey) => {
    applyTheme(t);
  };

  const onSaveHomePrompt = async () => {
    const settings = await ipc.getSettings();
    await ipc.saveSettings({ ...settings, home_prompt: homePrompt.trim() || null });
    setPromptSaved(true);
    setTimeout(() => setPromptSaved(false), 2000);
  };

  const onResetHomePrompt = async () => {
    setHomePrompt('');
    const settings = await ipc.getSettings();
    await ipc.saveSettings({ ...settings, home_prompt: null });
    setPromptSaved(true);
    setTimeout(() => setPromptSaved(false), 2000);
  };

  // ---------- 需求决策默认模式(全局) ----------
  const [decisionMode, setDecisionMode] = useState<'smart' | 'auto'>('smart');
  const [decisionMsg, setDecisionMsg] = useState('');
  useEffect(() => {
    ipc
      .decisionGetPolicy()
      .then((p) => setDecisionMode(p.global === 'auto' ? 'auto' : 'smart'))
      .catch(() => {});
  }, []);
  const onPickDecisionMode = async (mode: 'smart' | 'auto') => {
    setDecisionMsg('');
    try {
      await ipc.decisionSetPolicy(mode);
      setDecisionMode(mode);
      setDecisionMsg('已保存,对下一次生成生效');
    } catch (e) {
      setDecisionMsg(`保存失败:${e instanceof Error ? e.message : String(e)}`);
    }
  };

  return (
    <>
      <h2>字体大小</h2>
      <p className="set-desc">
        等比缩放整个界面的字号、间距与圆角,不会出现「字大框小」或错位;即时生效并自动记住。
      </p>

      <div className="set-card">
        <div className="set-card-h">
          字号缩放
          <span className="st">{pct}%</span>
        </div>
        <div className="set-card-b">
          <div className="set-actions" style={{ flexWrap: 'wrap' }}>
            {PRESETS.map((p) => (
              <button
                key={p.pct}
                className={`btn btn-xs${pct === p.pct ? ' btn-primary' : ''}`}
                onClick={() => onChange(p.pct)}
              >
                {p.label} · {p.pct}%
              </button>
            ))}
            <span className="sp" />
            <button
              className="btn btn-xs"
              disabled={pct === Math.round(UI_SCALE_DEFAULT * 100)}
              onClick={() => onChange(Math.round(UI_SCALE_DEFAULT * 100))}
            >
              恢复默认
            </button>
          </div>

          <div className="set-row" style={{ marginTop: 'var(--space-3)' }}>
            <label className="lbl">自定义</label>
            <input
              type="range"
              min={Math.round(UI_SCALE_MIN * 100)}
              max={Math.round(UI_SCALE_MAX * 100)}
              step={5}
              value={pct}
              onChange={(e) => onChange(Number(e.target.value))}
              style={{ flex: 1, maxWidth: 320 }}
            />
            <span className="set-hint">
              {Math.round(UI_SCALE_MIN * 100)}% – {Math.round(UI_SCALE_MAX * 100)}%
            </span>
          </div>

          <div className="set-hint" style={{ marginTop: 'var(--space-3)' }}>
            预览:这是正文的显示效果,模型回复与工具结果都按此字号呈现。
          </div>
          <div
            style={{
              marginTop: 'var(--space-2)',
              padding: 'var(--space-3)',
              border: '1px solid var(--border)',
              borderRadius: 'var(--radius-s)',
              fontSize: 'var(--font-body)',
              lineHeight: 1.7,
            }}
          >
            正文示例 · myAgent 会在这里输出回答。字号随上方设置实时变化。
            <div className="set-hint" style={{ marginTop: 'var(--space-1)' }}>
              次要说明文字示例(--font-caption)
            </div>
          </div>
        </div>
      </div>

      <h2 style={{ marginTop: 'var(--space-6)' }}>正文宽度</h2>
      <p className="set-desc">
        会话页正文列与底部输入框始终等宽同轴;这里调整这一列的宽度,窗口较窄时自动收缩,不会溢出。
      </p>

      <div className="set-card">
        <div className="set-card-h">
          正文 / 输入框宽度
          <span className="st">{contentW}px</span>
        </div>
        <div className="set-card-b">
          <div className="set-actions" style={{ flexWrap: 'wrap' }}>
            {WIDTH_PRESETS.map((p) => (
              <button
                key={p.w}
                className={`btn btn-xs${contentW === p.w ? ' btn-primary' : ''}`}
                onClick={() => onChangeWidth(p.w)}
              >
                {p.label} · {p.w}px
              </button>
            ))}
            <span className="sp" />
            <button
              className="btn btn-xs"
              disabled={contentW === CONTENT_W_DEFAULT}
              onClick={() => onChangeWidth(CONTENT_W_DEFAULT)}
            >
              恢复默认
            </button>
          </div>

          <div className="set-row" style={{ marginTop: 'var(--space-3)' }}>
            <label className="lbl">自定义</label>
            <input
              type="range"
              min={CONTENT_W_MIN}
              max={CONTENT_W_MAX}
              step={CONTENT_W_STEP}
              value={contentW}
              onChange={(e) => onChangeWidth(Number(e.target.value))}
              style={{ flex: 1, maxWidth: 320 }}
            />
            <span className="set-hint">
              {CONTENT_W_MIN} – {CONTENT_W_MAX}px
            </span>
          </div>

          <div className="set-hint" style={{ marginTop: 'var(--space-3)' }}>
            宽度会再随「字号缩放」等比放大;正文与输入框共用同一宽度,始终对齐。
          </div>
        </div>
      </div>

      <h2 style={{ marginTop: 'var(--space-6)' }}>主题</h2>
      <p className="set-desc">
        预制 {THEMES.length} 套主题,一键切换界面配色。只改变背景与文字颜色,不影响按钮、输入框的尺寸与排版。
      </p>

      <div className="set-card">
        <div className="set-card-h">配色方案</div>
        <div className="set-card-b">
          <div className="set-actions" style={{ flexWrap: 'wrap', gap: 'var(--space-3)' }}>
            {THEMES.map((t) => {
              const active = theme === t.key;
              return (
                <button
                  key={t.key}
                  onClick={() => onPickTheme(t.key)}
                  style={{
                    display: 'flex',
                    flexDirection: 'column',
                    alignItems: 'center',
                    gap: 'var(--space-1)',
                    padding: 'var(--space-2)',
                    border: active ? '2px solid var(--brand)' : '1px solid var(--border)',
                    borderRadius: 'var(--radius-m)',
                    background: 'var(--bg-surface)',
                    cursor: 'pointer',
                    transition: 'border-color .15s',
                    minWidth: 72,
                  }}
                >
                  <span
                    style={{
                      width: 40,
                      height: 40,
                      borderRadius: 'var(--radius-s)',
                      background: t.swatch,
                      border: '1px solid var(--border-strong)',
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'center',
                      color: active ? 'var(--brand)' : 'transparent',
                      fontSize: 'var(--font-h1)',
                      transition: 'color .15s',
                    }}
                  >
                    {active && <IconCheck size={18} />}
                  </span>
                  <span
                    style={{
                      fontSize: 'var(--font-micro)',
                      color: active ? 'var(--brand-deep)' : 'var(--text-2)',
                      fontWeight: active ? 600 : 400,
                    }}
                  >
                    {t.label}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      </div>

      <h2 style={{ marginTop: 'var(--space-6)' }}>首页</h2>
      <p className="set-desc">自定义首页中央的品牌提示语,保存后首页立即生效,无需重启。</p>

      <div className="set-card">
        <div className="set-card-h">首页提示语</div>
        <div className="set-card-b">
          <div className="set-row">
            <label className="lbl">提示语</label>
            <input
              type="text"
              value={homePrompt}
              onChange={(e) => setHomePrompt(e.target.value)}
              placeholder="留空则使用默认:Question For Truth"
              style={{ flex: 1, maxWidth: 420 }}
            />
            <button className="btn btn-xs" onClick={onSaveHomePrompt}>
              保存
            </button>
            <button className="btn btn-xs" onClick={onResetHomePrompt} disabled={!homePrompt}>
              恢复默认
            </button>
            {promptSaved && (
              <span className="set-hint" style={{ color: 'var(--brand)' }}>
                已保存
              </span>
            )}
          </div>
          <div className="set-hint" style={{ marginTop: 'var(--space-2)' }}>
            仅影响首页文案,不改变系统提示词,也不影响关于页。
          </div>
        </div>
      </div>

      <h2 style={{ marginTop: 'var(--space-6)' }}>状态岛</h2>
      <p className="set-desc">
        桌面状态岛的快捷磁贴:这里维护会话 / 网址 / 路径;文件也可直接拖到状态岛的「快捷」浮层。
        状态岛可从系统托盘关闭或开启。
      </p>
      <IslandPinsCard />

      <h2 style={{ marginTop: 'var(--space-6)' }}>需求决策</h2>
      <p className="set-desc">
        任务开始前或执行中遇到会明显改变交付方向的选择时,可在会话底部合并展示 1—3 个问题。
        这里设置全局默认;决策卡里的「由模型决定」只跳过当前这一次询问。
      </p>

      <div className="set-card">
        <div className="set-card-h">默认询问方式</div>
        <div className="set-card-b">
          <div className="set-actions" style={{ flexWrap: 'wrap' }}>
            <button
              className={`btn btn-xs${decisionMode === 'smart' ? ' btn-primary' : ''}`}
              onClick={() => void onPickDecisionMode('smart')}
            >
              智能询问
            </button>
            <button
              className={`btn btn-xs${decisionMode === 'auto' ? ' btn-primary' : ''}`}
              onClick={() => void onPickDecisionMode('auto')}
            >
              自动决策
            </button>
            {decisionMsg && <span className="set-hint">{decisionMsg}</span>}
          </div>
          <div className="set-hint" style={{ marginTop: 'var(--space-2)' }}>
            自动决策下模型自行选择方案并说明假设,不再弹出决策卡;
            需求决策不构成工具授权,写文件、执行命令等仍按原有审批策略处理。
          </div>
        </div>
      </div>
    </>
  );
}
