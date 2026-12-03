//! 集成测试:3 章 / 2 图 / 2 表 / 2 公式 / 交叉引用,以及损坏包校验。

use std::io::{Cursor, Read, Write};

use super::*;

const BODY: &str = r#"## 引言 {#sec-intro}

见 [@fig-arch]、[@tbl-data]、[@eq-euler] 与 [@sec-intro]。

图 1 系统架构 {#fig-arch}
![架构](missing.png)

表 1 实验数据 {#tbl-data}
| 项目 | 数值 |
|---|---|
| 节点 | 120 |

$$
E=mc^2 {#eq-euler}
$$

## 方法 {#sec-method}

图 2 流程图 {#fig-flow}
![流程](missing.png)

表 2 参数 {#tbl-param}
| 参数 | 取值 |
|---|---|
| 学习率 | 0.01 |

$$
\frac{a}{b} {#eq-frac}
$$

## 结论 {#sec-concl}

参见 [@sec-method] 与 [@fig-flow]。
"#;

fn request(template: &str) -> DocRequest {
    DocRequest {
        title: "排课问题研究".into(),
        body: BODY.into(),
        template: Some(template.into()),
        toc: Some(false),
        ..DocRequest::default()
    }
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
    let mut s = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

/// 拼接全部 `<w:t>` 文本。
fn plain_text(xml: &str) -> String {
    let mut out = String::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<w:t>").or_else(|| rest.find("<w:t ")) {
        let after = &rest[start..];
        let Some(gt) = after.find('>') else { break };
        let body = &after[gt + 1..];
        let Some(end) = body.find("</w:t>") else {
            break;
        };
        out.push_str(&body[..end]);
        rest = &body[end + 6..];
    }
    out
}

#[test]
fn renders_three_chapters_with_cross_references() {
    let bytes = render(&request("thesis")).unwrap();
    let doc = part(&bytes, "word/document.xml");
    let text = plain_text(&doc);

    // 引用全部解析为可读文本,不再残留标记
    for expect in [
        "图 1",
        "图 2",
        "表 1",
        "表 2",
        "式 (1)",
        "式 (2)",
        "第 1 章",
        "第 2 章",
    ] {
        assert!(text.contains(expect), "缺少引用渲染 {expect}: {text}");
    }
    assert!(!text.contains("[@"), "存在未解析引用: {text}");
    assert!(!text.contains("{#"), "存在未剥离的 key 标记: {text}");

    // 编号连续:题注按出现顺序
    assert!(text.contains("图 1 系统架构"));
    assert!(text.contains("图 2 流程图"));
    assert!(text.contains("表 1 实验数据"));
    assert!(text.contains("表 2 参数"));

    // 书签 start/end 成对
    for name in [
        "_Ref_fig_arch",
        "_Ref_tbl_data",
        "_Ref_eq_euler",
        "_Ref_sec_intro",
    ] {
        assert!(
            doc.contains(&format!("w:name=\"{name}\"")),
            "缺少书签 {name}"
        );
    }
    assert_eq!(
        doc.matches("<w:bookmarkStart").count(),
        doc.matches("<w:bookmarkEnd").count()
    );

    // thesis 启用原生编号与分节
    assert!(doc.contains("<w:numPr>"), "标题未使用原生编号");
    assert!(doc.contains("<w:sectPr"), "缺少分节属性");
    assert!(part(&bytes, "word/numbering.xml").contains("w:abstractNumId=\"100\""));

    // 包级校验通过
    assert!(
        validation::validate_package(&bytes).is_empty(),
        "{:?}",
        validation::validate_package(&bytes)
    );
}

#[test]
fn book_chapters_are_detected_and_numbering_skipped() {
    let mut req = request("book");
    req.body = "# 第 1 章 绪论\n\n正文。\n\n# 第 2 章 方法\n\n正文。".into();
    let bytes = render(&req).unwrap();
    let text = plain_text(&part(&bytes, "word/document.xml"));
    assert!(text.contains("第 1 章 绪论"));
    assert!(!text.contains("1.1 第 1 章"), "手写章号被重复编号: {text}");
}

#[test]
fn validator_reports_missing_relationship_and_bookmark() {
    let bytes = render(&request("thesis")).unwrap();

    // 删掉 numbering.xml:document.xml.rels 的目标缺失 → REL-001
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
    let mut parts = std::collections::HashMap::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        if f.is_dir() {
            continue;
        }
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        parts.insert(f.name().unwrap_or_default().to_string(), buf);
    }
    drop(zip);
    parts.remove("word/numbering.xml");
    let damaged = pack(&parts);
    assert!(
        validation::validate_package(&damaged)
            .iter()
            .any(|v| v.rule == "REL-001" && v.part.ends_with("document.xml.rels")),
        "{:?}",
        validation::validate_package(&damaged)
    );

    // 破坏 bookmarkEnd:BM-001
    let doc = String::from_utf8_lossy(parts.get("word/document.xml").unwrap()).to_string();
    let broken = doc.replacen("<w:bookmarkEnd", "<w:bookmarkEndX", 1);
    let mut parts2 = parts.clone();
    parts2.insert("word/document.xml".into(), broken.into_bytes());
    assert!(
        validation::validate_package(&pack(&parts2))
            .iter()
            .any(|v| v.rule == "BM-001")
    );
}

#[test]
fn chart_fences_embed_pngs_and_invalid_chart_is_visible() {
    let req = DocRequest {
        title: "图表导出".into(),
        body: r#"```chart
{"type":"bar","title":"季度营收","categories":["Q1","Q2"],"series":[{"name":"营收","values":[3,5]}],"unit":"万元","source":"财务系统"}
```
图 1 季度营收

```echarts
{"xAxis":{"data":["A","B"]},"series":[{"type":"line","name":"耗时","data":[2,4]}]}
```
"#
        .into(),
        ..DocRequest::default()
    };
    let bytes = render(&req).unwrap();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
    let mut media = Vec::new();
    for idx in 0..zip.len() {
        let file = zip.by_index(idx).unwrap();
        let name = file.name().unwrap().to_string();
        if name.starts_with("word/media/") && !file.is_dir() {
            media.push(name);
        }
    }
    assert_eq!(media.len(), 2, "{media:?}");
    let text = plain_text(&part(&bytes, "word/document.xml"));
    assert!(text.contains("单位:万元 · 来源:财务系统"));
    assert!(validation::validate_package(&bytes).is_empty());

    let mut invalid = req;
    invalid.body = "```chart\n{\"categories\":[]}\n```".into();
    assert!(
        plain_text(&part(&render(&invalid).unwrap(), "word/document.xml")).contains("图表渲染失败")
    );
}

fn official_fixture(title: &str, signer: &str) -> DocRequest {
    DocRequest {
        title: title.into(),
        body: "## 工作安排\n\n请按要求执行。\n\n## 报送要求\n\n及时反馈。".into(),
        official_strict: true,
        toc: Some(true),
        meta: DocMeta {
            org: "××市人民政府".into(),
            date: "2026年12月3日".into(),
            classification: "机密".into(),
            copy_number: "000001".into(),
            secrecy_period: "1年".into(),
            urgency: "特急".into(),
            document_number: "×政发〔2026〕3号".into(),
            signer: signer.into(),
            recipient: "各区人民政府".into(),
            attachments: vec!["任务清单".into(), "报送模板".into()],
            annotation: "联系人：李四，电话：12345678".into(),
            cc: vec!["市委办公室".into(), "市档案馆".into()],
            printed_by: "××市人民政府办公室".into(),
            print_date: "2026年12月3日".into(),
            ..DocMeta::default()
        },
        ..DocRequest::default()
    }
}

fn assert_official_fixture(req: &DocRequest) -> Vec<u8> {
    assert_eq!(req.effective_template().id, "official");
    let bytes = render(req).unwrap();
    let doc = part(&bytes, "word/document.xml");
    let text = plain_text(&doc);
    for expected in [
        "000001",
        "机密★1年",
        "特急",
        "×政发〔2026〕3号",
        "各区人民政府：",
        "附件：1. 任务清单",
        "2. 报送模板",
        "（联系人：李四，电话：12345678）",
        "抄送：市委办公室、市档案馆",
        "××市人民政府办公室",
        "2026年12月3日印发",
    ] {
        assert!(text.contains(expected), "缺少公文结构件 {expected}: {text}");
    }
    assert!(doc.contains("FF0000"), "缺少红色版头与分隔线");
    assert!(doc.contains("w:footer=\"1587\""), "页码未置于版心下 7mm");
    assert!(doc.contains("evenPage"), "版记未使用偶数页节");
    assert!(part(&bytes, "word/settings.xml").contains("evenAndOddHeaders"));

    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
    let mut footers = Vec::new();
    for idx in 0..zip.len() {
        let mut file = zip.by_index(idx).unwrap();
        let name = file.name().unwrap().to_string();
        if name.starts_with("word/footer") && name.ends_with(".xml") {
            let mut xml = String::new();
            file.read_to_string(&mut xml).unwrap();
            footers.push(xml);
        }
    }
    assert!(
        footers.iter().any(|xml| xml.contains("w:val=\"right\"")
            && xml.contains("PAGE")
            && xml.contains('—')
            && xml.contains("w:sz w:val=\"28\"")),
        "{footers:?}"
    );
    assert!(
        footers.iter().any(|xml| xml.contains("w:val=\"left\"")
            && xml.contains("PAGE")
            && xml.contains('—')
            && xml.contains("w:sz w:val=\"28\"")),
        "{footers:?}"
    );
    assert!(validation::validate_package(&bytes).is_empty());
    bytes
}

#[test]
fn official_strict_notice_renders_full_structure() {
    let bytes = assert_official_fixture(&official_fixture("关于开展专项工作的通知", ""));
    let text = plain_text(&part(&bytes, "word/document.xml"));
    assert!(text.contains("关于开展专项工作的通知"));
    assert!(!text.contains("签发人"));
}

#[test]
fn official_strict_request_renders_signer() {
    let req = official_fixture("关于申请专项经费的请示", "张三");
    let bytes = assert_official_fixture(&req);
    assert!(plain_text(&part(&bytes, "word/document.xml")).contains("签发人：张三"));
}

#[test]
fn official_strict_reply_renders_document_number_and_imprint() {
    let req = official_fixture("关于专项经费申请的批复", "");
    let bytes = assert_official_fixture(&req);
    let text = plain_text(&part(&bytes, "word/document.xml"));
    assert!(text.contains("关于专项经费申请的批复"));
    assert!(!text.contains("签发人"));
}

#[test]
fn default_official_ignores_strict_fields_byte_for_byte() {
    let base = DocRequest {
        title: "关于推进项目的请示".into(),
        body: "## 总则\n\n正文。".into(),
        template: Some("official".into()),
        meta: DocMeta {
            org: "××单位".into(),
            date: "2026年12月3日".into(),
            classification: "内部".into(),
            ..DocMeta::default()
        },
        ..DocRequest::default()
    };
    let mut with_unused = base.clone();
    with_unused.meta.copy_number = "000001".into();
    with_unused.meta.document_number = "×〔2026〕1号".into();
    with_unused.meta.recipient = "各部门".into();
    with_unused.meta.cc = vec!["抄送单位".into()];
    let baseline = render(&base).unwrap();
    assert_eq!(baseline, render(&with_unused).unwrap());
    assert!(!part(&baseline, "word/settings.xml").contains("evenAndOddHeaders"));
    assert!(!part(&baseline, "word/document.xml").contains("evenPage"));
}

fn pack(parts: &std::collections::HashMap<String, Vec<u8>>) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    let mut zw = zip::ZipWriter::new(&mut out);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in parts {
        zw.start_file(name, opts).unwrap();
        zw.write_all(data).unwrap();
    }
    zw.finish().unwrap();
    out.into_inner()
}
