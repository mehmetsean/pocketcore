use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

type Pins = BTreeMap<String, (String, String)>;

fn read(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::read_to_string(root.join(name)).unwrap()
}

fn field(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.trim().trim_end_matches(',').split_once(": ")?;
    Some((
        key.strip_prefix('"')?.strip_suffix('"')?,
        value.strip_prefix('"')?.strip_suffix('"')?,
    ))
}

fn locked(text: &str) -> Pins {
    let mut out = Pins::new();
    let mut name: Option<String> = None;
    for line in text.lines() {
        if line.starts_with("    \"") {
            name = line
                .trim()
                .strip_prefix("\"node_modules/")
                .and_then(|l| l.strip_suffix("\": {"))
                .map(str::to_string);
            if let Some(n) = &name {
                out.insert(n.clone(), Default::default());
            }
        } else if line.starts_with("      \"") {
            if let (Some(n), Some((key, value))) = (&name, field(line)) {
                let pin = out.get_mut(n).unwrap();
                match key {
                    "version" => pin.0 = value.to_string(),
                    "license" => pin.1 = value.to_string(),
                    _ => {}
                }
            }
        }
    }
    out
}

fn direct(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .skip_while(|l| l.trim() != "\"devDependencies\": {")
        .skip(1)
        .take_while(|l| !l.trim().starts_with('}'))
        .map(|l| {
            let (name, version) = field(l).unwrap();
            (name.to_string(), version.to_string())
        })
        .collect()
}

fn noticed(text: &str) -> Pins {
    text.lines()
        .skip_while(|l| *l != "## Browser check")
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .filter_map(|l| l.strip_prefix("- "))
        .map(|l| {
            let (package, license) = l.split_once(": ").unwrap();
            let (name, version) = package.split_once(' ').unwrap();
            (name.to_string(), (version.to_string(), license.to_string()))
        })
        .collect()
}

fn exact(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

#[test]
fn readers_see_drift() {
    let lock = "    \"node_modules/a\": {\n      \"version\": \"1.0.0\",\n      \"license\": \"MIT\",\n    }\n";
    let good = "## Browser check\n- a 1.0.0: MIT\n## Next\n- b 2.0.0: MIT\n";
    assert_eq!(locked(lock), noticed(good));
    assert_ne!(locked(lock), noticed(&good.replace("1.0.0", "1.0.1")));
    assert_ne!(locked(lock), noticed(&good.replace(": MIT", ": ISC")));
    assert!(exact("1.64.1"));
    for range in ["^1.64.1", "~1.64.1", "1.64", "1.x.0", "latest"] {
        assert!(!exact(range), "{range}");
    }
}

#[test]
fn direct_packages_are_exact_and_locked() {
    let wanted = direct(&read("scripts/browser/package.json"));
    let lock = locked(&read("scripts/browser/package-lock.json"));
    for name in ["playwright", "@axe-core/playwright"] {
        assert!(wanted.contains_key(name), "{name}");
    }
    for (name, version) in &wanted {
        assert!(exact(version), "{name} {version}");
        assert_eq!(&lock[name].0, version, "{name}");
    }
}

#[test]
fn notices_match_the_lockfile() {
    let lock = locked(&read("scripts/browser/package-lock.json"));
    assert!(!lock.is_empty());
    for (name, (version, license)) in &lock {
        assert!(!version.is_empty() && !license.is_empty(), "{name}");
    }
    assert_eq!(noticed(&read("THIRD_PARTY_NOTICES.md")), lock);
    let count = format!("The {} npm packages", lock.len());
    assert!(read("THIRD_PARTY_NOTICES.md").contains(&count), "{count}");
}

#[test]
fn readme_states_no_package_version() {
    let readme = read("README.md");
    let lock = locked(&read("scripts/browser/package-lock.json"));
    assert!(!lock.is_empty());
    for (name, (version, _)) in &lock {
        assert!(!readme.contains(version.as_str()), "{name} {version}");
    }
}
