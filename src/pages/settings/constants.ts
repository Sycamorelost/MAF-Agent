import { type ComponentType } from 'react';
import * as ipc from '../../lib/ipc';
import {
  IconBot,
  IconBrain,
  IconChat,
  IconGlobe,
  IconArchive,
  IconLogo,
  IconChart,
  IconPlus,
  IconFileText,
  IconSparkles,
} from '../../components/icons';

export const ENGINES = [
  { id: 'bocha', name: '博查 Bocha' },
  { id: 'zhipu', name: '智谱 BigModel' },
  { id: 'deepseek', name: 'DeepSeek 搜索' },
  { id: 'searxng', name: 'SearXNG' },
  { id: 'tavily', name: 'Tavily' },
];

type NavItem = { id: string; label: string; icon: ComponentType<{ size?: number }> };
type NavGroup = { grp: string; items: NavItem[] };

export const NAV: NavGroup[] = [
  {
    grp: '模型',
    items: [
      { id: 'providers', label: '模型服务商', icon: IconBot },
      { id: 'agents', label: '智能体管理', icon: IconSparkles },
      { id: 'memory', label: '记忆管理', icon: IconBrain },
    ],
  },
  {
    grp: '能力',
    items: [
      { id: 'search', label: '联网搜索', icon: IconGlobe },
      { id: 'media', label: '媒体能力', icon: IconSparkles },
    ],
  },
  {
    grp: '界面',
    items: [
      { id: 'appearance', label: '外观与首页', icon: IconFileText },
      { id: 'navmenu', label: '导航菜单', icon: IconChat },
    ],
  },
  {
    grp: '扩展',
    items: [{ id: 'mcp', label: 'MCP 工具', icon: IconPlus }],
  },
  {
    grp: '数据',
    items: [
      { id: 'usage', label: '用量统计', icon: IconChart },
      { id: 'storage', label: '存储位置', icon: IconArchive },
      { id: 'about', label: '关于', icon: IconLogo },
    ],
  },
];

/** 导航菜单可见性开关项(对话/设置固定保留,不在此列)。 */
export const NAV_VISIBILITY: { key: string; label: string }[] = [
  { key: 'memory', label: '记忆库' },
  { key: 'knowledge', label: '知识库' },
  { key: 'attachments', label: '附件' },
];

/** 记忆注入策略选项(与 MemoryStrategy 对齐)。 */
export const MEMORY_STRATEGY_OPTIONS: { value: ipc.MemoryStrategy; label: string }[] = [
  { value: 'full', label: '全文' },
  { value: 'summary', label: '仅摘要' },
  { value: 'hybrid', label: '摘要 + 事实 + 待办' },
  { value: 'none', label: '不注入' },
];

/** 思考能力手动修正选项(v1.9.0 工作块 I;value → ReasoningCapability,auto = 清除修正回内置推断)。 */
export const THINK_CAP_OPTIONS: { value: string; label: string; cap: ipc.ReasoningCapability | null }[] = [
  { value: 'auto', label: '自动(按规则表推断)', cap: null },
  { value: 'full', label: '支持 · 可关 · 有档位', cap: { enabled: true, can_disable: true, levels: true } },
  {
    value: 'toggle',
    label: '支持 · 可关 · 仅开关',
    cap: { enabled: true, can_disable: true, levels: false },
  },
  {
    value: 'locked_levels',
    label: '支持 · 不可关 · 有档位',
    cap: { enabled: true, can_disable: false, levels: true },
  },
  {
    value: 'locked_toggle',
    label: '支持 · 不可关 · 仅开关',
    cap: { enabled: true, can_disable: false, levels: false },
  },
  { value: 'off', label: '不支持思考', cap: { enabled: false, can_disable: false, levels: false } },
];

/** ReasoningCapability → 选项 value(设置页回显用)。 */
export function capToValue(cap: ipc.ReasoningCapability | null): string {
  if (!cap) return 'auto';
  if (!cap.enabled) return 'off';
  if (cap.can_disable) return cap.levels ? 'full' : 'toggle';
  return cap.levels ? 'locked_levels' : 'locked_toggle';
}

