use super::*;
fn bin(n: &str) -> Option<P> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .flat_map(|p| ["exe", "cmd", "bat"].map(|s| p.join(format!("{n}.{s}"))))
        .find(|p| p.is_file())
}
pub fn tools() -> Map<String, String> {
    [
        "git", "node", "npm", "python", "py", "php", "composer", "cargo", "rustc", "dotnet",
        "java", "gradle", "flutter", "dart", "go", "docker", "mysql", "ffmpeg", "adb", "winget",
    ]
    .into_iter()
    .filter_map(|k| bin(k).map(|p| (k.to_string(), txt(&p))))
    .collect()
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Fix {
    pub file: P,
    pub from: String,
    pub to: String,
    pub line: usize,
    pub hash: Vec<u8>,
    pub chosen: bool,
    pub reason: String,
}
#[derive(Clone, Serialize, Default)]
pub struct Project {
    pub file: P,
    pub tool: String,
    pub deps: Vec<String>,
    pub absent: Vec<String>,
    pub status: String,
    pub plan: Vec<Vec<String>>,
    pub chosen: bool,
}
#[derive(Clone, Serialize, Default)]
pub struct Report {
    pub projects: Vec<Project>,
    pub fixes: Vec<Fix>,
    pub notes: Vec<String>,
    pub files: usize,
    pub tools: Map<String, String>,
}
fn manifest(s: &str) -> bool {
    matches!(
        s,
        "package.json"
            | "composer.json"
            | "cargo.toml"
            | "pubspec.yaml"
            | "pyproject.toml"
            | "go.mod"
            | "build.gradle"
            | "build.gradle.kts"
            | "pom.xml"
            | "docker-compose.yml"
            | "compose.yaml"
    ) || s.ends_with(".csproj")
        || s.starts_with("requirements") && s.ends_with(".txt")
}
fn source(p: &Path) -> bool {
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
    matches!(
        ext.as_str(),
        "py" | "pyw"
            | "php"
            | "inc"
            | "js"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "jsx"
            | "rs"
            | "go"
            | "java"
            | "cs"
            | "csproj"
            | "cpp"
            | "c"
            | "h"
            | "hpp"
            | "dart"
            | "kt"
            | "kts"
            | "gradle"
            | "ps1"
            | "bat"
            | "cmd"
            | "ahk"
            | "sh"
            | "toml"
            | "ini"
            | "json"
            | "yaml"
            | "yml"
            | "properties"
            | "conf"
            | "config"
            | "xml"
            | "html"
            | "css"
            | "vue"
            | "sql"
            | "env"
            | "cfg"
            | "rb"
            | "lua"
            | "vbs"
            | "svelte"
            | "vb"
            | "swift"
    ) || n.starts_with(".env")
        || n == "dockerfile"
        || manifest(&n)
}
fn skip(p: &Path) -> bool {
    let n = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    matches!(
        n.as_str(),
        ".git"
            | "node_modules"
            | "vendor"
            | "target"
            | "build"
            | "dist"
            | "obj"
            | ".venv"
            | "venv"
            | "__pycache__"
            | ".dart_tool"
            | ".gradle"
            | ".idea"
            | ".cache"
            | ".next"
            | "appdata"
            | "windows"
            | "program files"
            | "program files (x86)"
            | "programdata"
            | "$recycle.bin"
            | "system volume information"
            | "recovery"
            | ".cargo"
            | ".rustup"
            | ".codex"
            | "crossdevice"
            | ".docker"
            | "site-packages"
    ) || n.starts_with("migracion-codex-")
        || n.starts_with("reparacion-codex-")
        || linked(p)
}
pub fn search(l: &Log) -> Vec<P> {
    let mut v = vec![];
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    for c in b'C'..=b'Z' {
        let p = P::from(format!("{}:\\", c as char));
        if unsafe { GetDriveTypeW([c as u16, 58, 92, 0].as_ptr()) } != 3 {
            continue;
        }
        log(
            l,
            bi!(
                "Buscando proyectos en {}",
                "Searching for projects on {}",
                txt(&p)
            ),
        );
        for e in WalkDir::new(&p)
            .into_iter()
            .filter_entry(|e| {
                !e.file_type().is_dir()
                    || !skip(e.path())
                        && (!e
                            .path()
                            .parent()
                            .is_some_and(|p| p == Path::new(r"C:\Users"))
                            || e.path() == user())
            })
            .flatten()
        {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if (manifest(&n)
                || matches!(
                    n.as_str(),
                    "main.py"
                        | "index.php"
                        | "main.rs"
                        | "index.html"
                        | "cmakelists.txt"
                        | "dockerfile"
                )
                || n.ends_with(".sln"))
                && e.file_type().is_file()
            {
                if let Some(d) = e.path().parent() {
                    if safe(d) {
                        v.push(d.into())
                    }
                }
            }
        }
    }
    compact(v)
}
fn args(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}
fn inspect(p: &Path, s: &str, installed: &Map<String, String>) -> Result<Project> {
    let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
    let d = p.parent().unwrap();
    let mut x = Project {
        file: p.into(),
        ..Default::default()
    };
    let mut plan = vec![];
    let (tool, winget) = match n.as_str() {
        "package.json" | "composer.json" => {
            let node = n == "package.json";
            let data: V = serde_json::from_str(s.trim_start_matches('\u{feff}'))?;
            for k in if node {
                ["dependencies", "devDependencies"]
            } else {
                ["require", "require-dev"]
            } {
                if let Some(o) = data[k].as_object() {
                    for (name, v) in o {
                        let req = v.as_str().unwrap_or("");
                        let label = if req.contains("://") {
                            format!("{name} (URL)")
                        } else {
                            format!("{name} {req}")
                        };
                        x.deps.push(label.clone());
                        if name.contains("..")
                            || name.contains(['\\', ':'])
                            || name.starts_with('/')
                        {
                            continue;
                        }
                        if node {
                            let found = d
                                .ancestors()
                                .map(|a| a.join("node_modules").join(name).join("package.json"))
                                .find(|p| p.exists());
                            if let Some(pkg) = found {
                                let val: V =
                                    serde_json::from_slice(&fs::read(pkg)?).unwrap_or_default();
                                let ver = val["version"].as_str().unwrap_or("");
                                if let (Ok(r), Ok(v)) =
                                    (semver::Version::parse(req), semver::Version::parse(ver))
                                {
                                    if r != v {
                                        x.absent.push(format!("{label} (local {ver})"))
                                    }
                                }
                            } else {
                                x.absent.push(label)
                            }
                        } else if name.contains('/') && !d.join("vendor").join(name).exists() {
                            x.absent.push(label)
                        }
                    }
                }
            }
            if node {
                if !d.join("pnpm-lock.yaml").exists()
                    && !d.join("yarn.lock").exists()
                    && !data["packageManager"]
                        .as_str()
                        .is_some_and(|s| !s.starts_with("npm@"))
                {
                    plan.push(args(
                        "npm install --ignore-scripts --no-audit --no-fund --no-save",
                    ))
                }
                ("npm", "OpenJS.NodeJS.LTS")
            } else {
                if !installed.contains_key("php") {
                    x.absent
                        .push(tr("PHP fuera de PATH", "PHP not on PATH").into())
                }
                plan.push(args(
                    "composer install --no-interaction --no-scripts --no-plugins",
                ));
                ("composer", "")
            }
        }
        "cargo.toml" => {
            let t: toml::Value = toml::from_str(s)?;
            for k in ["dependencies", "build-dependencies", "dev-dependencies"] {
                if let Some(o) = t.get(k).and_then(|v| v.as_table()) {
                    for (k, v) in o {
                        x.deps.push(format!(
                            "{k} {}",
                            v.as_str()
                                .or_else(|| v.get("version").and_then(|s| s.as_str()))
                                .unwrap_or("")
                        ));
                        if let Some(path) = v.get("path").and_then(|s| s.as_str()) {
                            if !d.join(path).join("Cargo.toml").exists() {
                                x.absent.push(format!("{k} • {path}"))
                            }
                        }
                    }
                }
            }
            let lock = d
                .ancestors()
                .map(|p| p.join("Cargo.lock"))
                .find(|p| p.is_file());
            if lock.is_none() {
                x.absent
                    .push(tr("Cargo.lock no localizado", "Cargo.lock not found").into())
            }
            plan.push(args(if lock.is_some() {
                "cargo fetch --locked"
            } else {
                "cargo fetch"
            }));
            ("cargo", "Rustlang.Rustup")
        }
        "pubspec.yaml" => {
            let docs = yaml_rust2::YamlLoader::load_from_str(s)?;
            let v = docs.first().context(tr("YAML vacío", "Empty YAML"))?;
            let packages: V = serde_json::from_slice(
                &fs::read(d.join(".dart_tool/package_config.json")).unwrap_or_default(),
            )
            .unwrap_or_default();
            for k in ["dependencies", "dev_dependencies"] {
                if let Some(o) = v[k].as_hash() {
                    for (k, v) in o {
                        let name = k.as_str().unwrap_or("");
                        x.deps
                            .push(format!("{} {}", name, v.as_str().unwrap_or("")));
                        if !packages["packages"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|q| q["name"] == name))
                        {
                            x.absent.push(name.into())
                        }
                    }
                }
            }
            plan.push(args("flutter pub get"));
            ("flutter", "")
        }
        "go.mod" => {
            x.deps = s
                .lines()
                .filter(|x| x.contains(" v"))
                .map(|x| x.trim().into())
                .collect();
            plan.push(args("go mod download"));
            ("go", "GoLang.Go")
        }
        "pom.xml" | "build.gradle" | "build.gradle.kts" => {
            x.deps = s
                .lines()
                .filter(|s| s.contains("implementation") || s.contains("<artifactId>"))
                .map(|s| s.trim().to_owned())
                .collect();
            ("java", "")
        }
        "docker-compose.yml" | "compose.yaml" => {
            x.deps = s
                .lines()
                .filter(|s| s.trim().starts_with("image:"))
                .map(|s| s.trim().to_owned())
                .collect();
            ("docker", "")
        }
        _ if n.ends_with(".csproj") => {
            for cap in Regex::new(r#"PackageReference\s+Include="([^"]+)""#)?.captures_iter(s) {
                x.deps.push(cap[1].into())
            }
            if !d.join("obj/project.assets.json").exists() {
                x.absent.push(
                    tr(
                        "Falta obj/project.assets.json",
                        "Missing obj/project.assets.json",
                    )
                    .into(),
                )
            }
            plan.push(vec!["dotnet".into(), "restore".into(), txt(p)]);
            ("dotnet", "")
        }
        _ => {
            let mut names = Set::new();
            for f in [
                d.join(".venv/Lib/site-packages"),
                d.join("venv/Lib/site-packages"),
            ] {
                for e in fs::read_dir(f).into_iter().flatten().flatten() {
                    let n = e.file_name().to_string_lossy().to_lowercase();
                    if n.ends_with(".dist-info") {
                        names.insert(n.trim_end_matches(".dist-info").replace('_', "-"));
                    }
                }
            }
            let mut reqs = vec![];
            if n == "pyproject.toml" {
                let t: toml::Value = toml::from_str(s)?;
                if let Some(a) = t
                    .get("project")
                    .and_then(|v| v.get("dependencies"))
                    .and_then(|v| v.as_array())
                {
                    reqs.extend(a.iter().filter_map(|v| v.as_str().map(String::from)))
                }
            } else {
                reqs.extend(
                    s.lines()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.starts_with('#'))
                        .map(String::from),
                )
            }
            let re = Regex::new(r"^([a-zA-Z0-9_.-]+)(?:==([a-zA-Z0-9_.-]+))?")?;
            for req in reqs {
                if let Some(cap) = re.captures(&req) {
                    let k = cap[1].to_lowercase().replace('_', "-") + "-";
                    if !names.iter().any(|s| {
                        s.starts_with(&k)
                            && cap
                                .get(2)
                                .is_none_or(|v| s == &format!("{k}{}", v.as_str()))
                    }) {
                        x.absent.push(req.clone())
                    }
                    x.deps.push(
                        req.split(['@', ';', '/'])
                            .next()
                            .unwrap_or("")
                            .trim()
                            .to_owned(),
                    )
                }
            }
            if d.join(".venv").exists() || linked(&d.join(".venv")) {
                x.status=tr("Entorno existente. Revisa su origen o guárdalo aparte antes de crear uno nuevo.", "Existing environment. Check its source or set it aside before creating a new one.").into();
                x.tool = "python".into();
                return Ok(x);
            }
            plan.push(args("python -I -m venv .venv"));
            let mut cmd = args(r".venv\Scripts\python.exe -I -m pip install");
            if n == "pyproject.toml" {
                cmd.push(".".into())
            } else {
                cmd.extend(["-r".into(), txt(p)])
            }
            plan.push(cmd);
            ("python", "Python.Python.3.12")
        }
    };
    x.tool = tool.into();
    if !installed.contains_key(tool) {
        x.status = bi!(
            "No se encuentra {tool} en PATH",
            "Could not find {tool} on PATH"
        );
        if !winget.is_empty() && installed.contains_key("winget") {
            x.plan = vec![args(&format!(
                "winget install --exact --id {winget} --source winget --disable-interactivity"
            ))]
        }
    } else {
        x.status = if x.absent.is_empty() {
            tr(
                "Revisar versiones y entorno",
                "Check versions and environment",
            )
            .into()
        } else {
            bi!(
                "{} sin confirmar localmente",
                "{} not verified locally",
                x.absent.len()
            )
        };
        x.plan = plan
    }
    Ok(x)
}
