//! 设置 · 关于视图(版本、更新摘要、开源许可与使用条款)。

import { useEffect, useState } from 'react';

import logoUrl from '../../assets/logo.png';
import { getFailureCounts } from '../../lib/ipc/diagnostics';
import { CN_NUM, TERMS } from './constants';

export interface AboutViewProps {
  appVersion: string;
}

export function AboutView({ appVersion }: AboutViewProps) {
  const [failures, setFailures] = useState(0);
  useEffect(() => {
    getFailureCounts()
      .then((c) => setFailures(c.emit + c.event_log + c.audit))
      .catch(() => setFailures(0));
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
            MAF 团队旗下的 Agent
            产品,一款专为学习、调研而创造的智能体框架软件。完全免费且无广告,开发者:梧桐吾桐及其团队。
          </div>
          <div className="set-product-ver">MAF 旗下软件交流 QQ 群:1729082</div>
          <div className="set-product-ver">
            凭据存储:API Key 与 MCP 请求头以 DPAPI(Windows)/ AES-GCM 密文保存在本地数据目录的 secrets
            下,目录权限已收紧为仅当前系统用户可读。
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
            <b>问题导向的联网检索：</b>
            先识别问题类型、概念、选项与约束,再规划检索式;清理只追求选项答案的查询,并保留来源去重、同域限流与证据编号。
          </p>
          <p>
            <b>报告质量契约：</b>
            文档生成遵循结论先行、主张可追溯、数据口径一致、图表规范、引用格式与成稿自检六项要求,提升报告的可核验性。
          </p>
          <p>
            <b>可访问性增强：</b>
            补齐全局键盘焦点样式、系统「减少动态效果」适配与常用图标按钮语义,改善键盘操作和动效敏感场景。
          </p>
          <p>
            <b>质量与交付保障：</b>引入类型感知
            ESLint、Prettier、前端覆盖率阈值、属性测试、依赖策略与文档坏链检查;版本、构建产物和发布说明可以自动核验。
          </p>
          <p>
            <b>文档与开源说明：</b>新增教程、操作指南、架构说明、设计规范、组件清单、ADR 与变更日志;关于页和
            NOTICE 补充核心开源组件致谢及许可证信息。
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
                <b>桌面与应用框架：</b>Tauri、@tauri-apps/api(Apache-2.0 OR MIT);React、React DOM、React
                Router、Zustand、Virtua(MIT);TypeScript(Apache-2.0)、Vite(MIT)。
              </p>
              <p>
                <b>内容与可视化：</b>
                react-markdown、remark-gfm、remark-math、rehype-katex、KaTeX、Mermaid、PptxGenJS(MIT);ECharts(Apache-2.0);highlight.js(BSD-3-Clause)。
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
            图片文字识别(ocr_extract)调用 Windows 系统自带的 OCR
            能力,不捆绑额外的识别模型;该能力的可用语言取决于系统已安装的 OCR 语言包。 本应用自身以 Apache
            License 2.0 开源发布,源码见
            <span className="mono">https://github.com/Sycamorelost/MAF-Agent</span>,
            许可证全文与第三方组件声明见仓库根目录 LICENSE / NOTICE 文件。
            以上声明仅用于致谢与合规披露,不构成对原作者的任何担保。
          </p>
        </div>
      </div>

      {/* 条款文档区 */}
      <div className="set-card">
        <div className="set-card-h">
          myAgent 使用条款
          <span className="st date">最近更新日期:2026 年 11 月 30 日</span>
        </div>
        <div className="set-card-b set-terms">
          {TERMS.map((t) => (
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
            本条款为软件使用协议文本。开发者并非专业法律服务机构人员,如您对条款有疑问,建议在使用本软件前自行咨询专业人士。
          </p>
        </div>
      </div>
    </>
  );
}
