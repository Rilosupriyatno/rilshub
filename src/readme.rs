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
    /// display title (from "Title — tagline" descriptions), defaults to name
    pub title: String,
    /// bullet list supplied by the user in the publish dialog
    pub features: Vec<String>,
    pub prereq: Vec<String>,
    pub version: Option<String>,
    pub screenshot: Option<String>,
    /// (path, title) of markdown docs under docs/
    pub docs: Vec<(String, String)>,
    /// (command, description) — clap subcommands or package scripts
    pub commands: Vec<(String, String)>,
    pub has_security: bool,
    /// private repos get no public-only badges (stars, contributors, last commit)
    pub private: bool,
    /// project logo path relative to the repo root
    pub logo: Option<String>,
    /// main libraries, in manifest order
    pub deps: Vec<String>,
    /// top-level entries worth listing (dirs end with '/')
    pub layout: Vec<String>,
    /// (OS name, install command) from scripts/install-<os>.* — replaces the generic build step
    pub platforms: Vec<(String, String)>,
}

fn find_platforms(dir: &Path) -> Vec<(String, String)> {
    [
        ("macOS", "scripts/install-macos.sh", "sh scripts/install-macos.sh"),
        ("Windows", "scripts/install-windows.ps1", "powershell -ExecutionPolicy Bypass -File scripts\\install-windows.ps1"),
        ("Linux", "scripts/install-linux.sh", "sh scripts/install-linux.sh"),
    ]
    .iter()
    .filter(|(_, f, _)| dir.join(f).is_file())
    .map(|(os, _, cmd)| (os.to_string(), cmd.to_string()))
    .collect()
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

/// `/// doc` + variant lines of the first `#[derive(Subcommand)]` enum.
fn clap_commands(src: &str, exe: &str) -> Vec<(String, String)> {
    let Some(start) = src.find("#[derive(Subcommand)]") else { return Vec::new() };
    let mut out = Vec::new();
    let mut doc = String::new();
    let mut depth = 0i32;
    for line in src[start..].lines().skip_while(|l| !l.contains("enum ")).skip(1) {
        let t = line.trim();
        if depth == 0 && t == "}" {
            break;
        }
        if depth == 0 {
            if let Some(d) = t.strip_prefix("///") {
                doc = d.trim().to_string();
            } else if t.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                let name: String = t.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                let mut kebab = String::new();
                for (n, c) in name.chars().enumerate() {
                    if c.is_ascii_uppercase() && n > 0 {
                        kebab.push('-');
                    }
                    kebab.push(c.to_ascii_lowercase());
                }
                out.push((format!("{exe} {kebab}"), std::mem::take(&mut doc)));
            }
        }
        depth += t.matches('{').count() as i32 - t.matches('}').count() as i32;
    }
    out
}

fn find_screenshot(dir: &Path) -> Option<String> {
    for sub in ["docs/images", "docs/img", "docs/screenshots", "screenshots", "assets/screenshots", "assets"] {
        let Ok(rd) = std::fs::read_dir(dir.join(sub)) else { continue };
        let mut files: Vec<String> = rd
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| [".png", ".jpg", ".jpeg", ".gif", ".webp"].iter().any(|x| n.to_lowercase().ends_with(x)))
            .filter(|n| sub != "assets" || n.to_lowercase().contains("screenshot"))
            .collect();
        files.sort();
        if let Some(f) = files.first() {
            return Some(format!("{sub}/{f}"));
        }
    }
    None
}

