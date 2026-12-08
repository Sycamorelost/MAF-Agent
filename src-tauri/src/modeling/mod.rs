//! 建模专项（S1）的机械校验内核：符号/量纲、数据契约、数值容差、统计检验、
//! 复现清单与模型模板库。
//!
//! 设计原则（与计划文档 S1-5/S1-6 一致）：
//! - 只做可机械判定的部分，判不出来就返回「无法判定」，不猜一个通过；
//! - 统计检验自己算（偏度峰度检验、Levene、BH 校正），不伪造 p 值；
//! - 全部纯计算 + 本地文件读取，不发网络请求，也不执行模型给的脚本。

pub(crate) mod contract;
pub(crate) mod csv;
pub(crate) mod dimension;
pub(crate) mod manifest;
pub(crate) mod numbers;
pub(crate) mod stats;
pub(crate) mod symbols;
pub(crate) mod templates;
pub(crate) mod units;

/// 校验结论级别。`Error` 对应计划里的「阻断项」，必须修复后才能交付。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    Error,
    Warn,
    Info,
}

impl Level {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
        }
    }
}

/// 单条校验结论。`kind` 是机械可筛的类别（symbol/dimension/contract/numeric/stat）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Issue {
    pub(crate) level: Level,
    pub(crate) kind: &'static str,
    pub(crate) message: String,
    pub(crate) line: Option<usize>,
}

impl Issue {
    pub(crate) fn error(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            level: Level::Error,
            kind,
            message: message.into(),
            line: None,
        }
    }

    pub(crate) fn warn(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            level: Level::Warn,
            kind,
            message: message.into(),
            line: None,
        }
    }

    pub(crate) fn info(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            level: Level::Info,
            kind,
            message: message.into(),
            line: None,
        }
    }

    pub(crate) fn at(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    /// 渲染成 `[error] symbols L12: 消息`，方便模型直接回读。
    pub(crate) fn render(&self) -> String {
        let mut out = format!("[{}] {}", self.level.as_str(), self.kind);
        if let Some(line) = self.line {
            out.push_str(&format!(" L{line}"));
        }
        out.push_str(": ");
        out.push_str(&self.message);
        out
    }
}

pub(crate) fn render_issues(issues: &[Issue]) -> String {
    issues
        .iter()
        .map(Issue::render)
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn count_errors(issues: &[Issue]) -> usize {
    issues.iter().filter(|i| i.level == Level::Error).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue_render_is_machine_readable() {
        let issue = Issue::error("symbols", "缺少单位").at(12);
        assert_eq!(issue.render(), "[error] symbols L12: 缺少单位");
        assert_eq!(Issue::warn("x", "y").render(), "[warn] x: y");
        assert_eq!(count_errors(&[issue, Issue::warn("x", "y")]), 1);
    }
}