/** 数字输入 → number | null(空串/非法值视为不覆盖)。 */
export function numOrNull(v: string): number | null {
  const t = v.trim();
  if (!t) return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
}

/** 成本档位选项。 */
export const COST_TIER_OPTIONS = Object.entries(ipc.COST_TIER_LABEL).map(([value, label]) => ({
  value,
  label,
}));

export const CN_NUM = [
  '',
  '一',
  '二',
  '三',
  '四',
  '五',
  '六',
  '七',
  '八',
  '九',
  '十',
  '十一',
  '十二',
  '十三',
  '十四',
  '十五',
];

export type TermItem = { text: string; bullets?: string[] };
export const TERMS: { no: number; name: string; items: TermItem[] }[] = [
  {
    no: 1,
    name: '条款的接受与修订',
    items: [
      {
        text: '1.1 本使用条款(以下简称"本条款")是您(以下简称"用户"或"您")与 myAgent 开发者梧桐吾桐及其团队(以下简称"开发者")之间,就 myAgent 软件(以下简称"本软件")的安装、运行与使用所订立的协议。',
      },
      {
        text: '1.2 您在安装、运行或以任何方式使用本软件前,应完整阅读本条款。您安装、运行或继续使用本软件,即视为已阅读、理解并同意受本条款约束;不同意本条款任何内容的,请勿安装或使用,并请卸载。',
      },
      {
        text: '1.3 开发者保留不时修订本条款的权利。修订时将更新本页顶部的"最近更新日期";修订后的条款自标注日期起随新版本生效,您在修订版本发布后继续使用本软件,即视为同意修订后的条款。',
      },
    ],
  },
  {
    no: 2,
    name: '定义',
    items: [
      { text: '2.1 "本软件"指 myAgent 桌面应用程序及其附带的界面、文档与本地功能模块。' },
      {
        text: '2.2 "模型服务商"指由用户自行配置、凭 API Key 接入的第三方大模型服务提供方,包括用户自行添加的兼容接口。',
      },
      {
        text: '2.3 "用户数据"指用户使用本软件过程中在本机产生或保存的数据,包括会话记录、消息、记忆文件、知识库笔记、附件及配置信息。',
      },
      {
        text: '2.4 "个人信息"指以电子或其他方式记录的、与已识别或可识别的自然人有关的各种信息(依据《中华人民共和国个人信息保护法》第四条),不包括匿名化处理后的信息。',
      },
      { text: '2.5 "生成内容"指用户使用本软件、经模型服务商返回的文本、图片、音频、视频等内容。' },
      {
        text: '2.6 "生成式人工智能服务提供者"指《生成式人工智能服务管理暂行办法》第二条规定的、利用生成式人工智能技术向境内公众提供服务的组织或个人;本软件自身不属于该主体,该角色由用户所配置的模型服务商承担。',
      },
    ],
  },
  {
    no: 3,
    name: '软件性质、授权与服务范围',
    items: [
      {
        text: '3.1 本软件是本地优先的智能体框架客户端,提供本地会话、文件即记忆、任务清单、知识库、项目工作台等框架功能;本软件不生产、不持有大模型内容,模型能力由用户自行配置的模型服务商提供。',
      },
      {
        text: '3.2 本软件以 Apache License 2.0 开源发布,源码见 https://github.com/Sycamorelost/MAF-Agent 。您对本软件的安装、运行、修改、分发及商业使用,均以仓库根目录 LICENSE 授予的权利为准;本条款仅作补充说明,与 LICENSE 冲突时以 LICENSE 为准。',
      },
      {
        text: '3.3 依据开源许可证,您可将本软件用于商业用途,但须遵守 LICENSE 与 NOTICE 中关于署名、许可与免责声明的要求,不得以开发者名义对修改后的版本作出担保或背书;许可证未授予的商标等权利仍由开发者保留。',
      },
      {
        text: '3.4 本软件不在开发者侧运营账号体系或云端存储,不向用户提供生成式人工智能服务;用户与模型服务商之间的服务合同、费用、数据处理及合规责任,由该服务商与用户自行承担。',
      },
      {
        text: '3.5 本软件的会话导出以 Markdown 与系统打印(PDF)为主,表格类产物可导出 DOCX / XLSX,均在本机生成;图示能力包括对话内的 Mermaid 流程图与 ECharts 图表,图表内容仅作示意,不构成实验证据。可用格式以应用内实际入口为准。',
      },
    ],
  },
  {
    no: 4,
    name: '网络行为与内容合规义务',
    items: [
      {
        text: '4.1 依据《中华人民共和国宪法》第三十五条、第四十条、第五十一条及《中华人民共和国网络安全法》第十二条,用户使用本软件应遵守宪法法律、尊重社会公德,不得利用本软件和网络从事下列活动:',
        bullets: [
          '(1) 反对宪法所确定的基本原则,危害国家安全、荣誉和利益,煽动颠覆国家政权、推翻社会主义制度,煽动分裂国家、破坏国家统一;',
          '(2) 宣扬恐怖主义、极端主义,煽动民族仇恨、民族歧视,破坏民族团结;',
          '(3) 传播淫秽、色情、赌博、暴力、凶杀、恐怖或者教唆犯罪的信息;',
          '(4) 编造、传播虚假信息,扰乱经济秩序和社会秩序;',
          '(5) 侵害他人名誉、隐私、知识产权和其他合法权益;',
          '(6) 危害网络安全,对第三方系统实施未授权访问、干扰、攻击或绕过其访问控制与计费规则;',
          '(7) 法律、行政法规禁止的其他活动。',
        ],
      },
      {
        text: '4.2 依据《网络信息内容生态治理规定》第六条、第七条,用户不得制作、复制、发布、传播违法信息,并应自觉防范和抵制不良信息;用户对其输入本软件的全部内容及使用行为承担责任。',
      },
      {
        text: '4.3 大模型输出可能包含错误、过时或带有偏见的内容。依据《生成式人工智能服务管理暂行办法》第四条、第五条,生成内容的准确性与合规性由模型服务商负责;用户在将其用于学习、研究或决策前,应自行核实其准确性与适用性。',
      },
    ],
  },
  {
    no: 5,
    name: '个人信息与数据保护',
    items: [
      {
        text: '5.1 本软件为本地优先应用。依据《中华人民共和国个人信息保护法》第五条、第六条,开发者仅在您本机本地范围内处理数据,遵循合法、正当、必要和诚信原则,具有明确、合理目的并限于实现目的的最小必要范围。',
      },
      {
        text: '5.2 开发者不收集、不上传、不托管用户数据与个人信息至开发者运营的服务器;本软件不含由开发者运营的账号体系或云端存储。用户数据的保管、备份与保密由用户自行负责。',
      },
      {
        text: '5.3 用户数据保存于您的本机,保存位置由您在首次启动引导或设置中选定,可在「设置 → 存储位置」查看与更换。依据《中华人民共和国数据安全法》第二十七条,您应妥善保管数据目录并采取必要的备份措施。',
      },
      {
        text: '5.4 API Key 在 Windows 上通过操作系统提供的 DPAPI 机制加密后保存于本机,DPAPI 不可用时回退为 AES-GCM 密钥链;本软件任何界面均不回显 Key 的明文,旧版本以其他方式保存的密钥文件按兼容方式读取。',
      },
      {
        text: '5.5 模型请求由您的设备直接发送至您所配置的模型服务商,开发者不经手、不中转、不存储。依据《个人信息保护法》第九条,该服务商对其处理的个人信息承担个人信息处理者责任;依据《生成式人工智能服务管理暂行办法》第十一条,模型服务商对使用者的输入信息和使用记录承担保护义务,本软件不在开发者侧留存上述信息。',
      },
      { text: '5.6 卸载本软件或删除其数据目录可能导致用户数据不可恢复,请事先自行备份。' },
    ],
  },
  {
    no: 6,
    name: '第三方模型服务与 API Key',
    items: [
      {
        text: '6.1 本软件不提供任何大模型服务。您须自行向模型服务商注册并取得 API Key,自行承担该服务商按其规则收取的费用;模型服务的可用性、输出质量、计费方式及对您数据的处理,均受您与该服务商之间的协议及其服务条款、隐私政策约束。',
      },
      {
        text: '6.2 开发者不控制、不背书任何模型服务商及其输出内容,不对第三方服务的可用性、准确性、及时性或合法性作出任何陈述或保证。',
      },
      {
        text: '6.3 您应妥善保管 API Key,对在您的 Key 下发生的全部调用及由此产生的费用承担全部责任;因您保管不善、Key 泄露或自行向他人披露所造成的损失,开发者不承担责任。',
      },
      { text: '6.4 模型请求由您的设备直接发送至您所配置的模型服务商;开发者不经手、不中转、不存储上述请求内容。' },
    ],
  },
  {
    no: 7,
    name: '生成内容',
    items: [
      {
        text: '7.1 您对输入本软件的全部内容享有相应权利并承担责任,并保证其使用不侵犯任何第三方合法权益。',
      },
      {
        text: '7.2 模型生成内容的权属与使用限制,适用您与模型服务商的约定及《中华人民共和国著作权法》等相关规定;开发者不对生成内容主张所有权,亦不对其合法性、准确性或可商用性作出保证。',
      },
      { text: '7.3 您不得将生成内容用于违反法律法规或本条款的用途;因使用、复制、传播生成内容而产生的纠纷与责任,由您自行承担。' },
      {
        text: '7.4 依据《生成式人工智能服务管理暂行办法》第七条,生成内容及训练数据涉及知识产权的,不得侵害他人依法享有的知识产权。',
      },
    ],
  },
  {
    no: 8,
    name: '知识产权与开源组件',
    items: [
      {
        text: '8.1 本软件以 Apache License 2.0 开源发布,源码见 https://github.com/Sycamorelost/MAF-Agent ;著作权及其他知识产权归开发者所有,授权范围与义务以仓库根目录 LICENSE 为准。',
      },
      {
        text: '8.2 您转载、分发本软件或其源码(含修改版本)时,应保留 LICENSE、NOTICE 中的版权与许可声明,标明修改内容,不得隐去或篡改软件来源,不得暗示修改版本由开发者背书。',
      },
      {
        text: '8.3 本软件基于开源技术构建,第三方组件(含 Tauri、React、SQLite、xterm.js、dnd-kit 等)的著作权归各自权利人所有,其具体名称、版本与许可证以仓库根目录 NOTICE、Cargo.toml、package.json 及各组件元数据为准。',
      },
      {
        text: '8.4 本软件在 Windows 上运行时使用系统提供的 WebView 运行时,该运行时由其权利人提供并适用相应条款,不属于本软件的组成部分。',
      },
      {
        text: '8.5 如任一第三方组件条款与您的使用场景存在冲突,应以该组件条款为准并停止相关使用;如您认为本软件包含的内容侵犯您的合法权益,可通过第十三条载明的联系方式提交权属证明与事实说明,开发者核实后依法处理。',
      },
    ],
  },
  {
    no: 9,
    name: '工具权限、安全与审计',
    items: [
      {
        text: '9.1 您可在「设置 → MCP 工具 → 工具权限」中选择审批档位(逐次审批 / 工作区信任 / 完全信任)。依据《中华人民共和国网络安全法》关于网络使用者安全义务的规定,您应根据自身场景审慎选择。',
      },
      {
        text: '9.2 选择「完全信任」档后,包括高危命令执行、工作区外文件操作、GUI 自动化(鼠标键盘操作)在内的全部工具调用不再逐次人工确认而直接执行,操作全程记入本机审计日志,并对 sk-、ghp-、Bearer 等密钥形态脱敏。',
      },
      {
        text: '9.3 您选择「完全信任」即视为已理解其风险,并自行承担因模型误用工具造成的全部后果;建议仅在同时信任所用模型与全部工具输出、且处于受信任的隔离环境时使用该档。',
      },
      {
        text: '9.4 您不得利用本软件工具实施反向工程后用于侵权分发,或移除、篡改软件中的署名与权利声明;不得违反本软件开源许可证(Apache License 2.0)移除、篡改 LICENSE / NOTICE 中的署名与权利声明后分发。',
      },
    ],
  },
  {
    no: 10,
    name: '免责声明',
    items: [
      {
        text: '10.1 本软件按"现状"和"现有"基础免费提供。在适用法律允许的最大范围内,开发者不就本软件作出任何明示或默示的保证,包括但不限于对适销性、特定用途适用性、不侵权、运行不中断或不存在错误的保证。',
      },
      {
        text: '10.2 开发者不保证本软件与所有模型服务商接口持续兼容,亦不保证模型服务始终可用;因第三方服务变更、中断、限流、接口调整或计费变化导致的功能异常,不属于开发者的责任范围。',
      },
      {
        text: '10.3 因您自行更改数据目录、删除数据文件、使用非开发者提供的版本,或未按软件说明操作而导致的数据丢失或软件异常,开发者不承担责任。',
      },
      {
        text: '10.4 「完全信任」授权模式(含其解锁的 GUI 自动化)为您在设置页明示选择开启的高权限模式;开发者已通过界面提示说明其风险,因开启该模式而产生的任何操作后果由您自行承担。',
      },
    ],
  },
  {
    no: 11,
    name: '责任限制',
    items: [
      {
        text: '11.1 在适用法律允许的最大范围内,对于因使用或无法使用本软件、依赖模型输出内容、第三方服务故障,或用户数据丢失、泄露所引起的任何直接、间接、附带或后果性损失(包括但不限于数据损失、利润损失、业务中断),开发者在任何情况下均不承担赔偿责任。',
      },
      {
        text: '11.2 本软件为免费软件,您理解并同意前述责任限制是在免费提供软件的基础上作出的合理安排。',
      },
    ],
  },
  {
    no: 12,
    name: '法律适用与争议解决',
    items: [
      {
        text: '12.1 本条款的订立、生效、解释、履行及争议解决,适用中华人民共和国法律(为避免疑义,不包括香港特别行政区、澳门特别行政区及台湾地区法律)。',
      },
      {
        text: '12.2 因本条款或使用本软件产生的任何争议,双方应首先友好协商解决;协商不成的,任何一方均有权向开发者所在地有管辖权的人民法院提起诉讼。',
      },
    ],
  },
  {
    no: 13,
    name: '其他',
    items: [
      { text: '13.1 本条款任何部分被有权机关认定为无效或不可执行的,不影响其余部分的效力。' },
      {
        text: '13.2 本条款系参考中华人民共和国现行法律法规起草,仅供参考,不构成法律意见;开发者并非专业法律服务机构,如对条款有疑问,建议在使用本软件前咨询执业律师或专业法律人士。',
      },
      { text: '13.3 联系方式:QQ 1425408561。' },
    ],
  },
  {
    no: 14,
    name: '无广告与去商业化声明',
    items: [
      { text: '14.1 本软件完全免费,不提供任何第三方广告服务,不包含原生广告、推广位或赞助内容,亦无内购项目。' },
      {
        text: '14.2 本软件现在不会、将来也不会参与任何商业化内容或商业化运作,将持续坚持开源免费的发展方向。',
      },
      {
        text: '14.3 本软件源码公开于 https://github.com/Sycamorelost/MAF-Agent ,无需申请即可自行获取;获取、修改与分发须遵循仓库根目录的 LICENSE 与 NOTICE。',
      },
    ],
  },
];
