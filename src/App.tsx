import { HashRouter, Routes, Route, Navigate, useNavigate, useParams, useLocation } from 'react-router-dom';
import { lazy, Suspense, useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { listen } from '@tauri-apps/api/event';
import Titlebar from './components/Titlebar';
import Sidebar from './components/sidebar/Sidebar';
import DataDirSetupDialog from './components/DataDirSetupDialog';
import OnboardingDialog from './components/OnboardingDialog';
import * as ipc from './lib/ipc';
import McpApprovalDialog from './components/McpApprovalDialog';
import { ConfirmHost } from './components/confirmService';
import TrayMenu from './components/TrayMenu';
import { getBootstrapState } from './lib/ipc/mcp';
import { ErrorBoundary } from './components/ErrorBoundary';
import PopoutApp from './components/popout/PopoutApp';
import { useSessionsStore } from './stores/sessions';
import { useProvidersStore } from './stores/providers';
import { useUiStore } from './stores/ui';
import { initTheme } from './lib/theme';
import { sessionPath } from './lib/workbench';
import './styles/base.css';
import './styles/dialog.css';
import './styles/home.css';
import './styles/chat.css';
import './styles/phase.css';
import './styles/tools.css';
import './styles/memory.css';
import './styles/memory-center.css';
import './styles/memory-preview.css';
import './styles/memory-graph.css';
import './styles/settings.css';
import './styles/workbench.css';
import './styles/docwin.css';
import './styles/dropdown.css';
import './styles/select.css';
import './styles/workspace.css';
import './styles/version.css';
import './styles/templates.css';
import './styles/ui.css';
import 'katex/dist/katex.min.css';

// PERF-4:页面按路由懒加载,首屏只加载布局与当前页,避免 8 MB+ 单包一次性解析。
const HomePage = lazy(() => import('./pages/HomePage'));
const ChatPage = lazy(() => import('./pages/ChatPage'));
const MemoryPage = lazy(() => import('./pages/MemoryPage'));
const NotesPage = lazy(() => import('./pages/NotesPage'));
const AttachmentsPage = lazy(() => import('./pages/AttachmentsPage'));
const ArchivePage = lazy(() => import('./pages/ArchivePage'));
const SettingsPage = lazy(() => import('./pages/SettingsPage'));
// N1:跨会话任务总览(懒加载,进入前不增加首屏)
const TasksPage = lazy(() => import('./pages/TasksPage'));
// 工作区:主窗口内 1–6 分栏(会话 / 文件阅读器混排)
const WorkspacePage = lazy(() => import('./pages/WorkspacePage'));
// 桌面状态岛(S5):920×44 横条独立窗口,懒加载避免进入主包
const IslandApp = lazy(() => import('./components/island/IslandApp'));
const IslandPopup = lazy(() => import('./components/island/IslandPopup'));

/** 首页门:工作台页已并入会话页,首页永远是 HomePage。 */
function HomeGate() {
  return <HomePage />;
}

/** 会话门(P3-1 路由收敛):仅做存在性校验;模式不再决定路由,单一会话页承载两种形态。 */
function SessionGate() {
  const { id } = useParams<{ id: string }>();
  const sessions = useSessionsStore((s) => s.sessions);
  const archived = useSessionsStore((s) => s.archived);
  const loaded = useSessionsStore((s) => s.loaded);
  if (!id) return <Navigate to="/" replace />;
  // 已归档会话仍可通过链接/已归档分组打开,不能视为「不存在」
  const session = sessions.find((s) => s.id === id) ?? archived.find((s) => s.id === id);
  // 会话不存在且列表已加载完成(如删除后从历史栈返回):回首页,避免落在空白会话页
  if (!session && loaded) return <Navigate to="/" replace />;
  return <ChatPage />;
}

/** 数据目录引导门:未配置数据目录且非开发构建时,强制先选目录才能使用。 */
function DataDirGate() {
  const [need, setNeed] = useState(false);
  useEffect(() => {
    ipc
      .getDataDir()
      .then((i) => setNeed(!i.configured && !i.is_dev))
      .catch(() => {});
  }, []);
  if (!need) return null;
  return <DataDirSetupDialog onDone={() => setNeed(false)} />;
}

/** 首次启动向导门:未完成首次引导时显示底层 Prompt 确认向导。 */
function OnboardingGate() {
  const [need, setNeed] = useState(false);
  useEffect(() => {
    ipc
      .getSettings()
      .then((s) => setNeed(!s.first_run_completed))
      .catch(() => {});
  }, []);
  if (!need) return null;
  return <OnboardingDialog onDone={() => setNeed(false)} />;
}

/** 主窗口内容:监听「跳转会话」/「打开设置页」事件并导航。 */
function MainApp() {
  const nav = useNavigate();
  const loc = useLocation();
  /** 主面板切换动画的分组键:一级路由变化才换场(会话之间切换不重播动画) */
  const viewKey = loc.pathname.split('/')[1] || 'home';
  useEffect(() => {
    const unlistenSession = listen<{ sessionId: string }>('navigate-to-session', (e) => {
      // 先刷新会话列表:目标会话可能由其它窗口刚创建,否则模式门会因「本地不存在」而回首页
      void useSessionsStore
        .getState()
        .refresh()
        .catch(() => {})
        .finally(() => nav(sessionPath(e.payload.sessionId)));
    });
    const unlistenSettings = listen<{ tab?: string }>('navigate-to-settings', (e) => {
      void nav(e.payload.tab ? `/settings?tab=${e.payload.tab}` : '/settings');
    });

    // 外部编辑器改 memory.md frontmatter 的 conversation → 后端同步 sessions.title 后广播此事件
    const unlistenRenamed = listen('session_renamed', () => {
      void useSessionsStore.getState().refresh();
    });
    // P1-4 / B9:后端 Ctrl+Alt+Space 唤起主窗口后广播此事件,前端打开搜索/命令面板
    const unlistenPalette = listen('open-command-palette', () => {
      useUiStore.getState().setSearchPaletteOpen(true);
    });
    return () => {
      void unlistenSession.then((f) => f());
      void unlistenSettings.then((f) => f());
      void unlistenRenamed.then((f) => f());
      void unlistenPalette.then((f) => f());
    };
  }, [nav]);

  /** 全局 Esc:关闭最上层可关闭浮层(等价于点遮罩,避免所有弹窗都各写一遍) */
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      const layers = document.querySelectorAll<HTMLElement>('.dialog-mask, .draw-lightbox, .att-lightbox');
      layers[layers.length - 1]?.click();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  /** 启动时挂载 data-theme(从 localStorage 读取的初始主题),保证首屏即应用主题色。 */
  useEffect(() => {
    initTheme();
  }, []);

  return (
    <div className="window">
      <Titlebar />
      <div className="body">
        <Sidebar />
        <div className="main">
          <Suspense fallback={null}>
            <div className="main-view" key={viewKey}>
              <Routes>
                <Route path="/" element={<HomeGate />} />
                <Route path="/chat/:id" element={<SessionGate />} />
                {/* 工作区:单/多会话与文件阅读器统一在同一页分栏 */}
                <Route path="/workspace" element={<WorkspacePage />} />
                {/* 工作台页已并入会话页,/work 路由不再注册;旧 /work/:id 链接直接由通配回首页 */}
                <Route path="/memory" element={<MemoryPage />} />
                {/* 知识库独立入口(侧栏「知识库」);旧 /notes 深链保留(?id= 直接定位笔记) */}
                <Route path="/knowledge" element={<NotesPage />} />
                <Route path="/notes" element={<NotesPage />} />
                <Route path="/attachments" element={<AttachmentsPage />} />
                <Route path="/tasks" element={<TasksPage />} />
                <Route path="/archive" element={<ArchivePage />} />
                <Route path="/settings" element={<SettingsPage />} />
                <Route path="*" element={<Navigate to="/" replace />} />
              </Routes>
            </div>
          </Suspense>
        </div>
      </div>
    </div>
  );
}

/** 首启预热提示:后端自启 MCP 组件期间(首次安装 npx 拉包)右下角显示初始化状态,完成即消失。
 *  渐变式缩放:出现时 scale(0.92)+opacity(0) 渐入;消失时先渐出再卸载,避免瞬切。 */
function BootstrapHint() {
  const [show, setShow] = useState(false);
  const [hiding, setHiding] = useState(false);
  useEffect(() => {
    let disposed = false;
    let delayTimer = 0;
    let safetyTimer = 0;
    let unDone: (() => void) | undefined;
    getBootstrapState()
      .then((s) => {
        if (disposed || s !== 1) return;
        // 3 秒内完成的初始化不打扰(热缓存启动避免闪现);兜底 10 分钟自动消失
        delayTimer = window.setTimeout(() => {
          if (disposed) return;
          setShow(true);
          safetyTimer = window.setTimeout(() => {
            setHiding(true);
            window.setTimeout(() => setShow(false), 300);
          }, 600_000);
        }, 3000);
      })
      .catch(() => {});
    void listen('bootstrap_done', () => {
      window.clearTimeout(delayTimer);
      window.clearTimeout(safetyTimer);
      // 先播渐出动画(300ms),再卸载元素
      setHiding(true);
      window.setTimeout(() => setShow(false), 300);
    }).then((f) => {
      unDone = f;
    });
    return () => {
      disposed = true;
      window.clearTimeout(delayTimer);
      window.clearTimeout(safetyTimer);
      unDone?.();
    };
  }, []);
  if (!show) return null;
  return (
    <div className={`boot-hint${hiding ? ' hiding' : ''}`} role="status">
      <span className="boot-spinner" aria-hidden="true" />
      正在初始化组件…
    </div>
  );
}

export default function App() {
  const refreshSessions = useSessionsStore((s) => s.refresh);
  const loadProviders = useProvidersStore((s) => s.load);
  // 非 Tauri 环境(纯浏览器/测试)没有 __TAURI_INTERNALS__,守卫避免 getCurrentWindow 崩溃。
  const label =
    typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
      ? getCurrentWindow().label
      : 'main';

  useEffect(() => {
    // 托盘菜单 / 状态岛只需要自身样式,不做会话/Provider 初始化
    if (label === 'tray-menu' || label === 'island') return;
    // 主窗口启动时清掉遗留空会话(5 分钟宽限,避免误删刚创建还没发消息的会话)
    // 主窗冷启动:给根节点加 boot-anim 类,触发渐变式缩放渐入(400ms),动画结束即移除
    if (label === 'main') {
      document.documentElement.classList.add('boot-anim');
      window.setTimeout(() => document.documentElement.classList.remove('boot-anim'), 500);
    }
    // 应用名称固定为 myAgent;显式同步原生标题栏,避免任务栏/Alt-Tab 显示 dev server 地址
    // 文档窗/多会话窗用各自的原生标题,不能被主窗名称覆盖
    if (label === 'main') {
      document.title = 'myAgent';
      if ('__TAURI_INTERNALS__' in window) {
        void getCurrentWindow().setTitle('myAgent');
      }
    }

    // 主窗口启动时清掉遗留空会话(5 分钟宽限,避免误删刚创建还没发消息的会话)
    // M4 修复:启动时不自动 prune,改为 Titlebar 手动触发,避免误删正在 prep 的会话草稿
    void refreshSessions();
    // 启动即加载 Provider 模板与 Key 状态:漏掉这步会让全部模型选择器显示「未配置」
    void loadProviders();

    // 外部工具(脚本/编辑器)直接改库后,切回窗口时补一次轻量刷新:
    // WebView2 不响应 F5 重载,只靠挂载加载会让侧栏长期显示已不存在的会话
    let lastSync = Date.now();
    const onFocus = () => {
      if (document.visibilityState !== 'visible') return;
      if (Date.now() - lastSync < 3000) return;
      lastSync = Date.now();
      void refreshSessions();
    };
    window.addEventListener('focus', onFocus);

    // H-1:保存/删除 Key、增删模板、拉取模型、改单模型配置后,
    // 后端广播 providers_changed,前端同步刷新全局 store。
    let unlisten: (() => void) | undefined;
    void listen('providers_changed', async () => {
      await useProvidersStore.getState().load();
      await useProvidersStore.getState().loadModelConfig();
    }).then((un) => {
      unlisten = un;
    });
    return () => {
      window.removeEventListener('focus', onFocus);
      unlisten?.();
    };
  }, [refreshSessions, loadProviders, label]);

  // 托盘右键菜单是独立的透明小窗:不进入主界面/引导门
  if (label === 'tray-menu') {
    return (
      <ErrorBoundary>
        <TrayMenu />
      </ErrorBoundary>
    );
  }

  // 桌面状态岛(S5):横条窗口只渲染横条,三个面板是独立的浮窗
  if (label === 'island') {
    return (
      <ErrorBoundary>
        <Suspense fallback={null}>
          <IslandApp />
        </Suspense>
      </ErrorBoundary>
    );
  }

  // 状态岛浮窗(中转 / 快捷 / 待办):独立透明小窗,内容按事件切换
  if (label === 'island-popup') {
    return (
      <ErrorBoundary>
        <Suspense fallback={null}>
          <IslandPopup />
        </Suspense>
      </ErrorBoundary>
    );
  }

  return (
    <HashRouter>
      <DataDirGate />
      <OnboardingGate />
      {/* 启动提示只属于主窗口:小窗晚于 bootstrap 创建,收不到 bootstrap_done,会永久卡住 */}
      {label !== 'popout' && <BootstrapHint />}
      <ErrorBoundary>{label === 'popout' ? <PopoutApp /> : <MainApp />}</ErrorBoundary>
      <McpApprovalDialog />
      <ConfirmHost />
    </HashRouter>
  );
}
