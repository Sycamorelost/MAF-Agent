use super::*;

fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G'])
}

fn spec(kind: &str) -> ChartSpec {
    ChartSpec::new(
        kind,
        "季度营收",
        vec!["Q1".into(), "Q2".into(), "Q3".into()],
        vec![("营收".into(), vec![10.0, 12.0, 15.0])],
        "万元",
        "财务系统",
    )
    .unwrap()
}

#[test]
fn renders_png_magic_for_all_kinds() {
    for kind in ["bar", "line", "pie", "scatter", "heatmap"] {
        let png = spec(kind).render_png().unwrap();
        assert!(is_png(&png), "{kind} 未输出 PNG 魔数");
        assert!(png.len() > 1000, "{kind} PNG 过小");
    }
}

#[test]
fn rejects_empty_and_mismatched_data() {
    assert!(ChartSpec::new("bar", "", vec![], vec![], "", "").is_err());
    assert!(
        ChartSpec::new(
            "bar",
            "",
            vec!["A".into(), "B".into()],
            vec![("s".into(), vec![1.0])],
            "",
            ""
        )
        .is_err()
    );
    assert!(
        ChartSpec::new(
            "line",
            "",
            vec!["A".into()],
            vec![("s".into(), vec![f64::NAN])],
            "",
            ""
        )
        .is_err()
    );
    let bad = serde_json::json!({
        "categories": ["A", "B"],
        "series": [{ "name": "s", "values": [1] }]
    });
    assert!(ChartSpec::from_json(&bad).unwrap_err().contains("不一致"));
}

#[test]
fn accepts_common_echarts_options_without_dropping_values() {
    let line = serde_json::json!({
        "title": {"text": "趋势"},
        "xAxis": {"data": ["A", "B"]},
        "yAxis": {"name": "ms"},
        "series": [{"type": "line", "name": "耗时", "data": [3, 5]}]
    });
    let parsed = ChartSpec::from_document_json(&line).unwrap();
    assert_eq!(parsed.categories, ["A", "B"]);
    assert_eq!(parsed.series[0].1, [3.0, 5.0]);
    let pie = serde_json::json!({
        "series": [{"type": "pie", "data": [{"name": "甲", "value": 2}, {"name": "乙", "value": 4}]}]
    });
    assert_eq!(
        ChartSpec::from_document_json(&pie).unwrap().categories,
        ["甲", "乙"]
    );
}

#[test]
fn footnote_mentions_unit_and_source() {
    let s = spec("bar");
    assert_eq!(s.footnote().unwrap(), "单位:万元 · 来源:财务系统");
    assert_eq!(ChartStyle::parse(Some("raster")), ChartStyle::Raster);
    assert_eq!(ChartStyle::parse(None), ChartStyle::Native);
}
