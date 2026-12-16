//! D-04:逐 hunk 审阅的行级差异(自实现 LCS),不引入外部 diff 依赖。
//!
//! 比较单元是「行 + 行尾」,重建时原样拼回,保留 CRLF/LF 与「末行无换行」;
//! 拒绝某个 hunk = 把该 hunk 覆盖的行还原为快照内容,接受 = 保留当前内容。

use std::collections::HashSet;

use super::{ReviewHunk, ReviewLine};

/// 单文件行数上限(两侧各自)。
pub const MAX_LINES: usize = 2000;
/// 单文件字节上限(两侧各自)。
pub const MAX_BYTES: usize = 200 * 1024;
/// 展示时每个变更块前后的上下文行数。
pub const CONTEXT: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
enum RawOp {
    Keep(String),
    Del(String),
    Ins(String),
}

#[derive(Debug, Clone)]
pub struct Block {
    pub old: Vec<String>,
    pub new: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum Op {
    Keep(String),
    Change(usize),
}

#[derive(Debug, Clone)]
struct DisplayLine {
    kind: char,
    old_no: Option<u32>,
    new_no: Option<u32>,
    text: String,
    block: Option<usize>,
}

/// 对齐计划:重建文件与生成 hunk 共用同一份结果。
pub struct Plan {
    ops: Vec<Op>,
    blocks: Vec<Block>,
    pub additions: u32,
    pub deletions: u32,
}

impl Plan {
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }
}

/// 计算对齐计划;超过行数 / 字节上限时返回可读错误。
pub fn plan(old: &str, new: &str) -> Result<Plan, String> {
    if old.len() > MAX_BYTES || new.len() > MAX_BYTES {
        return Err("文件超过 200KB,请使用整文件检查点恢复".into());
    }
    let old_segs = split_segments(old);
    let new_segs = split_segments(new);
    if old_segs.len() > MAX_LINES || new_segs.len() > MAX_LINES {
        return Err(format!("文件超过 {MAX_LINES} 行,请使用整文件检查点恢复"));
    }
    let raw = lcs_ops(&old_segs, &new_segs);
    let mut ops = Vec::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut pending_old = Vec::new();
    let mut pending_new = Vec::new();
    for op in raw {
        match op {
            RawOp::Keep(t) => {
                flush(&mut ops, &mut blocks, &mut pending_old, &mut pending_new);
                ops.push(Op::Keep(t));
            }
            RawOp::Del(t) => pending_old.push(t),
            RawOp::Ins(t) => pending_new.push(t),
        }
    }
    flush(&mut ops, &mut blocks, &mut pending_old, &mut pending_new);
    let additions = blocks.iter().map(|b| b.new.len() as u32).sum();
    let deletions = blocks.iter().map(|b| b.old.len() as u32).sum();
    Ok(Plan {
        ops,
        blocks,
        additions,
        deletions,
    })
}

/// 把相邻的删除 / 新增合并成一个变更块。
fn flush(
    ops: &mut Vec<Op>,
    blocks: &mut Vec<Block>,
    pending_old: &mut Vec<String>,
    pending_new: &mut Vec<String>,
) {
    if pending_old.is_empty() && pending_new.is_empty() {
        return;
    }
    let idx = blocks.len();
    blocks.push(Block {
        old: std::mem::take(pending_old),
        new: std::mem::take(pending_new),
    });
    ops.push(Op::Change(idx));
}

/// 按「拒绝集合」重建文本:拒绝的块用快照行,其余用当前行。
pub fn rebuild(plan: &Plan, reject: &HashSet<usize>) -> String {
    let mut out = String::new();
    for op in &plan.ops {
        match op {
            Op::Keep(t) => out.push_str(t),
            Op::Change(i) => {
                let block = &plan.blocks[*i];
                let lines = if reject.contains(i) {
                    &block.old
                } else {
                    &block.new
                };
                for line in lines {
                    out.push_str(line);
                }
            }
        }
    }
    out
}

/// 生成用于展示的 hunks(带上下文与行号)。
pub fn hunks(plan: &Plan) -> Vec<ReviewHunk> {
    if plan.blocks.is_empty() {
        return Vec::new();
    }
    let display = to_display(plan);
    let block_positions: Vec<usize> = display
        .iter()
        .enumerate()
        .filter(|(_, l)| l.block.is_some())
        .map(|(i, _)| i)
        .collect();
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for pos in block_positions {
        let start = pos.saturating_sub(CONTEXT);
        let end = (pos + CONTEXT).min(display.len() - 1);
        match ranges.last_mut() {
            Some(last) if start <= last.1 + 1 => last.1 = last.1.max(end),
            _ => ranges.push((start, end)),
        }
    }
    ranges
        .iter()
        .enumerate()
        .map(|(n, &(start, end))| make_hunk(n, &display, start, end))
        .collect()
}

