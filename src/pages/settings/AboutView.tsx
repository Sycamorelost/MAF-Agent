//! 设置 · 关于视图(版本、更新摘要、开源许可与使用条款)。

import { useEffect, useState } from 'react';

import logoUrl from '../../assets/logo.png';
import { getFailureCounts } from '../../lib/ipc/diagnostics';
import { CN_NUM } from './constants';

export interface AboutViewProps {
  appVersion: string;
}

interface TermItem {
  text: string;
  bullets?: string[];
}

interface Term {
  no: number;
  name: string;
  items: TermItem[];
}

export function AboutView({ appVersion }: AboutViewProps) {
  const [failures, setFailures] = useState(0);
  // 条款是静态长文本,放 public/legal/terms.json 由运行时读取:不占首屏 JS 预算,改文案无需重新打包
  const [terms, setTerms] = useState<Term[] | null>(null);
  useEffect(() => {
    getFailureCounts()
      .then((c) => setFailures(c.emit + c.event_log + c.audit))
      .catch(() => setFailures(0));
  }, []);
  useEffect(() => {
    let alive = true;
    fetch('legal/terms.json')
      .then((r) => (r.ok ? (r.json() as Promise<Term[]>) : Promise.reject(new Error(String(r.status)))))
      .then((t) => alive && setTerms(t))
      .catch(() => alive && setTerms([]));
    return () => {
      alive = false;
    };
  }, []);

  return (
    <>
      <h2>关于</h2>

      {/* 产品标识区 */}
      <div className="set-card set-product">
        <img className="set-product-logo" src={logoUrl} alt="myAgent" />
        <div className="set-product-info">
          <div className="set-product-name">myAgent</div>
          <div className="set-product-ver">版本 {appVersion || '—'} · 桌面端 · Windows</div>
          <div className="set-product-tagline">
            本地优先的智能体框架,专为学习与调研打造。完全免费、无广告、无内购。
          </div>
          <div className="set-product-ver">MAF 旗下软件交流 QQ 群:1729082 · 开发者:梧桐吾桐及其团队</div>
          <div className="set-product-ver">
            凭据存储:API Key 与 MCP 请求头以 DPAPI(Windows)/ AES-GCM 加密保存,仅当前系统用户可读。
          </div>
          {failures > 0 && (
            <div className="set-product-ver">
              运行自检:累计 {failures} 次旁路写入或事件发送失败(已记入本机日志,不影响正常使用)。
            </div>
          )}
        </div>
      </div>

      {/* 更新内容:只保留最近一次发布摘要;版本沿用运行时单一事实源 */}
      <div className="set-card">
        <div className="set-card-h">本次更新{appVersion ? ` · v${appVersion}` : ''}</div>
        <div className="set-card-b">
          <p>
            <b>文学创作项目 `novel_project`：</b>
            在工作区维护 <code>.novel/project.json</code>（人物卡 / 关系 / 世界观 / 大纲 / 章节 / 伏笔 / 文风卡），
            <code>audit</code> 输出五类冲突表（未登记人物、伏笔未回收、时间倒序、禁用词、未登记大纲），
            <code>ngram</code> 做本地 Dice 相似度自查并导出 AI 生成声明。
          </p>
          <p>
            <b>文献检索 `paper_search`：</b>
            接 arXiv Atom / PubMed E-utilities / Semantic Scholar Graph 三个源，Crossref verify 返回
            Verified / Unverified / Failed 三态；15 分钟 TTL 缓存 + 500ms 限速，不伪造元数据。
          </p>
          <p>
            <b>未核验引用硬阻断：</b>
            证据条目新增 <code>verified</code> 字段，正文引用 <code>[n]</code>{' '}
            时若该条目未通过 verify → 错误级阻断，禁止在未核验时把引用当事实断言。
          </p>
          <p>
            <b>一致性与校验：</b>
            docChartAudit 校验 ```chart / ```echarts 围栏 JSON + 正文数字比对；公式引用双向校验；建模 / 写作 /
            科研评测 13 题（modeling 6 + writing 4 + science 3）；统计字段强制 2 项必备（样本量 / 效应量 /
            置信区间）。
          </p>
          <p>
            <b>质量与取舍：</b>
            拆分超限源文件统一体积预算；新增单实例（第二次启动唤起已有窗口后退出）；
            明确不建 LaTeX/PDF 双排版避免与 docx/OMML 管线重复。
          </p>
        </div>
      </div>

      {/* 开源引用与许可声明 */}
      <div className="set-card">
        <div className="set-card-h">开源引用与许可</div>
        <div className="set-card-b set-terms">
          <section className="set-term">
            <h3 className="set-term-h">myAgent 本项目 · Apache License 2.0</h3>
            <div className="set-term-body">
              <p>
                源码获取:
                <span className="mono">https://github.com/Sycamorelost/MAF-Agent</span>
              </p>
              <p>版权所有:Copyright 2026 梧桐吾桐及其团队。</p>
              <p>
                许可说明:本应用以 Apache License 2.0
                开源发布,允许使用、修改与再分发(含商业用途);分发时须保留仓库根目录 LICENSE 与 NOTICE
                中的版权与许可声明,并标明修改内容。
              </p>
            </div>
          </section>

          <section className="set-term">
            <h3 className="set-term-h">核心开源组件</h3>
            <div className="set-term-body">
              <p>
                <b>桌面与应用框架：</b>Tauri（Apache-2.0 OR MIT），含 tray-icon 与 single-instance；@tauri-apps/api(Apache-2.0 OR MIT);React、React DOM、React
                Router、Zustand、Virtua、xterm.js(终端)、dnd-kit(拖拽分屏)(MIT);TypeScript(Apache-2.0)、Vite(MIT)。
              </p>
              <p>
                <b>内容与可视化：</b>
                react-markdown、remark-gfm、remark-math、rehype-katex、KaTeX、Mermaid(MIT);ECharts、pdfjs-dist(Apache-2.0);highlight.js(BSD-3-Clause)。
              </p>
              <p>
                <b>本地数据与运行时：</b>SQLite(Public
                Domain)、rusqlite(MIT);tokio(MIT);reqwest、serde、futures、notify 等 Rust 组件的许可证以
                NOTICE 与各自 crate 元数据为准。
              </p>
              <p>
                <b>文档处理：</b>docx-rs、calamine、pdf-extract(MIT);image、rust_xlsxwriter(MIT OR
                Apache-2.0);rmcp(Apache-2.0)。
              </p>
              <p>
                感谢上述项目及其维护者、贡献者。完整分组声明见仓库根目录 NOTICE,许可证文本以各组件原项目为准。
              </p>
            </div>
          </section>

          <section className="set-term">
            <h3 className="set-term-h">Cherry Studio · AGPL-3.0(架构参考)</h3>
            <div className="set-term-body">
              <p>
                项目地址:<span className="mono">https://github.com/CherryHQ/cherry-studio</span>
              </p>
              <p>版权所有:Copyright (c) CherryHQ and contributors。</p>
              <p>
                引用范围:仅架构与交互理念参考(多服务商抽象、API Key
                管理与桌面助手布局);未复制源码、样式或资源,也未打包其依赖。
              </p>
              <p>
                许可说明:该项目以 GNU Affero General Public License v3.0
                发布;本应用与其不存在源码级衍生关系。如后续引入其源代码,合并作品须按 AGPL-3.0 分发。
              </p>
            </div>
          </section>

          <section className="set-term">
            <h3 className="set-term-h">MCP 官方参考服务器 · MIT(内置服务)</h3>
            <div className="set-term-body">
              <p>
                项目地址:<span className="mono">https://github.com/modelcontextprotocol/servers</span>
              </p>
              <p>版权所有:Copyright (c) Anthropic, PBC and contributors。</p>
              <p>
                引用范围:内置「项目文件」(server-filesystem)、「长期记忆」(server-memory)、「顺序思考」(server-sequential-thinking)服务;随应用启动经
                npx 拉起,不随安装包捆绑。
              </p>
            </div>
          </section>

          <section className="set-term">
            <h3 className="set-term-h">agent-search-mcp · Apache-2.0(联网搜索)</h3>
            <div className="set-term-body">
              <p>
                项目地址:<span className="mono">https://github.com/lennney/agent-search-mcp</span>
              </p>
              <p>版权所有:Copyright (c) lennney and contributors。</p>
              <p>
                引用范围:内置「联网搜索」默认服务,零 API Key 多引擎聚合检索;随应用启动经 npx
                拉起,不随安装包捆绑。
              </p>
            </div>
          </section>

          <section className="set-term">
            <h3 className="set-term-h">ppt-rs · Apache-2.0(演示文稿导出)</h3>
            <div className="set-term-body">
              <p>
                项目地址:<span className="mono">https://crates.io/crates/ppt-rs</span>
              </p>
              <p>版权所有:Copyright (c) ppt-rs contributors。</p>
              <p>
                引用范围:内置 <code>slides_export</code> 工具用它生成 <code>.pptx</code>{' '}
                文件;该库随安装包一同编译分发,许可文本见仓库根目录 NOTICE。
              </p>
            </div>
          </section>

          <p className="set-term-foot">
            OCR 调用 Windows 系统自带能力,不捆绑识别模型,可用语言取决于系统已安装的 OCR 语言包。 本应用以
            Apache License 2.0 开源发布,源码见
            <span className="mono">https://github.com/Sycamorelost/MAF-Agent</span>,
            许可证与第三方声明见仓库根目录 LICENSE / NOTICE。以上声明仅用于致谢与合规披露,不构成担保。
          </p>
        </div>
      </div>

      {/* 条款文档区 */}
      <div className="set-card">
        <div className="set-card-h">
          myAgent 使用条款
          <span className="st date">最近更新日期:2026 年 12 月 08 日</span>
        </div>
        <div className="set-card-b set-terms">
          {terms === null && <p className="set-term-body">正在加载条款…</p>}
          {terms?.length === 0 && <p className="set-term-body">条款内容未能加载,请重新打开本页。</p>}
          {terms?.map((t) => (
            <section key={t.no} className="set-term">
              <h3 className="set-term-h">
                第{CN_NUM[t.no]}条 · {t.name}
              </h3>
              {t.items.map((it, i) => {
                const m = /^(\d+\.\d+)\s+([\s\S]*)$/.exec(it.text);
                return (
                  <div key={i} className="set-term-item">
                    <span className="set-term-no">{m?.[1] ?? ''}</span>
                    <div className="set-term-body">
                      <p>{m?.[2] ?? it.text}</p>
                      {it.bullets && (
                        <ul>
                          {it.bullets.map((b, j) => (
                            <li key={j}>{b}</li>
                          ))}
                        </ul>
                      )}
                    </div>
                  </div>
                );
              })}
            </section>
          ))}
          <p className="set-term-foot">
            本条款系参考中华人民共和国现行法律法规(含《宪法》《网络安全法》《个人信息保护法》《数据安全法》《生成式人工智能服务管理暂行办法》等)起草的软件使用协议文本,仅供参考,不构成法律意见。开发者并非专业法律服务机构,如对条款有疑问,建议在使用本软件前咨询执业律师或专业法律人士。
          </p>
        </div>
      </div>
    </>
  );
}
