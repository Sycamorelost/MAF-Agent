use super::*;

#[test]
fn validate_url_rejects_non_http_and_private_hosts() {
    assert!(validate_url("file:///C:/a.txt").is_err());
    assert!(validate_url("ftp://example.com").is_err());
    for host in [
        "http://127.0.0.1/a",
        "http://localhost:8080/",
        "http://192.168.1.2/",
        "http://169.254.169.254/latest/meta-data",
        "https://10.0.0.5/",
        "http://172.20.1.1/",
    ] {
        assert!(validate_url(host).is_err(), "应拦截 {host}");
    }
    assert!(validate_url("https://example.com/a").is_ok());
    assert!(validate_url("http://8.8.8.8/").is_ok());
}

#[test]
fn decode_body_uses_charset_then_falls_back_to_gbk() {
    let gbk = [0xD6u8, 0xD0, 0xCE, 0xC4]; // “中文”
    assert_eq!(decode_body(&gbk, Some("gbk")), "中文");
    assert_eq!(decode_body(b"hello", None), "hello");
    assert_eq!(decode_body(&gbk, None), "中文");
}

#[test]
fn classify_filters_binary_and_sniffs_html() {
    assert_eq!(
        classify("text/html; charset=utf-8", b"").unwrap(),
        Kind::Html
    );
    assert_eq!(classify("text/plain", b"").unwrap(), Kind::Text);
    assert_eq!(classify("application/json", b"").unwrap(), Kind::Text);
    assert_eq!(
        classify("", b"<!doctype html><html><body>hi").unwrap(),
        Kind::Html
    );
    assert_eq!(classify("", b"plain words").unwrap(), Kind::Text);
    assert!(classify("application/pdf", b"").is_err());
}

#[test]
fn webpage_markdown_drops_boilerplate_and_menu_links() {
    let html = r#"<html><body>
            <nav><a href="/">首页</a><a href="/p">产品</a></nav>
            <div class="sidebar"><p>热门推荐</p></div>
            <article><h1>安装说明</h1><p>这里才是正文。</p></article>
            <footer>版权所有</footer>
        </body></html>"#;
    let md = webpage_markdown(html);
    assert!(md.contains("这里才是正文"));
    assert!(!md.contains("热门推荐"));
    assert!(!md.contains("版权所有"));
}

#[test]
fn slice_from_reports_offset_and_continuation() {
    let text: String = ('a'..='z').collect::<String>();
    let (body, start, truncated) = slice_from(&text, 10, 5);
    assert_eq!((body.as_str(), start, truncated), ("klmno", 10, true));

    let (tail, start, truncated) = slice_from(&text, 24, 10);
    assert_eq!((tail.as_str(), start, truncated), ("yz", 24, false));

    let (empty, start, truncated) = slice_from(&text, 999, 5);
    assert!(empty.is_empty());
    assert_eq!(start, 26);
    assert!(!truncated);
}

/// 真实网络冒烟测试(默认忽略,手动执行):
/// `cargo test live_fetch_picks_relevant -- --ignored --nocapture`
#[tokio::test]
#[ignore]
async fn live_fetch_picks_relevant() {
    let page = fetch_page(
        "https://en.wikipedia.org/wiki/Rust_(programming_language)",
        Some(2000),
        None,
        Some("ownership borrow checker"),
    )
    .await
    .expect("抓取失败");
    assert!(page.query_selected, "query 应命中正文");
    assert!(
        page.content.to_ascii_lowercase().contains("borrow"),
        "返回内容应包含相关段落: {}",
        page.content
    );
    println!(
        "原文 {} 字符 → 返回 {} 字符",
        page.total_chars,
        page.content.chars().count()
    );

    // 中文页面:二元组分词同样应命中「所有权」
    let zh = fetch_page(
        "https://zh.wikipedia.org/wiki/Rust_(%E7%BC%96%E7%A8%8B%E8%AF%AD%E8%A8%80)",
        Some(1500),
        None,
        Some("所有权 借用检查"),
    )
    .await
    .expect("中文页面抓取失败");
    println!(
        "中文页: 原文 {} 字符 / 返回 {} 字符 / matched={} / 开头: {}",
        zh.total_chars,
        zh.content.chars().count(),
        zh.query_selected,
        zh.content.chars().take(200).collect::<String>()
    );
    assert!(zh.query_selected, "中文 query 应命中");
    assert!(
        zh.content.contains("所有权") || zh.content.contains("借用"),
        "中文返回内容应相关: {}",
        zh.content
    );

    // GitHub 仓库页:模板导航不应挤掉 README 正文
    let gh = fetch_page(
        "https://github.com/modelcontextprotocol/servers",
        Some(1500),
        None,
        Some("fetch server installation"),
    )
    .await
    .expect("GitHub 页面抓取失败");
    assert!(
        gh.content.to_ascii_lowercase().contains("server"),
        "GitHub 返回内容应包含正文: {}",
        gh.content
    );
}
