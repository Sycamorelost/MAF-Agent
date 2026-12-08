//! 包级校验器:对已生成的 docx 解包做 OPC 一致性检查。
//!
//! 已接入导出链路:校验不通过时 `export_docx` 直接中止,不落盘;
//! `quick-xml` / `roxmltree` / `zip` 均为运行时依赖,不引入额外依赖。

mod content_types;
mod opc;

pub use opc::validate_package;
