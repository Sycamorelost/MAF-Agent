use image::Rgba;
use serde_json::Value;

use super::super::{MAX_SIDE, bad, text_arg, u32_arg};
use super::{Mark, Rect};

const MAX_MARKS: usize = 64;

pub(super) fn has(args: &Value, key: &str) -> bool {
    args.get(key)
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty())
}

pub(super) fn input_arg(args: &Value) -> Result<String, String> {
    for key in ["input_path", "source_path", "source", "path"] {
        if args.get(key).is_some() {
            let value = text_arg(args, key, 1024, false)?;
            if !value.is_empty() {
                return Ok(value);
            }
        }
    }
    Err(bad("input_path", "本地 PNG/JPEG 路径不能为空"))
}

fn number(v: &Value, key: &str) -> Result<u32, String> {
    let n = v
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| bad(key, "必须是非负整数"))?;
    if n > MAX_SIDE as u64 {
        return Err(bad(key, &format!("不能超过 {MAX_SIDE}")));
    }
    Ok(n as u32)
}

fn rect_of(v: &Value) -> Result<Rect, String> {
    let r = Rect {
        x: number(v, "x")?,
        y: number(v, "y")?,
        w: number(v, "width")?,
        h: number(v, "height")?,
    };
    if r.w == 0 || r.h == 0 {
        return Err(bad("width/height", "必须大于 0"));
    }
    Ok(r)
}

fn color_of(v: &Value) -> Result<Rgba<u8>, String> {
    match v.get("color") {
        None | Some(Value::Null) => super::super::rgba("#E11D48"),
        Some(Value::String(s)) => {
            super::super::rgba(s.trim()).map_err(|_| bad("color", "必须是 #RRGGBB 颜色"))
        }
        Some(_) => Err(bad("color", "必须是字符串")),
    }
}

pub(super) fn parse_marks(args: &Value, width: u32, height: u32) -> Result<Vec<Mark>, String> {
    let items = args
        .get("annotations")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("annotations", "必须是数组"))?;
    if items.is_empty() || items.len() > MAX_MARKS {
        return Err(bad(
            "annotations",
            &format!("数量必须在 1..={MAX_MARKS} 之间"),
        ));
    }
    let mut marks = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        if !item.is_object() {
            return Err(bad(&format!("annotations[{i}]"), "必须是对象"));
        }
        let kind = text_arg(item, "type", 16, true)?;
        let mark = match kind.as_str() {
            "number" => {
                let n = match item.get("number") {
                    None | Some(Value::Null) => 0,
                    Some(Value::Number(n)) => n
                        .as_u64()
                        .filter(|n| (1..=99).contains(n))
                        .ok_or_else(|| bad("number", "必须在 1..=99 之间"))?
                        as u32,
                    Some(_) => return Err(bad("number", "必须是整数")),
                };
                Mark::Number {
                    x: number(item, "x")?,
                    y: number(item, "y")?,
                    n,
                    color: color_of(item)?,
                }
            }
            "arrow" => Mark::Arrow {
                from: (number(item, "x1")?, number(item, "y1")?),
                to: (number(item, "x2")?, number(item, "y2")?),
                color: color_of(item)?,
            },
            "border" | "box" | "rect" => Mark::Border {
                rect: rect_of(item)?,
                color: color_of(item)?,
            },
            "pixelate" | "mosaic" => {
                let block = u32_arg(item, "block_size", 16, 2, 256)?;
                Mark::Pixelate {
                    rect: rect_of(item)?,
                    block,
                }
            }
            _ => {
                return Err(bad(
                    &format!("annotations[{i}].type"),
                    "仅支持 number / arrow / border / pixelate",
                ));
            }
        };
        validate_mark(&mark, width, height).map_err(|e| format!("annotations[{i}]:{e}"))?;
        marks.push(mark);
    }
    Ok(marks)
}

fn validate_mark(mark: &Mark, width: u32, height: u32) -> Result<(), String> {
    let inside = |x, y| x < width && y < height;
    match mark {
        Mark::Number { x, y, .. } if !inside(*x, *y) => Err("编号坐标超出源图".into()),
        Mark::Arrow { from, to, .. } if !inside(from.0, from.1) || !inside(to.0, to.1) => {
            Err("箭头坐标超出源图".into())
        }
        Mark::Border { rect, .. } | Mark::Pixelate { rect, .. } => {
            if rect.x as u64 + rect.w as u64 > width as u64
                || rect.y as u64 + rect.h as u64 > height as u64
            {
                Err("矩形超出源图边界".into())
            } else {
                Ok(())
            }
        }
        _ => Ok(()),
    }
}
