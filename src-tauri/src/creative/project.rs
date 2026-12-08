//! `NovelProject`：长文创作项目的结构化存储（S2-1）。
//!
//! 文件定位：`<工作区>/.novel/project.json`；写回时自动创建 `.novel/` 目录。
//! 结构覆盖计划文档 3.3 所列全部字段：人物卡 / 关系 / 世界观 / 大纲 / 章节 / 伏笔 / 文风卡。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 人物卡：姓名、称谓、身份、外貌、性格、禁用词。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Character {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) aliases: Vec<String>,
    pub(crate) role: String,
    pub(crate) description: String,
    /// 不应出现在此人身上的词（称谓 / 口头禅 / 禁语）。
    pub(crate) forbidden: Vec<String>,
}

/// 人物关系：A → B 的关系描述，可选章节范围。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Relationship {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) label: String,
    pub(crate) since_chapter: Option<usize>,
}

/// 世界观条目：设定点 + 首次出现章节 + 描述。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct WorldSetting {
    pub(crate) key: String,
    pub(crate) value: String,
    pub(crate) introduced_chapter: Option<usize>,
}

/// 章节：编号 / 标题 / 简介 / 初稿 / 时间标记 / 字数。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Chapter {
    pub(crate) index: usize,
    pub(crate) title: String,
    pub(crate) summary: String,
    pub(crate) content: String,
    /// 世界线内的绝对时间字符串（如 "第 3 年春" / "2024-07-15"）。
    pub(crate) timeline: String,
    pub(crate) word_count: usize,
}

/// 伏笔：埋设章节 / 回收章节 / 状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ForeshadowStatus {
    /// 已埋设，待回收。
    #[default]
    Planted,
    /// 已回收 / 已兑现。
    Paid,
    /// 已放弃 / 不再推进。
    Dropped,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Foreshadow {
    pub(crate) id: String,
    pub(crate) description: String,
    pub(crate) planted_chapter: Option<usize>,
    pub(crate) paid_chapter: Option<usize>,
    pub(crate) payoff_keywords: Vec<String>,
    pub(crate) status: ForeshadowStatus,
}

/// 文风卡：人称 / 语体 / 节奏 / 禁用词。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct StyleCard {
    pub(crate) persona: String,
    pub(crate) tone: String,
    pub(crate) pacing: String,
    pub(crate) banned_words: Vec<String>,
    pub(crate) samples: Vec<String>,
}

/// 创作项目根结构。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct NovelProject {
    pub(crate) title: String,
    pub(crate) genre: String,
    pub(crate) logline: String,
    pub(crate) characters: Vec<Character>,
    pub(crate) relationships: Vec<Relationship>,
    pub(crate) world: Vec<WorldSetting>,
    pub(crate) outline: Vec<String>,
    pub(crate) chapters: Vec<Chapter>,
    pub(crate) foreshadows: Vec<Foreshadow>,
    pub(crate) style: StyleCard,
}

impl NovelProject {
    pub(crate) fn empty(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }

    /// 项目文件在给定工作区下的路径。
    pub(crate) fn path(root: &Path) -> PathBuf {
        root.join(".novel").join("project.json")
    }

    /// 从工作区加载。文件缺失或 JSON 非法时返回 None（调用方可区分"未创建"与"格式错"）。
    pub(crate) fn load(root: &Path) -> Result<Option<Self>, String> {
        let p = Self::path(root);
        if !p.exists() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(&p)
            .map_err(|e| format!("读取项目文件失败 `{}`: {e}", p.display()))?;
        serde_json::from_str::<Self>(&text)
            .map(Some)
            .map_err(|e| format!("项目文件 JSON 非法 `{}`: {e}", p.display()))
    }

    /// 序列化并写回，自动创建 `.novel/` 目录。
    pub(crate) fn save(&self, root: &Path) -> Result<PathBuf, String> {
        let p = Self::path(root);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("创建 .novel 目录失败 `{}`: {e}", parent.display()))?;
        }
        let text =
            serde_json::to_string_pretty(self).map_err(|e| format!("项目序列化失败: {e}"))?;
        std::fs::write(&p, text).map_err(|e| format!("写入项目文件失败 `{}`: {e}", p.display()))?;
        Ok(p)
    }

    /// 导出 JSON 字符串（工具 action=export 用）。
    pub(crate) fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("导出失败: {e}"))
    }

    /// 从 JSON 字符串导入（工具 action=import 用）。
    pub(crate) fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str::<Self>(text).map_err(|e| format!("导入失败: {e}"))
    }

    pub(crate) fn total_words(&self) -> usize {
        self.chapters.iter().map(|c| c.word_count).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_root() -> PathBuf {
        std::env::temp_dir().join(format!("maf-creative-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn save_and_load_roundtrip() {
        let root = tmp_root();
        let mut proj = NovelProject::empty("沙海回声");
        proj.genre = "悬疑".into();
        proj.characters.push(Character {
            id: "li".into(),
            name: "李渔".into(),
            aliases: vec!["渔哥".into()],
            ..Default::default()
        });
        proj.chapters.push(Chapter {
            index: 1,
            title: "第一章".into(),
            timeline: "春".into(),
            word_count: 2100,
            ..Default::default()
        });
        let saved = proj.save(&root).expect("save");
        assert_eq!(saved, NovelProject::path(&root));

        let loaded = NovelProject::load(&root)
            .expect("load")
            .expect("must exist");
        assert_eq!(loaded.title, "沙海回声");
        assert_eq!(loaded.characters.len(), 1);
        assert_eq!(loaded.total_words(), 2100);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn missing_file_returns_none() {
        let root = tmp_root();
        assert!(NovelProject::load(&root).unwrap().is_none());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn import_export_roundtrip() {
        let proj = NovelProject {
            title: "demo".into(),
            foreshadows: vec![Foreshadow {
                status: ForeshadowStatus::Paid,
                payoff_keywords: vec!["钥匙".into()],
                ..Default::default()
            }],
            ..Default::default()
        };
        let json = proj.to_json().unwrap();
        let back = NovelProject::from_json(&json).unwrap();
        assert_eq!(back.title, proj.title);
        assert_eq!(back.foreshadows[0].status, ForeshadowStatus::Paid);
    }
}
