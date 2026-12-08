//! 文档生成(docgen):Markdown → 高质量 .docx。
//!
//! 分层(依赖单向,便于替换与单测):
//! - `profile`:文档用途与写作规范(实验报告/论文/实践报告/通用);
//! - `style`:版式数据(页面/字体/字号/行距/缩进/表格样式),不依赖 docx-rs;
//! - `markdown`:块级解析(标题/列表/表格/代码/题注/图片),只产出中立结构;
//! - `inline`:行内标记 + 中文排版规范化 + LaTeX 兜底;
//! - `writer`:唯一依赖 docx-rs 的渲染层。
//!
//! 调研来源(GitHub 高星项目)及落地方式见 `profile` 模块头注释。

pub mod academic;
pub mod citations;
pub mod inline;
pub mod markdown;
pub mod math;
pub mod math_docx;
pub mod notes_index;
pub mod profile;
pub mod refs;
pub mod style;
pub mod svg_docx;
pub mod templates;
pub mod validation;
pub mod writer;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub use citations::{CitationStyle, CslItem};
pub use profile::Profile;

/// 公式落地方式。默认 OMML(可编辑、可检索);`Svg` 为显式请求的静态矢量图。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormulaMode {
    /// Office Math,Word 内可编辑
    #[default]
    Omml,
    /// 纯静态 SVG + PNG 兼容副本,不可按公式编辑或搜索
    Svg,
}

impl FormulaMode {
    /// 解析工具参数;未知取值明确失败,不静默回退。
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.map(str::trim).filter(|s| !s.is_empty()) {
            None | Some("omml") => Ok(Self::Omml),
            Some("svg") => Ok(Self::Svg),
            Some(other) => Err(format!("formula_mode 仅支持 omml / svg,收到 `{other}`")),
        }
    }
}

/// 文档元信息(封面用)。字段留空则不生成封面。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DocMeta {
    pub author: String,
    pub org: String,
    pub course: String,
    pub date: String,
    /// 赛题号(数学建模摘要页必填)
    pub problem_id: String,
    /// 文档版本(显示在封面并进入页眉)
    pub version: String,
    /// 产品名(白皮书/手册)
    pub product: String,
    /// 密级/公开范围
    pub classification: String,
    /// 成文地点
    pub location: String,
    /// 媒体或支持联系
    pub contact: String,
    /// 公文份号(仅 official_strict)
    pub copy_number: String,
    /// 保密期限;密级复用 classification
    pub secrecy_period: String,
    /// 紧急程度(仅 official_strict)
    pub urgency: String,
    /// 发文字号(仅 official_strict)
    pub document_number: String,
    /// 签发人(仅 official_strict)
    pub signer: String,
    /// 主送机关(仅 official_strict)
    pub recipient: String,
    /// 附件说明(仅 official_strict)
    pub attachments: Vec<String>,
    /// 附注(仅 official_strict)
    pub annotation: String,
    /// 抄送机关(仅 official_strict)
    pub cc: Vec<String>,
    /// 印发机关(仅 official_strict)
    pub printed_by: String,
    /// 印发日期(仅 official_strict)
    pub print_date: String,
}

impl DocMeta {
    pub fn is_empty(&self) -> bool {
        self.rows().is_empty()
    }

    /// 封面字段(有值才显示)。
    pub fn rows(&self) -> Vec<(&'static str, &str)> {
        let mut out = Vec::new();
        for (label, value) in [
            ("赛题号", self.problem_id.as_str()),
            ("课程", self.course.as_str()),
            ("产品", self.product.as_str()),
            ("版本", self.version.as_str()),
            ("作者", self.author.as_str()),
            ("单位", self.org.as_str()),
            ("地点", self.location.as_str()),
            ("日期", self.date.as_str()),
            ("密级", self.classification.as_str()),
            ("联系", self.contact.as_str()),
        ] {
            let value = value.trim();
            if !value.is_empty() {
                out.push((label, value));
            }
        }
        out
    }
}

/// 一次文档生成请求。与文件 IO 解耦,渲染只产出字节。
#[derive(Debug, Clone)]
pub struct DocRequest {
    pub title: String,
    pub subtitle: String,
    pub body: String,
    /// 文体模板 id(paper/lab/official/notice/minutes/summary/practice/general)
    pub template: Option<String>,
    /// 文档用途；article / experiment-report 默认启用学术规范
    pub doc_kind: Option<String>,
    /// 引用样式，默认按文档用途推断
    pub citation_style: CitationStyle,
    /// 显式启用 Nature 结构与质量检查
    pub strict_academic: bool,
    /// 正式公文结构件;启用后强制使用 official 版式,默认关闭
    pub official_strict: bool,
    /// CSL-JSON 文献数据
    pub references: Vec<CslItem>,
    /// 为空时按标题/正文自动识别用途
    pub profile: Option<Profile>,
    /// 为空时按用途默认(学术类开启,通用类关闭)
    pub toc: Option<bool>,
    pub meta: DocMeta,
    /// 公式落地方式(默认 OMML)
    pub formula_mode: FormulaMode,
    /// 样式参数包:内置名 / JSON 路径 / reference DOCX 路径
    pub style_pack: Option<String>,
    /// 品牌令牌:内联 JSON 或本地 JSON 路径
    pub brand: Option<String>,
    /// 相对图片路径的基准目录
    pub base_dir: PathBuf,
}

