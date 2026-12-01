use super::*;

#[test]
fn rejects_corrupted_zip() {
    let errs = validate_pptx(b"PK\x03\x04not-a-real-zip").unwrap_err();
    assert!(!errs.is_empty());
    assert!(errs[0].contains("zip") || errs[0].contains("解包"));
}

#[test]
fn resolves_relationship_targets() {
    assert_eq!(
        resolve_target("ppt", "slides/slide1.xml"),
        "ppt/slides/slide1.xml"
    );
    assert_eq!(
        resolve_target("ppt/slides", "../media/x.png"),
        "ppt/media/x.png"
    );
    assert_eq!(
        resolve_target("ppt", "/ppt/slideMasters/a.xml"),
        "ppt/slideMasters/a.xml"
    );
    assert_eq!(
        rels_base_dir("ppt/slides/_rels/slide1.xml.rels"),
        "ppt/slides"
    );
}

#[test]
fn flags_missing_parts_in_empty_zip() {
    let mut buf = Vec::new();
    {
        let mut w = zip::ZipWriter::new(Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("ppt/slides/slide1.xml", opts).unwrap();
        std::io::Write::write_all(&mut w, b"<p:sld xmlns:p=\"x\"/>").unwrap();
        w.finish().unwrap();
    }
    let errs = validate_pptx(&buf).unwrap_err();
    assert!(errs.iter().any(|e| e.contains("[Content_Types].xml")));
    assert!(errs.iter().any(|e| e.contains("presentation.xml")));
}
