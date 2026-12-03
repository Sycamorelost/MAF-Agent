//! 公文体版式覆盖:GB/T 9704—2012 的字号、边距与固定行距。

use super::super::style::DocStyle;

/// mm → twip(1mm ≈ 56.69 twip),四舍五入,纯整数运算。
const fn mm(v: i32) -> i32 {
    (v * 5669 + 50) / 100
}

pub(super) fn apply(s: &mut DocStyle) {
    s.latin = "Times New Roman".into();
    s.east_asia = "仿宋_GB2312".into();
    s.heading_east_asia = "方正小标宋简体".into();
    s.heading_east_asia_levels = Some([
        "黑体".into(),
        "楷体_GB2312".into(),
        "仿宋_GB2312".into(),
        "仿宋_GB2312".into(),
    ]);
    s.body_size = 32; // 三号 16pt
    s.body_indent = 640; // 首行缩进 2 字符
    s.body_line = 560;
    s.fixed_line = Some(560); // 28 磅,每页 22 行
    s.heading_sizes = [32, 32, 32, 32];
    s.heading_before = [120, 60, 60, 60];
    s.heading_after = [60, 0, 0, 0];
    s.table_size = 28;
    s.caption_size = 28;
    s.meta_size = 32;
    s.title_size = 44; // 二号 22pt
    s.margin_top = mm(37);
    s.margin_bottom = mm(35);
    s.margin_left = mm(28);
    s.margin_right = mm(26);
    s.three_line = false;
    s.header_fill = false;
    s.justify = true;
}

/// 检查公文字体是否存在;无法探测时不误报,导出始终保持原字体声明。
pub(super) fn missing_font_warnings(style: &DocStyle) -> Vec<String> {
    let Some(installed) = installed_font_names() else {
        return Vec::new();
    };
    warnings_for_names(style, installed)
}

fn warnings_for_names(style: &DocStyle, installed: &str) -> Vec<String> {
    let installed = installed.to_lowercase();
    let mut required = vec![style.east_asia.clone(), style.heading_east_asia.clone()];
    if let Some(levels) = &style.heading_east_asia_levels {
        required.extend(levels.iter().cloned());
    }
    required.dedup();
    required.sort();
    required.dedup();
    required
        .into_iter()
        .filter(|font| !installed.contains(&font.to_lowercase()))
        .map(|font| {
            format!(
                "本机未检测到公文字体 `{font}`,Word 可能静默替换;建议安装该字体,或显式选择安全回退:{}",
                fallback(font.as_str())
            )
        })
        .collect()
}

fn fallback(font: &str) -> &'static str {
    match font {
        "仿宋_GB2312" => "仿宋 / FangSong",
        "方正小标宋简体" => "方正小标宋_GBK / 宋体",
        "楷体_GB2312" => "楷体 / KaiTi",
        "黑体" => "SimHei / 微软雅黑",
        _ => "宋体",
    }
}

#[cfg(windows)]
fn installed_font_names() -> Option<&'static str> {
    static FONTS: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    FONTS
        .get_or_init(|| {
            use std::os::windows::process::CommandExt;
            let mut found = String::new();
            let mut any = false;
            for key in [
                r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts",
                r"HKCU\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts",
            ] {
                let mut command = std::process::Command::new("reg.exe");
                command.args(["query", key]).creation_flags(0x08000000);
                if let Ok(output) = command.output()
                    && output.status.success()
                {
                    any = true;
                    found.push_str(&decode_console(output.stdout));
                    found.push('\n');
                }
            }
            any.then_some(found)
        })
        .as_deref()
}

#[cfg(not(windows))]
fn installed_font_names() -> Option<&'static str> {
    None
}

#[cfg(windows)]
fn decode_console(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => encoding_rs::GBK.decode(error.as_bytes()).0.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_warnings_include_fallback_and_deduplicate_repeated_fonts() {
        let style = templates_style();
        let warnings = warnings_for_names(&style, "黑体 (TrueType)");
        assert_eq!(warnings.len(), 3, "实际:{warnings:?}");
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("仿宋_GB2312") && w.contains("FangSong"))
        );
        assert!(
            !warnings
                .iter()
                .any(|w| w.starts_with("本机未检测到公文字体 `黑体`"))
        );

        let all = "黑体 楷体_GB2312 仿宋_GB2312 方正小标宋简体";
        assert!(warnings_for_names(&style, all).is_empty());
    }

    fn templates_style() -> DocStyle {
        let mut style = DocStyle::for_profile(crate::fs::docgen::Profile::General);
        apply(&mut style);
        style
    }
}
