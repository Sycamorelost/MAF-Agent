# myAgent 文档索引

> 归属：索引 | 负责人：@Sycamorelost | 复审日期：2027-05-31

本目录按 [Diátaxis](https://diataxis.fr/) 的四类读者需求组织：**学习**看教程、**做事**看操作指南、**查事实**看参考、**理解原因**看解释。架构决策单独放在 `adr/`。

入口：[项目 README](../README.md) 只保留最短路径（是什么、怎么装、怎么跑），细节按象限下沉到这里。

## 四象限

| 象限 | 回答的问题 | 目录 | 现有文档 |
|---|---|---|---|
| 教程（Tutorial） | 我第一次用，怎么走通一遍？ | [`tutorials/`](tutorials/) | [快速上手](tutorials/quickstart.md) |
| 操作指南（How-to） | 我要完成某件事，步骤是什么？ | [`how-to/`](how-to/) | [构建与验证](how-to/build-and-verify.md)、[新增界面控件](how-to/add-ui-control.md) |
| 参考（Reference） | 某个令牌/命令/字段的准确含义？ | [`reference/`](reference/) | [UI 设计系统](reference/ui-design-system.md)、[质量命令清单](reference/quality-commands.md)、[组件清单](reference/components.md)、[DORA 指标](reference/dora-metrics.md) |
| 解释（Explanation） | 为什么这样设计？边界在哪？ | [`explanation/`](explanation/) | [架构说明](explanation/architecture.md) |

## 架构决策记录（ADR）

| 编号 | 标题 | 状态 |
|---|---|---|
| [0001](adr/0001-adopt-quality-gates.md) | 引入可执行的质量门（lint / 覆盖率 / 依赖策略 / 文档检查） | 已接受 |
| [0002](adr/0002-defer-uia-bridge.md) | 暂不实现 UIA / 跨平台无障碍桥接 | 已接受 |

新增决策时复制 [ADR 模板](adr/template.md)，编号递增，被取代时把旧 ADR 状态改为「被 ADR-XXXX 取代」而不是删除。

## 维护约定

1. **每篇文档有归属与复审日期**（见文首引用块）。复审时要么更新内容，要么更新日期并说明「仍有效」。
2. **文档与代码同一条流水线**：`docs/**/*.md` 与 `README.md` 参与 markdownlint 与坏链检查（CI 的 `docs` 作业）。
3. **不写会立刻过期的内容**：具体版本号、测试条数优先链接到命令输出，而不是抄进正文。
4. **链接用文件名而不是「点击这里」**，图片必须有替代文本。
5. 文档改动属于同一类变更：一个 PR 只做一件事，不在格式化里夹带内容改写。

## 已移除的悬空引用

`src/styles/_tokens/variables.css` 曾引用不存在的 `05-ui-design-system.md`；该引用已改指向 [`reference/ui-design-system.md`](reference/ui-design-system.md)，规范内容以本仓库为准。
