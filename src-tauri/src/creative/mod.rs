//! 创作项目模型与一致性审计（S2 文学创作专项）。
//!
//! 设计原则：
//! - 纯本地、纯结构，不联网、不调用模型；
//! - 存储格式统一为 JSON，路径固定为 `<工作区>/.novel/project.json`，
//!   导出/导入即拷贝该文件，便于版本管理；
//! - 一致性审计只做规则层可机械判定的部分（称谓、人物、伏笔、时间倒序、禁用词），
//!   语义层冲突留给模型自己过审。

pub(crate) mod consistency;
pub(crate) mod declaration;
pub(crate) mod ngram;
pub(crate) mod project;