impl Default for DocRequest {
    fn default() -> Self {
        DocRequest {
            title: String::new(),
            subtitle: String::new(),
            body: String::new(),
            template: None,
            doc_kind: None,
            citation_style: CitationStyle::Auto,
            strict_academic: false,
            official_strict: false,
            references: Vec::new(),
            profile: None,
            toc: None,
            meta: DocMeta::default(),
            formula_mode: FormulaMode::Omml,
            style_pack: None,
            brand: None,
            base_dir: PathBuf::new(),
        }
    }
}

impl DocRequest {
    /// 页眉文字:标题 + 版本(版本为空时只显示标题)。
    pub fn header_line(&self) -> String {
        let version = self.meta.version.trim();
        if version.is_empty() {
            self.title.clone()
        } else {
            format!("{}  v{}", self.title.trim(), version)
        }
    }

    pub fn effective_profile(&self) -> Profile {
        self.profile
            .unwrap_or_else(|| Profile::detect(&self.title, &self.body))
    }

    /// 生效模板:正式公文 > 显式 `template` > 显式 `profile` > 标题/正文自动识别。
    pub fn effective_template(&self) -> &'static templates::Template {
        if self.official_strict {
            return templates::lookup("official").expect("内置公文模板必须存在");
        }
        if let Some(t) = self.template.as_deref().and_then(templates::lookup) {
            return t;
        }
        if let Some(p) = self.profile {
            let id = templates::id_for_profile(p);
            return templates::lookup(id).expect("内置模板必须存在");
        }
        templates::detect(&self.title, &self.body)
    }

    pub fn want_toc(&self) -> bool {
        self.toc.unwrap_or_else(|| {
            self.effective_template().id != "nature-article"
                && self.effective_profile().toc_default()
        })
    }

    pub fn has_cover(&self) -> bool {
        !self.meta.is_empty()
    }

    /// 从工具参数构建请求(profile 支持中英文别名,无法识别时按标题/正文自动判断)。
    pub fn from_parts(
        title: &str,
        body: &str,
        profile: Option<&str>,
        toc: Option<bool>,
        meta: DocMeta,
    ) -> DocRequest {
        DocRequest {
            title: title.to_string(),
            subtitle: String::new(),
            body: body.to_string(),
            template: None,
            doc_kind: None,
            citation_style: CitationStyle::Auto,
            strict_academic: false,
            official_strict: false,
            references: Vec::new(),
            profile: profile.and_then(Profile::parse),
            toc,
            meta,
            formula_mode: FormulaMode::Omml,
            style_pack: None,
            brand: None,
            base_dir: PathBuf::new(),
        }
    }
}

/// 解析最终版式与可随导出回执返回的非阻断提示。
fn resolve_style(req: &DocRequest) -> Result<(style::DocStyle, Vec<String>), String> {
    let template_id = req.effective_template().id;
    let mut style = templates::style_of(template_id);
    let mut warnings = Vec::new();
    if let Some(source) = req
        .style_pack
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let applied = templates::package::load_and_apply(source, template_id)?;
        warnings.extend(applied.warnings.iter().cloned());
        if let Some(hash) = &applied.sha256 {
            log::info!("docgen reference 样式来源 {} sha256={hash}", applied.name);
        } else {
            log::info!("docgen 样式参数包 `{}` 已应用", applied.name);
        }
        style = applied.style;
    }
    if let Some(source) = req
        .brand
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        style::brand::BrandTokens::load(source)?.apply_style(&mut style);
    }
    style.formula_mode = req.formula_mode;
    warnings.extend(templates::font_warnings(&style));
    Ok((style, warnings))
}

/// 非阻断导出提示(字体、样式导入、学术规范),供工具回执复用。
pub fn warnings(req: &DocRequest) -> Vec<String> {
    let (style, mut warnings) = resolve_style(req)
        .unwrap_or_else(|_| (templates::style_of(req.effective_template().id), Vec::new()));
    warnings.extend(prepare_blocks(req, style.numbering).2);
    warnings
}

/// 共享的块解析管线：尾注转换 → 交叉引用 → 文献引用 → 学术质量检查。
pub(crate) fn prepare_blocks(
    req: &DocRequest,
    numbering_kind: style::HeadingNumbering,
) -> (Vec<markdown::Block>, refs::Scan, Vec<String>) {
    let spec = templates::spec_of(req.effective_template().id);
    let body_src = if spec.endnotes {
        notes_index::transform(&req.body)
    } else {
        req.body.clone()
    };
    let parsed = markdown::parse(&body_src);
    let (blocks, citation_warnings) =
        citations::transform(&parsed, &req.references, academic::citation_style(req));
    let scan = refs::scan(&blocks, numbering_kind);
    let mut warnings = citation_warnings;
    warnings.extend(
        scan.diagnostics()
            .iter()
            .map(|d| format!("交叉引用 [{}] {}", d.code, d.message)),
    );
    let (blocks, diags) = refs::resolve_blocks(&blocks, &scan);
    warnings.extend(
        diags
            .into_iter()
            .map(|d| format!("交叉引用 [{}] {}", d.code, d.message)),
    );
    warnings.extend(academic::warnings(req, &blocks));
    (blocks, scan, warnings)
}

/// 渲染 docx 字节(纯函数,不写磁盘)。
pub fn render(req: &DocRequest) -> Result<Vec<u8>, String> {
    // 建模论文的摘要页字段缺失时直接阻断,避免生成不可提交的稿子。
    templates::validate_summary(req)?;
    let (style, warnings) = resolve_style(req)?;
    for warning in warnings {
        log::warn!("docgen 导出提示: {warning}");
    }
    writer::render(req, &style, &req.base_dir)
}

#[cfg(test)]
mod academic_tests;
#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod refs_tests;

#[cfg(test)]
mod tests;
