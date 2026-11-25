use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn md_files(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![root.join("README.md")];
    for dir in ["docs", "docs/adr"] {
        for entry in fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "md") {
                out.push(path);
            }
        }
    }
    out
}

fn links(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("](") {
        rest = &rest[i + 2..];
        if let Some(j) = rest.find(')') {
            out.push(rest[..j].to_string());
        }
    }
    out
}

fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

fn has_heading(text: &str, anchor: &str) -> bool {
    text.lines()
        .filter(|l| l.starts_with('#'))
        .any(|l| slug(l.trim_start_matches('#')) == anchor)
}

#[test]
fn slug_rules() {
    assert_eq!(slug(" Honest limits"), "honest-limits");
    assert_eq!(slug("Web demo"), "web-demo");
}

#[test]
fn relative_links_point_at_real_files() {
    let root = root();
    let mut checked = 0;
    for file in md_files(&root) {
        let text = fs::read_to_string(&file).unwrap();
        for link in links(&text) {
            if link.starts_with("http") || link.starts_with("mailto:") {
                continue;
            }
            let (path_part, anchor) = match link.split_once('#') {
                Some((p, a)) => (p, Some(a)),
                None => (link.as_str(), None),
            };
            let target = if path_part.is_empty() {
                file.clone()
            } else {
                file.parent().unwrap().join(path_part)
            };
            assert!(target.exists(), "{}: missing {link}", file.display());
            if let Some(a) = anchor {
                let body = fs::read_to_string(&target).unwrap();
                assert!(
                    has_heading(&body, a),
                    "{}: no heading for {link}",
                    file.display()
                );
            }
            checked += 1;
        }
    }
    assert!(checked >= 3, "checked {checked}");
}

#[test]
fn both_screenshots_are_in_the_readme() {
    let text = fs::read_to_string(root().join("README.md")).unwrap();
    for name in [
        "docs/screenshots/demo-desktop.png",
        "docs/screenshots/demo-phone.png",
    ] {
        assert!(text.contains(&format!("]({name})")), "{name}");
    }
}
