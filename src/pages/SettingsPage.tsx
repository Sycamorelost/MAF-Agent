import { useEffect, useState, type ReactElement } from 'react';
import { useSearchParams } from 'react-router-dom';
import { getVersion } from '@tauri-apps/api/app';

import { IconChevronRight } from '../components/icons';
import { NAV } from './settings/constants';
import { useUsageData } from './settings/useUsageData';
import { useProviderAdmin } from './settings/useProviderAdmin';
import { useGeneralSettings } from './settings/useGeneralSettings';
import { UsageView } from './settings/UsageView';
import { ProvidersView } from './settings/ProvidersView';
import { MemoryView } from './settings/MemoryView';
import { SearchView } from './settings/SearchView';
import { MediaView } from './settings/MediaView';
import { StorageView } from './settings/StorageView';
import { AboutView } from './settings/AboutView';
import { NavMenuView } from './settings/NavMenuView';
import { AppearanceView } from './settings/AppearanceView';
import { McpView } from './settings/McpView';
import { AgentsView } from './settings/AgentsView';
import { SubagentRegistryView } from './settings/SubagentRegistryView';
import { SkillsView } from './settings/SkillsView';
import { AutomationCard } from './settings/AutomationCard';
import { WritingView } from './settings/WritingView';
import { NotesView } from './settings/NotesView';
import { DiagnosticsView } from './settings/DiagnosticsView';
import { TestCoverageView } from './settings/TestCoverageView';

