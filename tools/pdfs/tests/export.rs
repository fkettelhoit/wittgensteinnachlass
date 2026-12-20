use std::fs;
use std::process::Command;

#[test]
#[ignore = "requires Pandoc, WeasyPrint, the book fonts and pdftotext"]
fn pdf_keeps_the_notation_and_requires_the_translated_image() {
    let root = std::env::temp_dir().join(format!("nachlass-pdf-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let md = root.join("md-en");
    let math = root.join("math");
    fs::create_dir(&md).unwrap();
    fs::create_dir(&math).unwrap();
    fs::write(
        md.join("Ms-000.md"),
        r#"# Example

### <span class="fac">XVIII-127-2\[1\],[XVIII-127-3\[1\]](3.webp)</span>

The values of ᾱ and α. ~~p = p

<img class="math math-block" src="../math/table-en.svg" alt="FALLBACK">
"#,
    )
    .unwrap();
    let image = math.join("table-en.svg");
    fs::write(
        &image,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="12"><circle cx="6" cy="6" r="4"/></svg>"#,
    )
    .unwrap();

    let mut build = Command::new(env!("CARGO_BIN_EXE_pdfs-nachlass"));
    build
        .args(["--file", "Ms-000.md", "--input"])
        .arg(&md)
        .arg("--output")
        .arg(&root);
    let book = build.output().unwrap();
    assert!(
        book.status.success(),
        "{}",
        String::from_utf8_lossy(&book.stderr)
    );
    let rendered = Command::new("pdftotext")
        .arg("-layout")
        .arg(root.join("Ms-000.pdf"))
        .arg("-")
        .output()
        .unwrap();
    assert!(rendered.status.success());
    let text = String::from_utf8(rendered.stdout).unwrap();
    assert!(!text.contains("FALLBACK"), "{text}");
    for fragment in ["XVIII-127-2[1]", "XVIII-127-3[1]", "and α.", "~~p = p"] {
        assert!(text.contains(fragment), "{text}");
    }

    fs::remove_file(image).unwrap();
    let missing = build.output().unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("table-en.svg"));
    fs::remove_dir_all(root).unwrap();
}
