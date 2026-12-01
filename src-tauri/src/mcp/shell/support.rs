//! shell 通用支撑:工作目录、命令回显、输出解码与整行命令判定。

use std::path::{Path, PathBuf};

/// 解析工作目录:缺省用工作区根,其余只要求绝对/相对路径指向已存在目录(不限位置)。
pub(crate) fn resolve_cwd(cwd: Option<&str>, root: &Path) -> Result<PathBuf, String> {
    let target = match cwd.map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) if Path::new(p).is_absolute() => PathBuf::from(p),
        Some(p) => root.join(p),
        None => root.to_path_buf(),
    };
    let canonical = target.canonicalize().map_err(|e| {
        format!(
            "工作目录不存在或不可访问 `{}`: {e}\n[提示] 省略 cwd 使用默认工作区,或传入已存在的目录",
            display_path(&target)
        )
    })?;
    if !canonical.is_dir() {
        return Err(format!("cwd `{}` 不是目录", display_path(&target)));
    }
    Ok(canonical)
}

/// 去掉 canonicalize 产生的 `\\?\` 前缀,便于回显与审计阅读。
pub(crate) fn display_path(p: &Path) -> String {
    let s = p.display().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// 输出解码:先按严格 UTF-8,失败再按 GBK(中文 Windows 控制台 CP936)。
/// 顺序不可反转 —— 否则 UTF-8 文本会被误判为 GBK 乱码。
pub(crate) fn decode_output(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => {
            let (text, _, _) = encoding_rs::GBK.decode(bytes);
            text.into_owned()
        }
    }
}

/// 是否需要按整行命令交给 shell:含空白或 shell 操作符(管道/重定向/串联/变量)。
pub(crate) fn needs_line_mode(cmd: &str) -> bool {
    cmd.chars()
        .any(|c| c.is_whitespace() || matches!(c, '|' | '>' | '<' | '&' | '^' | '%' | '!'))
}

/// 把 cmd + args 拼成可读命令行(用于回显与审计;含空白/元字符的参数加双引号)。
pub(crate) fn compose_line(cmd: &str, args: &[String]) -> String {
    let mut out = cmd.to_string();
    for a in args {
        out.push(' ');
        let needs_quote = a.is_empty()
            || a.chars().any(|c| {
                c.is_whitespace() || matches!(c, '"' | '&' | '|' | '<' | '>' | '^' | '%' | '!')
            });
        if needs_quote {
            out.push('"');
            out.push_str(&a.replace('"', "\"\""));
            out.push('"');
        } else {
            out.push_str(a);
        }
    }
    out
}
