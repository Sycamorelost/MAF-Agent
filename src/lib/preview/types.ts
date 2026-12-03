//! PreviewHost 统一预览契约(M2)。
//!
//! 所有预览入口只创建 PreviewTarget，PreviewHost 负责决定如何读文件、
//! 选什么 renderer、展示哪些操作按钮。当前阶段先冻结类型和 descriptor
//! 推断，具体 renderer 在 M2 后续逐格式接入。

/** 预览来源域 —— 决定资源路径和权限边界。 */
export type PreviewSource =
  | 'attachment' // 附件资产: asset_id + session_id
  | 'deliverable' // Agent 产物: deliverable 相对路径 + session_id
  | 'live_app'; // 实时页面: URL + 独立权限域

/** 请求预览时的意图模式。auto 让 descriptor 推断最佳 renderer。 */
export type PreviewMode = 'auto' | 'text' | 'render' | 'source';

/** 预览目标 —— 所有入口都必须构造这一个结构。 */
export interface PreviewTarget {
  source: PreviewSource;
  /** 附件场景: attachment asset_id(优先) 或 attachment_path(反查用) */
  asset_id?: string;
  /** 附件场景:只有 path 时(Inspector ArtifactsTab 等)反查 asset_id */
  attachment_path?: string;
  /** 产物场景: deliverable 相对路径 */
  deliverable_path?: string;
  /** 实时页面场景: URL */
  live_url?: string;
  /** 会话/项目边界 */
  session_id?: string;
  /** 展示名 */
  display_name: string;
  /** 调用方偏好 */
  requested_mode: PreviewMode;
}

/** 预览 renderer 标识 —— descriptor 根据文件特征推断。 */
export type PreviewRenderer =
  | 'text'
  | 'markdown'
  | 'code'
  | 'image'
  | 'pdf'
  | 'docx'
  | 'xlsx'
  | 'pptx'
  | 'html'
  | 'zip'
  | 'audio'
  | 'video'
  | 'meta' // 不支持格式,只展示元数据
  | 'external'; // 直接外部打开

/** descriptor 能力布尔 —— 只声明已实装的行为,不预留“以后可能做”。 */
export interface PreviewCapabilities {
  readable: boolean; // 是否有可读内容(不只是元数据)
  runnable: boolean; // 实时页面是否可运行(由运行页承载)
}

/** 预览 descriptor —— PreviewHost 运行时数据。 */
export interface PreviewDescriptor {
  /** 与 target 绑定的稳定键(路径+size+mtime 或 asset_id) */
  id: string;
  name: string;
  mime: string;
  /** 业务 kind: attachment / deliverable / workspace / live_app  */
  kind: PreviewSource;
  size: number;
  /** 缓存版本,文件变化后递增 */
  version: string;
  /** 推断或指定的 renderer */
  renderer: PreviewRenderer;
  /** 能力布尔 */
  caps: PreviewCapabilities;
  /** 大文件警告、近似预览提示等 */
  warnings: string[];
  /** 可用操作集合,供统一操作栏消费 */
  available_actions: readonly PreviewAction[];
}

/** 统一操作栏动作枚举 —— 只保留 PreviewHost 真正装配了 handler 的动作。 */
export type PreviewAction =
  | 'toggleSource' // 预览/源码切换
  | 'copy'
  | 'externalOpen'
  | 'revealInFileManager'
  | 'refresh'; // 丢弃缓存并重新读取

/** descriptor 推断结果 —— 供 PreviewHost 消费。 */
export interface DescriptorResult {
  descriptor: PreviewDescriptor;
  /** 不可信/无法渲染时的原因,供 PreviewHost 错误层展示 */
  reason?: string;
}
