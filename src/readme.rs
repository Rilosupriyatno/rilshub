//! Standalone README generator: reads project manifests, fills a fixed template. No AI.
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProjectInfo {
    pub name: String,
    pub description: String,
    /// "Rust", "Node.js", "Go", "Flutter", "Python"
    pub stack: Option<String>,
    pub install: Vec<String>,
    pub run: Vec<String>,
    pub test: Vec<String>,
    pub license: Option<String>,
    /// top-level entries worth listing (dirs end with '/')
    pub layout: Vec<String>,
}

fn read(dir: &Path, f: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(f)).ok()
}

/// `key: value` from a simple YAML file (top level only).
fn yaml_field(src: &str, key: &str) -> Option<String> {
    src.lines()
        .find_map(|l| l.strip_prefix(&format!("{key}:")))
        .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
        .filter(|v| !v.is_empty())
}

pub fn detect(dir: &Path) -> ProjectInfo {
    let folder = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut i = ProjectInfo { name: folder, ..Default::default() };
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();

    if let Some(src) = read(dir, "Cargo.toml") {
        let t: toml::Table = src.parse().unwrap_or_default();
        let pkg = t.get("package").and_then(|p| p.as_table());
        let field = |k: &str| pkg.and_then(|p| p.get(k)).and_then(|v| v.as_str()).map(String::from);
        i.stack = Some("Rust".into());
        if let Some(n) = field("name") {
            i.name = n;
        }
        i.description = field("description").unwrap_or_default();
        i.license = field("license");
        let bin = dir.join("src/main.rs").exists() || t.contains_key("bin");
        i.install = if bin { s(&["cargo install --path ."]) } else { s(&["cargo build --release"]) };
        if bin {
            i.run = vec![format!("cargo run --release"), i.name.clone()];
        }
        i.test = s(&["cargo test"]);
    } else if let Some(src) = read(dir, "package.json") {
        let v: serde_json::Value = serde_json::from_str(&src).unwrap_or_default();
        i.stack = Some("Node.js".into());
        if let Some(n) = v["name"].as_str() {
            i.name = n.into();
        }
        i.description = v["description"].as_str().unwrap_or("").into();
        i.license = v["license"].as_str().map(String::from);
        let pm = if dir.join("pnpm-lock.yaml").exists() {
            "pnpm"
        } else if dir.join("yarn.lock").exists() {
            "yarn"
        } else if dir.join("bun.lockb").exists() || dir.join("bun.lock").exists() {
            "bun"
        } else {
            "npm"
        };
        i.install = vec![format!("{pm} install")];
        if let Some(scripts) = v["scripts"].as_object() {
            for k in ["dev", "start", "build"] {
                if scripts.contains_key(k) {
                    i.run.push(format!("{pm} run {k}"));
                }
            }
            if scripts.contains_key("test") {
                i.test.push(format!("{pm} test"));
            }
        }
    } else if let Some(src) = read(dir, "go.mod") {
        i.stack = Some("Go".into());
        if let Some(m) = src.lines().find_map(|l| l.strip_prefix("module ")) {
            i.name = m.trim().rsplit('/').next().unwrap_or(m).to_string();
        }
        i.install = s(&["go build ./..."]);
        i.run = s(&["go run ."]);
        i.test = s(&["go test ./..."]);
    } else if let Some(src) = read(dir, "pubspec.yaml") {
        i.stack = Some("Flutter".into());
        if let Some(n) = yaml_field(&src, "name") {
            i.name = n;
        }
        i.description = yaml_field(&src, "description").unwrap_or_default();
        i.install = s(&["flutter pub get"]);
        i.run = s(&["flutter run"]);
        i.test = s(&["flutter test"]);
    } else if dir.join("pyproject.toml").exists() || dir.join("requirements.txt").exists() {
        i.stack = Some("Python".into());
        if let Some(src) = read(dir, "pyproject.toml") {
            let t: toml::Table = src.parse().unwrap_or_default();
            let p = t.get("project").and_then(|p| p.as_table());
            let field = |k: &str| p.and_then(|p| p.get(k)).and_then(|v| v.as_str()).map(String::from);
            if let Some(n) = field("name") {
                i.name = n;
            }
            i.description = field("description").unwrap_or_default();
        }
        i.install = if dir.join("requirements.txt").exists() {
            s(&["pip install -r requirements.txt"])
        } else {
            s(&["pip install ."])
        };
        if dir.join("tests").is_dir() {
            i.test = s(&["pytest"]);
        }
    }

    if i.license.is_none() {
        let lic = ["LICENSE", "LICENSE.md", "LICENSE.txt"].iter().find_map(|f| read(dir, f));
        i.license = lic.and_then(|l| {
            let first = l.lines().find(|x| !x.trim().is_empty())?.trim().to_string();
            Some(if first.contains("MIT") { "MIT".into() } else { first })
        });
    }

    const SKIP: &[&str] = &["node_modules", "target", "build", "dist", "vendor", "venv", "__pycache__"];
    let mut layout: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let is_dir = e.file_type().ok()?.is_dir();
            (!n.starts_with('.') && !SKIP.contains(&n.as_str()) && is_dir).then(|| format!("{n}/"))
        })
        .collect();
    layout.sort();
    i.layout = layout;
    i
}