fn make_hunk(n: usize, display: &[DisplayLine], start: usize, end: usize) -> ReviewHunk {
    let slice = &display[start..=end];
    let old_before = display[..start]
        .iter()
        .filter(|l| l.old_no.is_some())
        .count() as u32;
    let new_before = display[..start]
        .iter()
        .filter(|l| l.new_no.is_some())
        .count() as u32;
    let old_start = slice
        .iter()
        .find_map(|l| l.old_no)
        .unwrap_or(old_before + 1);
    let new_start = slice
        .iter()
        .find_map(|l| l.new_no)
        .unwrap_or(new_before + 1);
    let mut block_ids: Vec<String> = Vec::new();
    for l in slice {
        if let Some(b) = l.block {
            let id = format!("c{b}");
            if !block_ids.contains(&id) {
                block_ids.push(id);
            }
        }
    }
    ReviewHunk {
        id: format!("h{n}"),
        old_start,
        old_lines: slice.iter().filter(|l| l.kind != '+').count() as u32,
        new_start,
        new_lines: slice.iter().filter(|l| l.kind != '-').count() as u32,
        block_ids,
        lines: slice
            .iter()
            .map(|l| ReviewLine {
                kind: l.kind.to_string(),
                old_no: l.old_no,
                new_no: l.new_no,
                text: l.text.clone(),
            })
            .collect(),
    }
}

fn to_display(plan: &Plan) -> Vec<DisplayLine> {
    let mut out = Vec::new();
    let (mut old_no, mut new_no) = (1u32, 1u32);
    for op in &plan.ops {
        match op {
            Op::Keep(t) => {
                out.push(DisplayLine {
                    kind: ' ',
                    old_no: Some(old_no),
                    new_no: Some(new_no),
                    text: trim_eol(t),
                    block: None,
                });
                old_no += 1;
                new_no += 1;
            }
            Op::Change(i) => {
                let block = &plan.blocks[*i];
                for line in &block.old {
                    out.push(DisplayLine {
                        kind: '-',
                        old_no: Some(old_no),
                        new_no: None,
                        text: trim_eol(line),
                        block: Some(*i),
                    });
                    old_no += 1;
                }
                for line in &block.new {
                    out.push(DisplayLine {
                        kind: '+',
                        old_no: None,
                        new_no: Some(new_no),
                        text: trim_eol(line),
                        block: Some(*i),
                    });
                    new_no += 1;
                }
            }
        }
    }
    out
}

/// 按行尾切分,保留每行的换行符(最后一行的换行符可能缺失)。
fn split_segments(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split_inclusive('\n').map(str::to_string).collect()
}

fn trim_eol(line: &str) -> String {
    let s = line.strip_suffix('\n').unwrap_or(line);
    s.strip_suffix('\r').unwrap_or(s).to_string()
}

/// 标准 LCS 回溯:等值行走 Keep,否则按表值优先插入再删除。
fn lcs_ops(old: &[String], new: &[String]) -> Vec<RawOp> {
    let (m, n) = (old.len(), new.len());
    let mut dp = vec![vec![0u32; n + 1]; m + 1];
    for i in (0..m).rev() {
        for j in (0..n).rev() {
            dp[i][j] = if old[i] == new[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut out = Vec::with_capacity(m.max(n));
    let (mut i, mut j) = (0usize, 0usize);
    while i < m || j < n {
        if i < m && j < n && old[i] == new[j] {
            out.push(RawOp::Keep(old[i].clone()));
            i += 1;
            j += 1;
        } else if j < n && (i == m || dp[i][j + 1] >= dp[i + 1][j]) {
            out.push(RawOp::Ins(new[j].clone()));
            j += 1;
        } else {
            out.push(RawOp::Del(old[i].clone()));
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{MAX_LINES, hunks, plan, rebuild};
    use std::collections::HashSet;

    #[test]
    fn identical_text_has_no_blocks() {
        let p = plan("a\nb\n", "a\nb\n").unwrap();
        assert!(p.is_empty());
        assert!(hunks(&p).is_empty());
        assert_eq!(rebuild(&p, &HashSet::new()), "a\nb\n");
    }

    #[test]
    fn applies_only_accepted_blocks() {
        let old = "a\nb\nc\n";
        let new = "a\nB\nc\n";
        let p = plan(old, new).unwrap();
        assert_eq!(p.block_count(), 1);
        assert_eq!(p.additions, 1);
        assert_eq!(p.deletions, 1);
        assert_eq!(rebuild(&p, &HashSet::new()), new);
        assert_eq!(rebuild(&p, &HashSet::from([0])), old);
    }

    #[test]
    fn partial_accept_keeps_file_syntax() {
        let old = "fn a() {}\nfn b() {}\nfn c() {}\nfn d() {}\nfn e() {}\nfn f() {}\nfn g() {}\nfn h() {}\nfn i() {}\nfn j() {}\n";
        let new = old
            .replace("fn b()", "fn b2()")
            .replace("fn j()", "fn j2()");
        let p = plan(old, &new).unwrap();
        // 两处改动相隔 8 行,拆成两个 block / 两个 hunk
        assert_eq!(p.block_count(), 2);
        assert_eq!(hunks(&p).len(), 2);
        // 只拒绝第二个块:其余改动保留,行数不变
        let out = rebuild(&p, &HashSet::from([1]));
        assert_eq!(out, old.replace("fn b()", "fn b2()"));
        assert_eq!(out.lines().count(), old.lines().count());
    }

    #[test]
    fn preserves_crlf_and_missing_final_newline() {
        let old = "a\r\nb";
        let new = "a\r\nB";
        let p = plan(old, new).unwrap();
        assert_eq!(rebuild(&p, &HashSet::from([0])), old);
        assert_eq!(rebuild(&p, &HashSet::new()), new);
    }

    #[test]
    fn oversized_file_is_rejected() {
        let big = "x\n".repeat(MAX_LINES + 1);
        assert!(plan("a\n", &big).is_err());
    }
}
