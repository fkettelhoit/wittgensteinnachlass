//! Exercise the actual Git history check and the assembly of a work, without Ollama.
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

struct Fixture(PathBuf);

const DE: &str = "md/Ms-123.md";
const EN: &str = "md-en/Ms-123.md";
const WORK: &str = "md-en/W-T.md";
const HEADING: &str = "# Ms-123\n\n### <span class=\"fac\">[1\\[1\\]](scan)</span>\n\n";

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("nachlass-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let f = Self(dir);
        for folder in ["md", "md-en", "overrides", "graphics"] {
            fs::create_dir(f.0.join(folder)).unwrap();
        }
        f.git(&["init", "-q"]);
        f.write(DE, &format!("{HEADING}Der Kreis ist klein.\n"));
        f.write(EN, &format!("{HEADING}The circle is small.\n"));
        f
    }

    fn git(&self, args: &[&str]) {
        let result = Command::new("git")
            .current_dir(&self.0)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
    }

    fn commit(&self) {
        self.git(&["add", "."]);
        self.git(&["commit", "-qm", "Fixture"]);
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).unwrap()
    }

    fn index_work(&self) {
        self.write(
            "md/all.md",
            "### [Ms-123](Ms-123.md)\n\n### [Test](W-T.md)\n",
        );
    }

    fn run(&self, action: &str, error: Option<&str>) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_translate-nachlass"));
        cmd.current_dir(&self.0)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .arg(action)
            .arg("--input")
            .arg(self.0.join("md"));
        if action == "translate" {
            cmd.args(["--no-glossary", "--auto-fix-only", "--output"]);
        } else {
            cmd.arg("--translated");
        }
        let result = cmd.arg(self.0.join("md-en")).output().unwrap();
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(result.status.success(), error.is_none(), "{log}");
        if let Some(message) = error {
            assert!(log.contains(message), "{log}");
        }
    }

    fn review(&self) {
        let hash = |p| format!("{:x}", Sha256::digest(self.read(p).as_bytes()));
        let entry = serde_json::json!([{
            "document": "Ms-123.md", "german": hash(DE), "english": hash(EN)
        }]);
        self.write("overrides/reviewed.json", &entry.to_string());
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn review_survives_a_german_only_commit_but_never_skips_quality_checks() {
    let f = Fixture::new("review");
    f.commit();
    let original = f.read(EN);
    f.write(DE, &format!("{HEADING}Der Kreis ist klein!\n"));
    f.commit();
    f.run("check", Some("STALE"));
    f.review();
    f.run("check", None);
    f.run("translate", None);
    assert_eq!(original, f.read(EN));
    f.write(EN, &format!("{original}\n"));
    f.run("check", Some("STALE"));
    f.write(EN, &format!("{HEADING}The circle is \"small\".\n"));
    f.review();
    f.run("check", Some("QUALITY"));
}

#[test]
fn a_german_selection_can_renumber_but_cannot_rewrite_or_invent_its_source() {
    let f = Fixture::new("selection");
    for path in [DE, EN] {
        f.write(
            path,
            &format!(
                "{}\n<span class=\"series-number\">a44</span>\n",
                f.read(path)
            ),
        );
    }
    let work = "# Test\n\n### [Ms-123](/ms-123/#1.1)\n\n\
                <span class=\"series-number\">42</span> Der Kreis ist klein.\n";
    f.write("md/W-T.md", work);
    f.index_work();
    f.run("translate", None);
    f.run("check", None);
    f.write("md/W-T.md", &work.replace("klein", "groß"));
    f.run("check", Some("differs from Ms-123#1.1"));
    f.write("md/W-T.md", &work.replace("#1.1", "#1.2"));
    f.run("check", Some("missing Ms-123#1.2"));
}

#[test]
fn check_requires_both_editions_of_each_work_and_part() {
    let f = Fixture::new("work-files");
    f.index_work();
    f.write("md/W-T.md", "# Test\n\n- [Part](/w-t-1/)\n");
    f.write(
        "md/W-T-1.md",
        "# Part\n\n### [Ms-123](/ms-123/#1.1)\n\nDer Kreis ist klein.\n",
    );
    f.review();
    f.run("translate", None);
    f.run("check", None);

    for path in [WORK, "md-en/W-T-1.md"] {
        fs::remove_file(f.0.join(path)).unwrap();
        f.run(
            "check",
            Some(&format!("WORK-FILE-MISSING {}", f.0.join(path).display())),
        );
        assert!(!f.0.join(path).exists());
        f.run("translate", None);
        f.run("check", None);
    }

    f.write("md-en/W-Old.md", "# Obsolete work\n");
    f.run("check", Some("md/W-Old.md"));
}

#[test]
fn a_work_inherits_the_image_when_a_translation_is_added_changed_or_removed() {
    let f = Fixture::new("image");
    let drawing = "\n\n![](../graphics/shared.svg)\n\n![](../graphics/source.svg)\n";
    for path in [DE, EN] {
        f.write(path, &format!("{}{drawing}", f.read(path).trim_end()));
    }
    f.index_work();
    f.write(
        "md/W-T.md",
        &format!("# Test\n\n### [Ms-123](/ms-123/#1.1)\n\nDer Kreis ist klein.{drawing}"),
    );
    for name in ["shared", "source", "one", "two"] {
        f.write(&format!("graphics/{name}.svg"), "<svg/>");
    }
    let manifest = "overrides/images.json";
    for name in ["source", "one", "two", "source"] {
        let entries = if name == "source" {
            serde_json::json!([])
        } else {
            serde_json::json!([{"source":"graphics/source.svg", "english":format!("graphics/{name}.svg")}])
        };
        f.write(manifest, &entries.to_string());
        f.run("translate", None);
        f.run("check", None);
        let tail = drawing.replace("source.svg", &format!("{name}.svg"));
        for path in [EN, WORK] {
            assert!(f
                .read(path)
                .ends_with(&format!("The circle is small.{tail}")));
        }
        assert!(f.read(DE).ends_with(drawing));
        f.commit();
    }
    f.review();
    fs::remove_file(f.0.join("graphics/shared.svg")).unwrap();
    for action in ["check", "verify"] {
        f.run(
            action,
            Some("missing or invalid image ../graphics/shared.svg"),
        );
    }
}
