//! Office 结构化预览契约(M2 §6.2)—— 后端解析,前端只渲染。
//!
//! 不还原版式:docx 返回段落/表格块,xlsx 返回多工作表行数据,
//! pptx 返回每页文本与备注。旧版 .doc/.xls/.ppt 不在支持范围。
//! DTO 与 IPC 统一在 `lib/ipc/preview.ts`,这里只做领域转出。

export type {
  DocBlock,
  OfficeSheet,
  OfficeSlide,
  OfficeDoc,
  PreviewReadInput,
} from '../ipc/preview';
export { previewReadOffice } from '../ipc/preview';
