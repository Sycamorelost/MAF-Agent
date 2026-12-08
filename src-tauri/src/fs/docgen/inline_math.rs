//! LaTeX 兜底:公式片段 → 可读文本(保守转换,未知命令仅去反斜杠)。

/// LaTeX 片段 → 可读文本(保守转换,未知命令仅去反斜杠)。
pub fn math_to_text(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            i += 1;
            if i >= chars.len() {
                break;
            }
            let mut cmd = String::new();
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                cmd.push(chars[i]);
                i += 1;
            }
            if cmd.is_empty() {
                let sym = chars[i];
                i += 1;
                match sym {
                    '{' => out.push('{'),
                    '}' => out.push('}'),
                    '\\' => out.push_str("; "),
                    ',' | ';' | '!' | ' ' => {}
                    other => out.push(other),
                }
                continue;
            }
            match cmd.as_str() {
                "times" => out.push('×'),
                "cdot" => out.push('·'),
                "le" | "leq" => out.push('≤'),
                "ge" | "geq" => out.push('≥'),
                "ne" | "neq" => out.push('≠'),
                "approx" => out.push('≈'),
                "pm" => out.push('±'),
                "infty" => out.push('∞'),
                "in" => out.push('∈'),
                "notin" => out.push('∉'),
                "subset" => out.push('⊂'),
                "subseteq" => out.push('⊆'),
                "cup" => out.push('∪'),
                "cap" => out.push('∩'),
                "forall" => out.push('∀'),
                "exists" => out.push('∃'),
                "to" | "rightarrow" => out.push('→'),
                "leftarrow" => out.push('←'),
                "Rightarrow" => out.push('⇒'),
                "Leftarrow" => out.push('⇐'),
                "sum" => out.push('∑'),
                "prod" => out.push('∏'),
                "sqrt" => out.push('√'),
                "dots" | "cdots" | "ldots" => out.push('…'),
                "mid" | "vert" => out.push('|'),
                "quad" | "qquad" => out.push(' '),
                // 命令名本身就是「按原样排版内容」的容器
                "text" | "mathrm" | "mathbf" | "mathit" | "operatorname" | "left" | "right" => {}
                other => out.push_str(other),
            }
            continue;
        }
        match c {
            '{' | '}' => i += 1,
            '^' | '_' => {
                let marker = c;
                i += 1;
                let mut token = String::new();
                if i < chars.len() && chars[i] == '{' {
                    let mut depth = 1usize;
                    i += 1;
                    while i < chars.len() && depth > 0 {
                        match chars[i] {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    i += 1;
                                    break;
                                }
                            }
                            other => token.push(other),
                        }
                        i += 1;
                    }
                } else if i < chars.len() {
                    token.push(chars[i]);
                    i += 1;
                }
                match script_text(marker, &token) {
                    Some(conv) => out.push_str(&conv),
                    None => {
                        out.push(marker);
                        out.push_str(&math_to_text(&token));
                    }
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out.trim().to_string()
}

/// 上下标转换:数字与少量字母转 Unicode,其余原样返回。
fn script_text(marker: char, token: &str) -> Option<String> {
    const SUP: &[(char, char)] = &[
        ('0', '⁰'),
        ('1', '¹'),
        ('2', '²'),
        ('3', '³'),
        ('4', '⁴'),
        ('5', '⁵'),
        ('6', '⁶'),
        ('7', '⁷'),
        ('8', '⁸'),
        ('9', '⁹'),
        ('+', '⁺'),
        ('-', '⁻'),
        ('=', '⁼'),
        ('(', '⁽'),
        (')', '⁾'),
        ('n', 'ⁿ'),
        ('i', 'ⁱ'),
    ];
    const SUB: &[(char, char)] = &[
        ('0', '₀'),
        ('1', '₁'),
        ('2', '₂'),
        ('3', '₃'),
        ('4', '₄'),
        ('5', '₅'),
        ('6', '₆'),
        ('7', '₇'),
        ('8', '₈'),
        ('9', '₉'),
        ('+', '₊'),
        ('-', '₋'),
        ('=', '₌'),
        ('(', '₍'),
        (')', '₎'),
        ('a', 'ₐ'),
        ('e', 'ₑ'),
        ('h', 'ₕ'),
        ('i', 'ᵢ'),
        ('j', 'ⱼ'),
        ('k', 'ₖ'),
        ('l', 'ₗ'),
        ('m', 'ₘ'),
        ('n', 'ₙ'),
        ('o', 'ₒ'),
        ('p', 'ₚ'),
        ('r', 'ᵣ'),
        ('s', 'ₛ'),
        ('t', 'ₜ'),
        ('u', 'ᵤ'),
        ('v', 'ᵥ'),
        ('x', 'ₓ'),
    ];
    let table = if marker == '^' { SUP } else { SUB };
    let mut out = String::new();
    for c in token.chars() {
        match table.iter().find(|(k, _)| *k == c) {
            Some((_, v)) => out.push(*v),
            // 含空格、逗号等复杂内容时放弃转换,退回原样
            None => return None,
        }
    }
    Some(out)
}