/// Markdown files under docs/ (3 levels), titled by their first `# ` heading.
fn find_docs(dir: &Path) -> Vec<(String, String)> {
    fn walk(root: &Path, rel: &str, depth: usize, out: &mut Vec<(String, String)>) {
        let Ok(rd) = std::fs::read_dir(root.join(rel)) else { return };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let n = e.file_name().to_string_lossy().to_string();
            let path = format!("{rel}/{n}");
            if e.file_type().is_ok_and(|t| t.is_dir()) && depth > 0 && !n.starts_with('.') {
                walk(root, &path, depth - 1, out);
            } else if n.ends_with(".md") {
                let src = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
                let title = src
                    .lines()
                    .find_map(|l| l.strip_prefix("# "))
                    .map(|t| t.trim().to_string())
                    .unwrap_or_else(|| n.trim_end_matches(".md").to_string());
                out.push((path, title));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, "docs", 3, &mut out);
    out.truncate(12);
    out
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
        i.version = field("version");
        let mut bins: Vec<String> = t
            .get("bin")
            .and_then(|b| b.as_array())
            .map(|a| a.iter().filter_map(|b| b.get("name")?.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if bins.is_empty() && dir.join("src/main.rs").exists() {
            bins.push(i.name.clone());
        }
        i.install = if bins.is_empty() { s(&["cargo build --release"]) } else { s(&["cargo install --path ."]) };
        let exe = bins.first().cloned().unwrap_or_else(|| i.name.clone());
        i.commands = read(dir, "src/main.rs").map(|m| clap_commands(&m, &exe)).unwrap_or_default();
        i.run = bins;
        let edition = field("edition");
        let mut rust = "Rust".to_string();
        if let Some(v) = field("rust-version") {
            rust += &format!(" {v}+");
        }
        if let Some(e) = edition {
            rust += &format!(" (edition {e})");
        }
        i.prereq.push(format!("{rust} — pasang lewat [rustup](https://rustup.rs)"));
        i.deps = t.get("dependencies").and_then(|d| d.as_table()).map(|d| d.keys().cloned().collect()).unwrap_or_default();
        i.test = s(&["cargo test"]);
    } else if let Some(src) = read(dir, "package.json") {
        let v: serde_json::Value = serde_json::from_str(&src).unwrap_or_default();
        i.stack = Some("Node.js".into());
        if let Some(n) = v["name"].as_str() {
            i.name = n.into();
        }
        i.description = v["description"].as_str().unwrap_or("").into();
        i.license = v["license"].as_str().map(String::from);
        i.version = v["version"].as_str().map(String::from);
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
        i.prereq.push(match v["engines"]["node"].as_str() {
            Some(n) => format!("Node.js {n}"),
            None => "Node.js (versi LTS)".into(),
        });
        if pm != "npm" {
            i.prereq.push(pm.to_string());
        }
        i.deps = v["dependencies"].as_object().map(|d| d.keys().cloned().collect()).unwrap_or_default();
        if let Some(scripts) = v["scripts"].as_object() {
            for k in ["dev", "start", "build"] {
                if scripts.contains_key(k) {
                    i.run.push(format!("{pm} run {k}"));
                }
            }
            for (k, cmd) in scripts {
                i.commands.push((format!("{pm} run {k}"), format!("`{}`", cmd.as_str().unwrap_or(""))));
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
        let gov = src.lines().find_map(|l| l.strip_prefix("go ")).map(|v| format!(" {}+", v.trim())).unwrap_or_default();
        i.prereq.push(format!("Go{gov}"));
        i.install = s(&["go build ./..."]);
        i.run = s(&["go run ."]);
        i.test = s(&["go test ./..."]);
    } else if let Some(src) = read(dir, "pubspec.yaml") {
        i.stack = Some("Flutter".into());
        if let Some(n) = yaml_field(&src, "name") {
            i.name = n;
        }
        i.description = yaml_field(&src, "description").unwrap_or_default();
        i.prereq.push("Flutter SDK".into());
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
            if let Some(v) = field("requires-python") {
                i.prereq.push(format!("Python {v}"));
            }
        }
        if i.prereq.is_empty() {
            i.prereq.push("Python 3".into());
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

    i.deps.truncate(8);
    // first hit wins: folder order, then file name order
    i.logo = ["assets/", "", "packaging/", "resources/", "images/", "docs/images/", ".github/"]
        .iter()
        .flat_map(|d| ["logo.png", "icon.png", "logo.svg", "icon.svg"].map(|f| format!("{d}{f}")))
        .find(|f| dir.join(f).is_file());
    // "Title — tagline" descriptions give the display title
    i.title = i.name.clone();
    if let Some((t, rest)) = i.description.split_once(" — ").or_else(|| i.description.split_once(" - ")) {
        if !t.is_empty() && t.len() <= 30 && !t.contains('.') {
            i.title = t.trim().to_string();
            let rest = rest.trim();
            let mut c = rest.chars();
            i.description = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        }
    }
    i.screenshot = find_screenshot(dir);
    i.docs = find_docs(dir);
    i.has_security = dir.join("SECURITY.md").is_file();
    i.platforms = find_platforms(dir);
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

fn badge_text(t: &str) -> String {
    t.replace('-', "--").replace('_', "__").replace(' ', "_")
}

fn known_dir(name: &str) -> &'static str {
    match name.trim_end_matches('/') {
        "src" | "lib" | "app" => "kode sumber",
        "docs" | "doc" => "dokumentasi",
        "tests" | "test" | "spec" => "pengujian",
        "assets" | "static" | "public" => "aset (gambar, ikon, berkas statis)",
        "scripts" | "bin" => "skrip pembantu",
        "examples" => "contoh penggunaan",
        "config" => "konfigurasi",
        "migrations" => "migrasi database",
        "components" => "komponen UI",
        "pages" | "routes" => "halaman / rute",
        "cmd" => "titik masuk program",
        "internal" | "pkg" => "paket internal",
        "android" | "ios" | "web" | "macos" | "linux" | "windows" => "kode khusus platform",
        _ => "",
    }
}

fn logo(stack: &str) -> &'static str {
    match stack {
        "Rust" => "rust&color=orange",
        "Node.js" => "nodedotjs&color=339933",
        "Go" => "go&color=00ADD8",
        "Flutter" => "flutter&color=02569B",
        "Python" => "python&color=3776AB",
        _ => "github&color=555",
    }
}

fn badge(alt: &str, label: &str, message: &str, color: &str, extra: &str, link: &str) -> String {
    format!(
        "<a href=\"{link}\"><img alt=\"{alt}\" src=\"https://img.shields.io/badge/{}-{}-{color}?style=for-the-badge{extra}\"></a>",
        badge_text(label),
        badge_text(message)
    )
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|")
}

fn anchor(h: &str) -> String {
    h.to_lowercase().replace(' ', "-")
}

/// Markdown README in Indonesian from a fixed template; empty sections are left out.
pub fn generate(info: &ProjectInfo, full_name: &str) -> String {
    let title = if info.title.is_empty() { &info.name } else { &info.title };
    let owner = full_name.split('/').next().unwrap_or("");
    let folder = full_name.rsplit('/').next().unwrap_or(full_name);
    let gh = format!("https://github.com/{full_name}");

    // sections: (heading, body)
    let mut secs: Vec<(&str, String)> = Vec::new();
    let mut start = String::new();
    code_block(&mut start, &[format!("git clone {gh}.git"), format!("cd {folder}")]);
    if !info.platforms.is_empty() {
        start.push_str("Pasang sesuai sistem operasi:\n\n");
        for (os, cmd) in &info.platforms {
            start.push_str(&format!("**{os}**\n\n"));
            code_block(&mut start, std::slice::from_ref(cmd));
        }
    } else if !info.install.is_empty() {
        start.push_str("Pasang dependensi dan build:\n\n");
        code_block(&mut start, &info.install);
    }
    if !info.features.is_empty() {
        let mut b = String::from("| Fitur | Keterangan |\n| --- | --- |\n");
        for f in &info.features {
            match f.split_once(':') {
                Some((k, v)) => b.push_str(&format!("| **{}** | {} |\n", cell(k.trim()), cell(v.trim()))),
                None => b.push_str(&format!("| **{}** | |\n", cell(f.trim()))),
            }
        }
        secs.push(("Fitur", b));
    }
    if info.stack.is_some() || !info.deps.is_empty() {
        let mut b = String::new();
        if let Some(s) = &info.stack {
            b.push_str(&format!("- **Bahasa / platform:** {s}\n"));
        }
        if !info.deps.is_empty() {
            let d: Vec<String> = info.deps.iter().map(|d| format!("`{d}`")).collect();
            b.push_str(&format!("- **Pustaka utama:** {}\n", d.join(", ")));
        }
        secs.push(("Teknologi", b));
    }
    if !info.prereq.is_empty() {
        let mut b: String = info.prereq.iter().map(|p| format!("- {p}\n")).collect();
        b.push_str("- Git\n");
        secs.push(("Prasyarat", b));
    }
    secs.push(("Memulai", start));
    if !info.run.is_empty() || !info.commands.is_empty() {
        let mut b = String::new();
        if !info.run.is_empty() {
            code_block(&mut b, &info.run);
        }
        if !info.commands.is_empty() {
            b.push_str("<details>\n<summary>Semua perintah</summary>\n\n| Perintah | Keterangan |\n| --- | --- |\n");
            for (c, d) in &info.commands {
                b.push_str(&format!("| `{c}` | {} |\n", cell(d)));
            }
            b.push_str("\n</details>\n");
        }
        secs.push(("Penggunaan", b));
    }
    if !info.test.is_empty() {
        let mut b = String::new();
        code_block(&mut b, &info.test);
        secs.push(("Pengujian", b));
    }
    if !info.layout.is_empty() {
        let mut b = String::new();
        for l in &info.layout {
            match known_dir(l) {
                "" => b.push_str(&format!("- `{l}`\n")),
                d => b.push_str(&format!("- `{l}` — {d}\n")),
            }
        }
        secs.push(("Struktur Proyek", b));
    }
    if !info.docs.is_empty() {
        secs.push(("Dokumentasi", info.docs.iter().map(|(p, t)| format!("- [{t}]({p})\n")).collect()));
    }
    secs.push((
        "Kontribusi",
        "Kontribusi sangat diterima:\n\n1. Fork repo ini\n2. Buat branch fitur: `git checkout -b fitur-baru`\n3. Commit perubahan: `git commit -m \"Tambah fitur baru\"`\n4. Push branch: `git push origin fitur-baru`\n5. Buka pull request\n".into(),
    ));
    if info.has_security {
        secs.push(("Keamanan", "Temukan celah keamanan? Laporkan secara pribadi sesuai [SECURITY.md](SECURITY.md), jangan lewat issue publik.\n".into()));
    }
    let year = chrono::Local::now().format("%Y");
    secs.push((
        "Lisensi",
        match &info.license {
            Some(l) => format!("Dirilis di bawah lisensi **{l}**.\n\n© {year} {owner}\n"),
            None => format!("© {year} {owner}. Hak cipta dilindungi.\n"),
        },
    ));

    // header
    let mut o = String::from("<div align=\"center\">\n\n");
    if let Some(l) = &info.logo {
        o.push_str(&format!("<img src=\"{l}\" alt=\"{title}\" width=\"128\">\n\n"));
    }
    o.push_str(&format!("# {title}\n\n"));
    if !info.description.is_empty() {
        o.push_str(&format!("**{}**\n\n", info.description));
    }
    let mut badges = Vec::new();
    if let Some(s) = &info.stack {
        badges.push(badge(s, "dibangun dengan", s, "informational", &format!("&logo={}&logoColor=white", logo(s).split('&').next().unwrap_or("")), &gh));
    }
    if !info.platforms.is_empty() {
        let os: Vec<&str> = info.platforms.iter().map(|(o, _)| o.as_str()).collect();
        badges.push(badge("Platform", "platform", &os.join(" %7C "), "555555", "", &format!("{gh}#memulai")));
    }
    if let Some(v) = &info.version {
        badges.push(badge("Versi", "versi", v, "2f6feb", "", &format!("{gh}/releases")));
    }
    if let Some(l) = &info.license {
        badges.push(badge("Lisensi", "lisensi", l, "blue", "", &format!("{gh}#lisensi")));
    }
    if !info.private {
        badges.push(format!("<a href=\"{gh}/commits\"><img alt=\"Commit terakhir\" src=\"https://img.shields.io/github/last-commit/{full_name}?style=for-the-badge\"></a>"));
    }
    o.push_str(&badges.join("\n"));
    o.push_str("\n\n");
    let nav: Vec<String> = ["Memulai", "Fitur", "Penggunaan", "Dokumentasi", "Kontribusi", "Lisensi"]
        .iter()
        .filter(|h| secs.iter().any(|(s, _)| s == *h))
        .map(|h| format!("**[{h}](#{})**", anchor(h)))
        .collect();
    o.push_str(&nav.join(" · "));
    o.push_str("\n\n");
    if let Some(sc) = &info.screenshot {
        o.push_str(&format!("<img src=\"{sc}\" alt=\"Tampilan {title}\" width=\"900\">\n\n"));
    }
    o.push_str("</div>\n\n---\n\n");
    if let Some(v) = &info.version {
        o.push_str(&format!("> **Versi saat ini: {v}.**\n\n"));
    }
    for (h, b) in &secs {
        o.push_str(&format!("## {h}\n\n{}\n\n", b.trim_end()));
    }
    if !info.private {
        o.push_str(&format!(
            "<div align=\"center\">\n\n<a href=\"https://star-history.com/#{full_name}&Date\"><img alt=\"Riwayat bintang\" src=\"https://api.star-history.com/svg?repos={full_name}&type=Date\" width=\"600\"></a>\n\n**Kontributor**\n\n<a href=\"{gh}/graphs/contributors\"><img alt=\"Kontributor\" src=\"https://contrib.rocks/image?repo={full_name}\"></a>\n\n</div>\n"
        ));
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
            ..Default::default()
        };
        let md = generate(&i, "Owner/ghm");
        assert!(md.contains("# ghm\n"));
        assert!(md.contains("Multi akun"));
        assert!(md.contains("git clone https://github.com/Owner/ghm.git"));
        assert!(md.contains("## Memulai") && md.contains("cargo install --path ."));
        assert!(md.contains("## Pengujian") && md.contains("cargo test"));
        assert!(md.contains("## Lisensi") && md.contains("MIT"));
        assert!(md.contains("`src/`"));
    }

    #[test]
    fn generate_omits_empty_sections() {
        let i = ProjectInfo { name: "x".into(), ..Default::default() };
        let md = generate(&i, "o/x");
        assert!(!md.contains("## Pengujian"));
        assert!(!md.contains("## Fitur"));
    }

    #[test]
    fn rust_title_tagline_bins_prereq_and_deps() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Cargo.toml", "[package]\nname = \"rilshub\"\nedition = \"2024\"\ndescription = \"RilsHub — aplikasi GitHub ringan.\"\n\n[[bin]]\nname = \"ghm\"\npath = \"src/main.rs\"\n\n[dependencies]\nclap = \"4\"\neframe = { version = \"0.29\" }\n");
        write(d.path(), "src/main.rs", "fn main(){}");
        let i = detect(d.path());
        assert_eq!(i.title, "RilsHub");
        assert_eq!(i.description, "Aplikasi GitHub ringan.");
        assert_eq!(i.run, vec!["ghm".to_string()]);
        assert!(i.prereq.iter().any(|p| p.contains("Rust") && p.contains("2024")), "{:?}", i.prereq);
        assert_eq!(i.deps, vec!["clap".to_string(), "eframe".to_string()]);
    }

    #[test]
    fn generate_is_professional() {
        let i = ProjectInfo {
            name: "rilshub".into(),
            title: "RilsHub".into(),
            description: "Aplikasi GitHub ringan.".into(),
            stack: Some("Rust".into()),
            features: vec!["Dua akun sekaligus".into()],
            prereq: vec!["Rust 1.85+".into()],
            deps: vec!["clap".into()],
            install: vec!["cargo install --path .".into()],
            license: Some("MIT".into()),
            layout: vec!["src/".into(), "docs/".into()],
            logo: Some("assets/icon.png".into()),
            ..Default::default()
        };
        let md = generate(&i, "Owner/rilshub");
        assert!(md.starts_with("<div align=\"center\">\n\n<img src=\"assets/icon.png\""), "{md}");
        assert!(md.contains("# RilsHub\n"));
        assert!(md.contains("img.shields.io/badge/lisensi-MIT"));
        assert!(md.contains("[Fitur](#fitur)"));
        assert!(md.contains("## Fitur") && md.contains("Dua akun sekaligus"));
        assert!(md.contains("## Prasyarat\n\n- Rust 1.85+"));
        assert!(md.contains("`clap`"));
        assert!(md.contains("`src/` — kode sumber"));
        assert!(md.contains("## Kontribusi"));
        assert!(md.contains("Dirilis di bawah lisensi **MIT**"));
        assert!(md.contains("Owner"));
    }

    #[test]
    fn detects_version_screenshot_docs_and_clap_commands() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Cargo.toml", "[package]\nname = \"t\"\nversion = \"0.3.1\"\n");
        write(d.path(), "src/main.rs", "#[derive(Subcommand)]\nenum Cmd {\n    /// Periksa semua repo\n    Doctor,\n    /// Ikat organisasi\n    BindOrg { org: String },\n}\n");
        write(d.path(), "docs/images/window.png", "x");
        write(d.path(), "docs/guide/setup.md", "intro\n# Panduan Setup\n");
        write(d.path(), "SECURITY.md", "x");
        let i = detect(d.path());
        assert_eq!(i.version.as_deref(), Some("0.3.1"));
        assert_eq!(i.screenshot.as_deref(), Some("docs/images/window.png"));
        assert_eq!(i.docs, vec![("docs/guide/setup.md".to_string(), "Panduan Setup".to_string())]);
        assert_eq!(i.commands, vec![
            ("t doctor".to_string(), "Periksa semua repo".to_string()),
            ("t bind-org".to_string(), "Ikat organisasi".to_string()),
        ]);
        assert!(i.has_security);
    }

    #[test]
    fn node_scripts_become_commands() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "package.json", r#"{"name":"w","scripts":{"dev":"vite","lint":"eslint ."}}"#);
        let i = detect(d.path());
        assert!(i.commands.contains(&("npm run lint".to_string(), "`eslint .`".to_string())), "{:?}", i.commands);
    }

    #[test]
    fn generate_kiri_style_parts() {
        let i = ProjectInfo {
            name: "t".into(),
            title: "T".into(),
            version: Some("0.3.1".into()),
            screenshot: Some("docs/images/window.png".into()),
            features: vec!["Multi akun: dua akun sekaligus".into(), "Ringan".into()],
            commands: vec![("t doctor".into(), "Periksa".into()), ("t cred".into(), "get | store".into())],
            docs: vec![("docs/a.md".into(), "Panduan".into())],
            has_security: true,
            ..Default::default()
        };
        let md = generate(&i, "Owner/t");
        assert!(md.contains("style=for-the-badge"));
        assert!(md.contains("img.shields.io/badge/versi-0.3.1"));
        assert!(md.contains("<img src=\"docs/images/window.png\""));
        assert!(md.contains("**[Memulai](#memulai)** · "), "nav bar: {md}");
        assert!(md.contains("> **Versi saat ini: 0.3.1.**"));
        assert!(md.contains("| **Multi akun** | dua akun sekaligus |"));
        assert!(md.contains("| **Ringan** | |"));
        assert!(md.contains("<summary>Semua perintah</summary>") && md.contains("| `t doctor` | Periksa |"));
        assert!(md.contains("| `t cred` | get \\| store |"), "pipes escaped in table cells");
        assert!(md.contains("## Dokumentasi") && md.contains("[Panduan](docs/a.md)"));
        assert!(md.contains("## Keamanan") && md.contains("SECURITY.md"));
        assert!(md.contains("api.star-history.com") && md.contains("contrib.rocks/image?repo=Owner/t"));
        assert!(!md.contains("## Daftar Isi"));
    }

    #[test]
    fn finds_logo_in_common_asset_folders() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "packaging/icon.png", "x");
        assert_eq!(detect(d.path()).logo.as_deref(), Some("packaging/icon.png"));
        write(d.path(), "assets/logo.svg", "x");
        assert_eq!(detect(d.path()).logo.as_deref(), Some("assets/logo.svg"), "assets/ wins over packaging/");
    }

    #[test]
    fn detects_per_os_install_scripts() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "Cargo.toml", "[package]\nname = \"t\"\n");
        write(d.path(), "scripts/install-windows.ps1", "x");
        write(d.path(), "scripts/install-macos.sh", "x");
        write(d.path(), "scripts/install-linux.sh", "x");
        let i = detect(d.path());
        assert_eq!(i.platforms, vec![
            ("macOS".to_string(), "sh scripts/install-macos.sh".to_string()),
            ("Windows".to_string(), "powershell -ExecutionPolicy Bypass -File scripts\\install-windows.ps1".to_string()),
            ("Linux".to_string(), "sh scripts/install-linux.sh".to_string()),
        ]);
        assert!(detect(tempfile::tempdir().unwrap().path()).platforms.is_empty());
    }

    #[test]
    fn generate_per_os_install_and_platform_badge() {
        let i = ProjectInfo {
            name: "t".into(),
            install: vec!["cargo install --path .".into()],
            platforms: vec![("macOS".into(), "sh scripts/install-macos.sh".into()), ("Linux".into(), "sh scripts/install-linux.sh".into())],
            ..Default::default()
        };
        let md = generate(&i, "Owner/t");
        assert!(md.contains("img.shields.io/badge/platform-macOS_%7C_Linux-"), "{md}");
        assert!(md.contains("**macOS**\n\n```sh\nsh scripts/install-macos.sh\n```"), "{md}");
        assert!(md.contains("**Linux**\n\n```sh\nsh scripts/install-linux.sh\n```"), "{md}");
        assert!(!md.contains("Pasang dependensi dan build:"), "per-OS scripts replace the generic build step");
    }
}
