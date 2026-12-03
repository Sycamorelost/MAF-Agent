use serde::{Deserialize, Serialize};

/// CSL-JSON 姓名子集，同时兼容机构作者的 `literal` 写法。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CslName {
    pub family: String,
    pub given: String,
    pub literal: String,
}

/// CSL-JSON 日期子集，优先使用 `date-parts`，也接受原始日期字符串。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CslDate {
    #[serde(rename = "date-parts")]
    pub date_parts: Vec<Vec<u32>>,
    pub raw: String,
}

impl CslDate {
    pub fn year(&self) -> Option<u32> {
        self.date_parts
            .first()
            .and_then(|parts| parts.first())
            .copied()
            .or_else(|| {
                self.raw
                    .split(|c: char| !c.is_ascii_digit())
                    .find(|part| part.len() == 4)
                    .and_then(|part| part.parse().ok())
            })
    }

    pub fn iso(&self) -> Option<String> {
        let parts = self.date_parts.first()?;
        let year = (*parts.first()?).to_string();
        let month = parts.get(1).copied().unwrap_or(1);
        let day = parts.get(2).copied().unwrap_or(1);
        Some(format!("{year:0>4}-{month:02}-{day:02}"))
    }
}

/// 文档导出支持的 CSL-JSON 字段。未知字段由 serde 忽略，便于直接使用 Zotero 导出数据。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CslItem {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub author: Vec<CslName>,
    pub editor: Vec<CslName>,
    #[serde(rename = "container-title")]
    pub container_title: String,
    #[serde(rename = "container-title-short")]
    pub container_title_short: String,
    #[serde(rename = "journal-abbreviation")]
    pub journal_abbreviation: String,
    #[serde(rename = "collection-title")]
    pub collection_title: String,
    pub volume: String,
    pub issue: String,
    pub page: String,
    pub publisher: String,
    #[serde(rename = "publisher-place")]
    pub publisher_place: String,
    pub edition: String,
    pub institution: String,
    pub event: String,
    pub archive: String,
    #[serde(rename = "archive_location")]
    pub archive_location: String,
    pub genre: String,
    pub number: String,
    pub issued: CslDate,
    pub accessed: CslDate,
    #[serde(rename = "DOI")]
    pub doi: String,
    #[serde(rename = "URL")]
    pub url: String,
}

impl CslItem {
    pub fn year(&self) -> Option<u32> {
        self.issued.year()
    }

    pub fn journal(&self) -> &str {
        [
            &self.journal_abbreviation,
            &self.container_title_short,
            &self.container_title,
        ]
        .into_iter()
        .map(String::as_str)
        .map(str::trim)
        .find(|value| !value.is_empty())
        .unwrap_or("")
    }

    pub fn doi_or_url(&self) -> String {
        let doi = self.doi.trim();
        if !doi.is_empty() {
            if doi.starts_with("http://") || doi.starts_with("https://") {
                doi.to_string()
            } else {
                format!("https://doi.org/{doi}")
            }
        } else {
            self.url.trim().to_string()
        }
    }
}
