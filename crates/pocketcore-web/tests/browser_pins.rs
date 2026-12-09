use std::collections::BTreeMap;
use std::fs;
use std::iter::Peekable;
use std::path::Path;
use std::str::Chars;

const SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];
const REQUIRED: [&str; 3] = ["@axe-core/playwright", "playwright", "playwright-core"];
const FAMILIES: [&str; 3] = ["playwright", "axe", "chromium"];

#[derive(Debug, PartialEq)]
enum Json {
    Object(BTreeMap<String, Json>),
    List(Vec<Json>),
    Text(String),
    Other(String),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(map) => map.get(key),
            _ => None,
        }
    }

    fn text(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Json::Text(t)) => Some(t),
            _ => None,
        }
    }

    fn entries(&self) -> impl Iterator<Item = (&String, &Json)> {
        match self {
            Json::Object(map) => Some(map.iter()),
            _ => None,
        }
        .into_iter()
        .flatten()
    }
}

type Input<'a> = Peekable<Chars<'a>>;

fn next_is(input: &mut Input, wanted: char) -> bool {
    while input.next_if(|c| c.is_whitespace()).is_some() {}
    input.next_if_eq(&wanted).is_some()
}

fn string(input: &mut Input) -> Result<String, String> {
    let mut out = String::new();
    loop {
        match input.next() {
            Some('"') => return Ok(out),
            Some('\\') => match input.next() {
                Some(c @ ('"' | '\\' | '/')) => out.push(c),
                _ => return Err("unsupported escape".to_string()),
            },
            Some(c) => out.push(c),
            None => return Err("open string".to_string()),
        }
    }
}

fn value(input: &mut Input) -> Result<Json, String> {
    if next_is(input, '{') {
        let mut map = BTreeMap::new();
        while !next_is(input, '}') {
            if !next_is(input, '"') {
                return Err("expected a key".to_string());
            }
            let key = string(input)?;
            if !next_is(input, ':') {
                return Err("expected a colon".to_string());
            }
            let item = value(input)?;
            if map.insert(key.clone(), item).is_some() {
                return Err(format!("duplicate key {key}"));
            }
            if !next_is(input, ',') {
                if !next_is(input, '}') {
                    return Err("open object".to_string());
                }
                break;
            }
        }
        Ok(Json::Object(map))
    } else if next_is(input, '[') {
        let mut list = Vec::new();
        while !next_is(input, ']') {
            list.push(value(input)?);
            if !next_is(input, ',') {
                if !next_is(input, ']') {
                    return Err("open list".to_string());
                }
                break;
            }
        }
        Ok(Json::List(list))
    } else if next_is(input, '"') {
        Ok(Json::Text(string(input)?))
    } else {
        let mut word = String::new();
        while let Some(c) = input.next_if(|c| c.is_ascii_alphanumeric() || "+-.".contains(*c)) {
            word.push(c);
        }
        if word.is_empty() {
            return Err("expected a value".to_string());
        }
        Ok(Json::Other(word))
    }
}

fn parse(text: &str) -> Result<Json, String> {
    let mut input = text.chars().peekable();
    let out = value(&mut input)?;
    if input.any(|c| !c.is_whitespace()) {
        return Err("text after the value".to_string());
    }
    Ok(out)
}