export default function SettingsPage() {
  const [searchParams] = useSearchParams();
  const initialNav = searchParams.get('tab') ?? 'providers';
  const [nav, setNav] = useState(initialNav);
  // 关于页版本号:运行期读 tauri.conf.json(单一事实源,避免多处硬编码漂移)
  const [appVersion, setAppVersion] = useState('');
  useEffect(() => {
    getVersion()
      .then(setAppVersion)
      .catch(() => setAppVersion(''));
  }, []);

  // 已在设置页时,再次点击「设置」通过 query 切分区
  useEffect(() => {
    const tab = searchParams.get('tab');
    if (tab) setNav(tab);
  }, [searchParams]);

  // 左栏分组折叠:默认只展开当前项所在组,其余收起,消除多组同时展开的冗余。
  // 只在本次停留期间记住手动展开/收起(不落盘):每次重新进入设置页都回到"只开当前组"的干净状态。
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const activeGrp = NAV.find((g) => g.items.some((it) => it.id === nav))?.grp;
  // 激活项所在组恒展开;其余组未手动展开即视为折叠。
  const isGrpCollapsed = (grp: string) => grp !== activeGrp && !expanded[grp];
  const toggleGrp = (grp: string) => {
    if (grp === activeGrp) return; // 激活项所在组恒展开,点击不改状态
    setExpanded((prev) => ({ ...prev, [grp]: !prev[grp] }));
  };

  const {
    templates,
    storedIds,
    keyInputs,
    setKeyInputs,
    savingKey,
    rotation,
    slotKeys,
    savingTpl,
    tplMsg,
    addingTpl,
    setAddingTpl,
    newTpl,
    setNewTpl,
    modelConfig,
    cards,
    configMsg,
    fetching,
    fetchMsg,
    keyedTemplates,
    onSaveKey,
    onPatchSlot,
    onDeleteSlot,
    onPatchRotation,
    onClearKey,
    reloadCards,
    onFetchModels,
    onPatchOverride,
    onEditTemplate,
    onSetModels,
    onAddTemplate,
    onDeleteTemplate,
    onRestoreBuiltins,
  } = useProviderAdmin();

  const {
    settings,
    savingSettings,
    settingsSaved,
    dataDir,
    dirMsg,
    dirBusy,
    dirRestarting,
    searchCfg,
    searchDraft,
    savingSearch,
    searchTestStatus,
    searchTesting,
    engineLabel,
    engineReady,
    mcpServerNames,
    hiddenNav,
    navOrder,
    onSaveSettings,
    onChangeDataDir,
    onOpenDataDir,
    onSaveSearch,
    onTestSearch,
    patchSearchDraft,
    patchSettings,
    saveSettingsPatch,
    toggleNavItem,
    reorderNavItem,
    toggleMinimizeToTray,
  } = useGeneralSettings();

  const providersView = (
    <ProvidersView
      templates={templates}
      storedIds={storedIds}
      keyInputs={keyInputs}
      onKeyInput={(id, v) => setKeyInputs((m) => ({ ...m, [id]: v }))}
      savingKey={savingKey}
      modelConfig={modelConfig}
      cards={cards}
      configMsg={configMsg}
      tplMsg={tplMsg}
      fetching={fetching}
      fetchMsg={fetchMsg}
      savingTpl={savingTpl}
      rotation={rotation}
      slotKeys={slotKeys}
      addingTpl={addingTpl}
      onAddingTplChange={setAddingTpl}
      newTpl={newTpl}
      onNewTplChange={setNewTpl}
      onRestoreBuiltins={onRestoreBuiltins}
      onClearKey={onClearKey}
      onPatchOverride={onPatchOverride}
      onFetchModels={onFetchModels}
      onEditTemplate={onEditTemplate}
      onSetModels={onSetModels}
      onDeleteTemplate={onDeleteTemplate}
      onSaveKey={onSaveKey}
      onPatchSlot={onPatchSlot}
      onDeleteSlot={onDeleteSlot}
      onPatchRotation={onPatchRotation}
      reloadCards={reloadCards}
      onAddTemplate={onAddTemplate}
    />
  );

  const memoryView = (
    <MemoryView
      settings={settings}
      keyedTemplates={keyedTemplates}
      settingsSaved={settingsSaved}
      savingSettings={savingSettings}
      onPatchSettings={patchSettings}
      onSaveSettings={onSaveSettings}
    />
  );

  const searchView = (
    <SearchView
      searchCfg={searchCfg}
      searchDraft={searchDraft}
      engineLabel={engineLabel}
      engineReady={engineReady}
      savingSearch={savingSearch}
      searchTestStatus={searchTestStatus}
      searchTesting={searchTesting}
      mcpServerNames={mcpServerNames}
      onDraftChange={patchSearchDraft}
      onSaveSearch={onSaveSearch}
      onTestSearch={onTestSearch}
    />
  );

  const mediaView = (
    <MediaView
      settings={settings}
      keyedTemplates={keyedTemplates}
      settingsSaved={settingsSaved}
      savingSettings={savingSettings}
      onPatchSettings={patchSettings}
      onSaveSettings={onSaveSettings}
    />
  );

  const storageView = (
    <StorageView
      dataDir={dataDir}
      dirMsg={dirMsg}
      dirBusy={dirBusy}
      dirRestarting={dirRestarting}
      onChangeDataDir={onChangeDataDir}
      onOpenDataDir={onOpenDataDir}
      settings={settings}
      onSaveAttachmentSettings={saveSettingsPatch}
    />
  );

  const aboutView = <AboutView appVersion={appVersion} />;

  const navmenuView = (
    <NavMenuView
      hiddenNav={hiddenNav}
      navOrder={navOrder}
      minimizeToTray={settings?.minimize_to_tray ?? false}
      onToggleNavItem={toggleNavItem}
      onReorderNavItem={reorderNavItem}
      onToggleMinimizeToTray={toggleMinimizeToTray}
    />
  );

  // ---- 用量统计(视图与数据源见 settings/UsageView.tsx)----

  const usageData = useUsageData(nav === 'usage');
  const usageView = <UsageView data={usageData} />;
  const viewByNav: Record<string, ReactElement> = {
    providers: providersView,
    memory: memoryView,
    search: searchView,
    media: mediaView,
    automation: <AutomationCard />,
    appearance: <AppearanceView />,
    navmenu: navmenuView,
    usage: usageView,
    storage: storageView,
    mcp: <McpView />,
    skills: <SkillsView />,
    agents: <AgentsView />,
    subagents: <SubagentRegistryView />,
    writing: <WritingView />,
    notes: <NotesView />,
    diagnostics: <DiagnosticsView />,
    testcov: <TestCoverageView />,
    about: aboutView,
  };

  return (
    <div className="pg pg-settings">
      {/* 左:设置分区导航(常驻列,随窗口缩放);分组可折叠,默认只展开当前项所在组 */}
      <nav className="set-nav">
        {NAV.map((g) => {
          const isCollapsed = isGrpCollapsed(g.grp);
          return (
            <div key={g.grp} className={`grp-wrap${isCollapsed ? ' collapsed' : ''}`}>
              <button
                type="button"
                className="grp"
                aria-expanded={!isCollapsed}
                onClick={() => toggleGrp(g.grp)}
              >
                <IconChevronRight className={`chev${isCollapsed ? '' : ' down'}`} size={12} />
                {g.grp}
              </button>
              {/* 始终渲染:折叠靠 grid 0fr 过渡做动画;窄屏(横向布局)靠 CSS 强制展开 */}
              <div className="grp-items">
                <div className="grp-items-inner">
                  {g.items.map((it) => {
                    const Icon = it.icon;
                    return (
                      <div
                        key={it.id}
                        className={`it${nav === it.id ? ' on' : ''}`}
                        onClick={() => setNav(it.id)}
                      >
                        <Icon size={15} />
                        {it.label}
                      </div>
                    );
                  })}
                </div>
              </div>
            </div>
          );
        })}
      </nav>

      {/* 右:分区内容;切换分区时复用主面板抽屉动画 */}
      <div className="set-content">
        <div className="set-view" key={nav}>
          {viewByNav[nav]}
        </div>
      </div>
    </div>
  );
}