fn code_block(out: &mut String, cmds: &[String]) {
    out.push_str("```sh\n");
    for c in cmds {
        out.push_str(c);
        out.push('\n');
    }
    out.push_str("```\n\n");
}

/// Markdown README in Indonesian from a fixed template; empty sections are left out.
pub fn generate(info: &ProjectInfo, full_name: &str) -> String {
    let mut o = format!("# {}\n\n", info.name);
    if !info.description.is_empty() {
        o.push_str(&format!("{}\n\n", info.description));
    }
    if let Some(s) = &info.stack {
        o.push_str(&format!("Dibangun dengan **{s}**.\n\n"));
    }
    o.push_str("## Memulai\n\n");
    let folder = full_name.rsplit('/').next().unwrap_or(full_name);
    code_block(&mut o, &[format!("git clone https://github.com/{full_name}.git"), format!("cd {folder}")]);
    if !info.install.is_empty() {
        o.push_str("## Instalasi\n\n");
        code_block(&mut o, &info.install);
    }
    if !info.run.is_empty() {
        o.push_str("## Menjalankan\n\n");
        code_block(&mut o, &info.run);
    }
    if !info.test.is_empty() {
        o.push_str("## Pengujian\n\n");
        code_block(&mut o, &info.test);
    }
    if !info.layout.is_empty() {
        o.push_str("## Struktur\n\n");
        for l in &info.layout {
            o.push_str(&format!("- `{l}`\n"));
        }
        o.push('\n');
    }
    if let Some(l) = &info.license {
        o.push_str(&format!("## Lisensi\n\n{l}\n"));
    }
    o.trim_end().to_string() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(d: &Path, f: &str, s: &str) {
        if let Some(p) = Path::new(f).parent() {
            std::fs::create_dir_all(d.join(p)).unwrap();
        }
        std::fs::write(d.join(f), s).unwrap();
    }

    #[test]
    fn detects_rust_binary() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Cargo.toml", "[package]\nname = \"ghm\"\ndescription = \"Multi akun GitHub\"\nlicense = \"MIT\"\n");
        write(d.path(), "src/main.rs", "fn main(){}");
        let i = detect(d.path());
        assert_eq!(i.name, "ghm");
        assert_eq!(i.description, "Multi akun GitHub");
        assert_eq!(i.stack.as_deref(), Some("Rust"));
        assert!(i.install.iter().any(|c| c == "cargo install --path ."));
        assert!(i.test.iter().any(|c| c == "cargo test"));
        assert_eq!(i.license.as_deref(), Some("MIT"));
        assert!(i.layout.contains(&"src/".to_string()));
    }

    #[test]
    fn detects_node_scripts() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "package.json", r#"{"name":"web","description":"Toko","scripts":{"dev":"vite","test":"vitest"}}"#);
        write(d.path(), "pnpm-lock.yaml", "");
        let i = detect(d.path());
        assert_eq!(i.stack.as_deref(), Some("Node.js"));
        assert_eq!(i.install, vec!["pnpm install"]);
        assert!(i.run.contains(&"pnpm run dev".to_string()));
        assert!(i.test.contains(&"pnpm test".to_string()));
    }

    #[test]
    fn unknown_project_uses_folder_name() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("my-notes");
        std::fs::create_dir(&p).unwrap();
        write(&p, "node_modules/x", "");
        write(&p, ".env", "SECRET=1");
        let i = detect(&p);
        assert_eq!(i.name, "my-notes");
        assert_eq!(i.stack, None);
        assert!(i.layout.is_empty(), "hidden and vendored entries are not listed: {:?}", i.layout);
    }

    #[test]
    fn generate_has_title_sections_and_clone_url() {
        let i = ProjectInfo {
            name: "ghm".into(),
            description: "Multi akun".into(),
            stack: Some("Rust".into()),
            install: vec!["cargo install --path .".into()],
            run: vec!["ghm".into()],
            test: vec!["cargo test".into()],
            license: Some("MIT".into()),
            layout: vec!["src/".into()],
        };
        let md = generate(&i, "Owner/ghm");
        assert!(md.starts_with("# ghm\n"));
        assert!(md.contains("Multi akun"));
        assert!(md.contains("git clone https://github.com/Owner/ghm.git"));
        assert!(md.contains("## Instalasi") && md.contains("cargo install --path ."));
        assert!(md.contains("## Pengujian") && md.contains("cargo test"));
        assert!(md.contains("## Lisensi") && md.contains("MIT"));
        assert!(md.contains("`src/`"));
    }

    #[test]
    fn generate_omits_empty_sections() {
        let i = ProjectInfo { name: "x".into(), ..Default::default() };
        let md = generate(&i, "o/x");
        assert!(!md.contains("## Pengujian"));
        assert!(!md.contains("## Lisensi"));
    }
}