fn exact(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn minimum(range: &str) -> Option<[u32; 3]> {
    let mut out = [0; 3];
    let parts: Vec<&str> = range.strip_prefix(">=")?.trim().split('.').collect();
    if parts.len() > 3 {
        return None;
    }
    for (slot, part) in out.iter_mut().zip(parts) {
        *slot = part.parse().ok()?;
    }
    Some(out)
}

fn node_minimum(entry: &Json) -> Option<Result<[u32; 3], String>> {
    let range = entry.get("engines")?.text("node")?;
    Some(minimum(range).ok_or(format!("unreadable engines {range}")))
}

fn manifest_problems(package: &Json, lock: &Json, out: &mut Vec<String>) {
    for (key, _) in package.entries() {
        let brings = key.contains("ependencies") || key == "overrides";
        if brings && !SECTIONS.contains(&key.as_str()) {
            out.push(format!("unexpected key {key}"));
        }
    }
    let empty = Json::Object(BTreeMap::new());
    let packages = lock.get("packages").unwrap_or(&empty);
    let locked = |name: &str| {
        packages
            .get(&format!("node_modules/{name}"))
            .and_then(|e| e.text("version"))
    };
    for section in SECTIONS {
        for (name, wanted) in package.get(section).unwrap_or(&empty).entries() {
            match wanted {
                Json::Text(v) if exact(v) => {
                    if locked(name) != Some(v) {
                        out.push(format!("{name} is not locked at {v}"));
                    }
                }
                _ => out.push(format!("{section} {name} is not exact")),
            }
        }
    }
    for name in REQUIRED {
        let direct = package.get("devDependencies").and_then(|d| d.get(name));
        if direct.is_none() {
            out.push(format!("{name} is not a direct dependency"));
        }
    }
    let root = packages.get("").unwrap_or(&empty);
    for key in ["name", "license", "engines"].into_iter().chain(SECTIONS) {
        if package.get(key) != root.get(key) {
            out.push(format!("lock root {key} differs"));
        }
    }
    if package.get("name") != lock.get("name") {
        out.push("lock name differs".to_string());
    }
    let cores: Vec<&String> = packages
        .entries()
        .map(|(key, _)| key)
        .filter(|key| key.ends_with("node_modules/playwright-core"))
        .collect();
    if cores != ["node_modules/playwright-core"] {
        out.push("expected one playwright-core".to_string());
    }
    if locked("playwright-core") != locked("playwright") {
        out.push("playwright-core differs from playwright".to_string());
    }
    let mut needed = [0; 3];
    for (key, entry) in packages.entries().filter(|(key, _)| !key.is_empty()) {
        if entry.text("version").is_none() || entry.text("license").is_none() {
            out.push(format!("no version or license for {key}"));
        }
        match node_minimum(entry) {
            Some(Ok(v)) => needed = needed.max(v),
            Some(Err(e)) => out.push(e),
            None => {}
        }
    }
    match node_minimum(package) {
        Some(Ok(v)) if v == needed => {}
        Some(Ok(v)) => out.push(format!(
            "engines.node is {v:?}, the locked packages need {needed:?}"
        )),
        Some(Err(e)) => out.push(e),
        None => out.push("engines.node is missing".to_string()),
    }
}

fn notice_problems(notices: &str, lock: &Json, out: &mut Vec<String>) {
    let heading = "## Browser check";
    if notices.lines().filter(|l| l.trim() == heading).count() != 1 {
        out.push("expected one Browser check section".to_string());
    }
    let mut wanted = BTreeMap::new();
    if let Some(packages) = lock.get("packages") {
        for (key, entry) in packages.entries() {
            if let Some(name) = key.strip_prefix("node_modules/") {
                let version = entry.text("version").unwrap_or_default();
                let license = entry.text("license").unwrap_or_default();
                wanted.insert(name.to_string(), format!("{version}: {license}"));
            }
        }
    }
    let count = format!("The {} npm packages", wanted.len());
    if wanted.is_empty() || !notices.contains(&count) {
        out.push("package count differs".to_string());
    }
    let section = notices
        .lines()
        .skip_while(|l| l.trim() != heading)
        .skip(1)
        .take_while(|l| !l.starts_with("## "));
    let mut seen = Vec::new();
    for line in section.filter(|l| l.trim_start().starts_with(['-', '*', '+'])) {
        let Some((name, rest)) = line.strip_prefix("- ").and_then(|l| l.split_once(' ')) else {
            out.push(format!("unreadable notice bullet {line}"));
            continue;
        };
        if seen.contains(&name) {
            out.push(format!("duplicate notice {name}"));
        }
        seen.push(name);
        match wanted.get(name) {
            Some(expected) if expected == rest => {}
            Some(_) => out.push(format!("notice differs for {name}")),
            None => out.push(format!("unknown notice {name}")),
        }
    }
    for name in wanted.keys() {
        if !seen.contains(&name.as_str()) {
            out.push(format!("no notice for {name}"));
        }
    }
}

fn problems(package: &str, lock: &str, notices: &str) -> Vec<String> {
    let (package, lock) = match (parse(package), parse(lock)) {
        (Ok(p), Ok(l)) => (p, l),
        (p, l) => return [p.err(), l.err()].into_iter().flatten().collect(),
    };
    let mut out = Vec::new();
    manifest_problems(&package, &lock, &mut out);
    notice_problems(notices, &lock, &mut out);
    out
}

fn dotted(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.')
        .map(|t| t.trim_matches('.'))
        .filter(|t| t.contains('.'))
}

fn version_claims(readme: &str, own: &str) -> Vec<String> {
    let mut out: Vec<String> = dotted(readme)
        .filter(|t| exact(t) && *t != own)
        .map(str::to_string)
        .collect();
    for sentence in readme.lines().flat_map(|l| l.split(". ")) {
        let lower = sentence.to_lowercase();
        let named = FAMILIES.iter().any(|f| lower.contains(f));
        let major = FAMILIES.iter().any(|f| {
            lower.split(f).skip(1).any(|after| {
                let after = after.strip_prefix("-core").unwrap_or(after);
                after
                    .trim_start_matches([' ', '@', 'v', '`'])
                    .starts_with(|c: char| c.is_ascii_digit())
            })
        });
        if major || (named && dotted(sentence).next().is_some()) {
            out.push(sentence.to_string());
        }
    }
    out
}

fn read(name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::read_to_string(root.join(name)).unwrap()
}

fn real() -> [String; 3] {
    [
        read("scripts/browser/package.json"),
        read("scripts/browser/package-lock.json"),
        read("THIRD_PARTY_NOTICES.md"),
    ]
}

#[test]
fn package_files_and_notices_agree() {
    let [package, lock, notices] = real();
    assert_eq!(problems(&package, &lock, &notices), Vec::<String>::new());
}

#[test]
fn every_check_fails_on_a_broken_input() {
    const PACKAGE: usize = 0;
    const LOCK: usize = 1;
    const NOTICES: usize = 2;
    let private = "\"private\": true,";
    let play = "\"playwright\": \"PW\",";
    let core = "\"node_modules/playwright-core\": {\n      \"version\": \"PW\"";
    let axe = "- axe-core AXE: MPL-2.0\n";
    let cases: &[(usize, &str, &str, &str)] = &[
        (
            PACKAGE,
            play,
            "\"playwright\": \"^PW\",",
            "devDependencies playwright is not exact",
        ),
        (
            PACKAGE,
            play,
            "\"playwright\": \"0.0.1\",",
            "playwright is not locked at 0.0.1",
        ),
        (
            PACKAGE,
            private,
            "\"dependencies\": {\"x\": \"~1.0.0\"},",
            "dependencies x is not exact",
        ),
        (
            PACKAGE,
            private,
            "\"optionalDependencies\": {\"x\": \"1.x\"},",
            "optionalDependencies x is not exact",
        ),
        (
            PACKAGE,
            private,
            "\"peerDependencies\": {\"x\": \">=1\"},",
            "peerDependencies x is not exact",
        ),
        (
            PACKAGE,
            private,
            "\"dependencies\": {\"x\": \"1.0.0\"},",
            "lock root dependencies differs",
        ),
        (
            PACKAGE,
            private,
            "\"overrides\": {},",
            "unexpected key overrides",
        ),
        (
            PACKAGE,
            private,
            "\"bundleDependencies\": [],",
            "unexpected key bundleDependencies",
        ),
        (
            PACKAGE,
            private,
            "\"private\": true, \"private\": true,",
            "duplicate key private",
        ),
        (
            PACKAGE,
            ",\n    \"playwright-core\": \"PW\"",
            "",
            "playwright-core is not a direct dependency",
        ),
        (PACKAGE, ">=22.12.0", ">=20", "engines.node is [20, 0, 0]"),
        (PACKAGE, ">=22.12.0", ">=20", "lock root engines differs"),
        (PACKAGE, ">=22.12.0", "^22", "unreadable engines ^22"),
        (
            PACKAGE,
            "\"node\": \">=22.12.0\"",
            "",
            "engines.node is missing",
        ),
        (
            PACKAGE,
            "pocketcore-browser-check",
            "other",
            "lock root name differs",
        ),
        (
            PACKAGE,
            "pocketcore-browser-check",
            "other",
            "lock name differs",
        ),
        (
            PACKAGE,
            "LicenseRef-Proprietary",
            "MIT",
            "lock root license differs",
        ),
        (
            LOCK,
            "\"node_modules/playwright\": {",
            "\"node_modules/a/node_modules/playwright-core\": {},\n\"node_modules/playwright\": {",
            "expected one playwright-core",
        ),
        (
            LOCK,
            core,
            "\"node_modules/playwright-core\": {\n      \"version\": \"0.0.1\"",
            "playwright-core differs from playwright",
        ),
        (
            LOCK,
            "\">=4\"",
            "\">=30\"",
            "the locked packages need [30, 0, 0]",
        ),
        (LOCK, "\">=4\"", "\"4\"", "unreadable engines 4"),
        (
            LOCK,
            "\"license\": \"MPL-2.0\",",
            "",
            "no version or license for node_modules/@axe-core/playwright",
        ),
        (
            LOCK,
            "\"lockfileVersion\": 3,",
            "\"lockfileVersion\": 3",
            "open object",
        ),
        (
            NOTICES,
            "axe-core AXE",
            "axe-core 0.0.1",
            "notice differs for axe-core",
        ),
        (
            NOTICES,
            "playwright PW: Apache-2.0",
            "playwright PW: MIT",
            "notice differs for playwright",
        ),
        (
            NOTICES,
            axe,
            "- axe-core AXE: MPL-2.0\n- axe-core AXE: MPL-2.0\n",
            "duplicate notice axe-core",
        ),
        (
            NOTICES,
            axe,
            "- axe-core AXE: MPL-2.0\n- left 1.0.0: MIT\n",
            "unknown notice left",
        ),
        (
            NOTICES,
            axe,
            "* axe-core AXE: MPL-2.0\n",
            "unreadable notice bullet *",
        ),
        (
            NOTICES,
            axe,
            "- nonsense\n",
            "unreadable notice bullet - nonsense",
        ),
        (NOTICES, axe, "", "no notice for axe-core"),
        (
            NOTICES,
            "The 4 npm packages",
            "The 5 npm packages",
            "package count differs",
        ),
        (
            NOTICES,
            "## Test ROMs",
            "## Browser check",
            "expected one Browser check section",
        ),
    ];
    let lock = parse(&real()[LOCK]).unwrap();
    let locked = |name: &str| {
        let entry = lock.get("packages").and_then(|p| p.get(name));
        entry.and_then(|e| e.text("version")).unwrap().to_string()
    };
    let pw = locked("node_modules/playwright");
    let axe_version = locked("node_modules/axe-core");
    let fill = |text: &str| text.replace("PW", &pw).replace("AXE", &axe_version);
    for (file, from, to, expected) in cases {
        let (from, to) = (fill(from), fill(to));
        let mut input = real();
        assert!(input[*file].contains(&from), "{from}");
        input[*file] = input[*file].replacen(&from, &to, 1);
        let found = problems(&input[0], &input[1], &input[2]);
        assert!(
            found.iter().any(|p| p.contains(expected)),
            "{expected}: {found:?}"
        );
    }
}

#[test]
fn json_reader_refuses_bad_text() {
    for bad in [
        "",
        "{",
        "[1",
        "\"a",
        "{a:1}",
        "{\"a\" 1}",
        "{} x",
        "\"\\n\"",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    assert_eq!(
        parse("[true, \"\\\"\"]"),
        Ok(Json::List(vec![
            Json::Other("true".to_string()),
            Json::Text("\"".to_string())
        ]))
    );
}

#[test]
fn readme_states_no_browser_package_version() {
    let own = env!("CARGO_PKG_VERSION");
    let readme = read("README.md");
    assert!(readme.contains("playwright"));
    assert_eq!(version_claims(&readme, own), Vec::<String>::new());
    for claim in [
        "Uses version 1.65.0 here",
        "Playwright 1.64 is needed",
        "Install playwright@1 first",
        "It runs axe-core 4 rules",
        "The Chromium build is 156.0",
        "Use `playwright-core` v1",
    ] {
        let changed = format!("{readme}\n{claim}.\n");
        assert!(!version_claims(&changed, own).is_empty(), "{claim}");
    }
}
