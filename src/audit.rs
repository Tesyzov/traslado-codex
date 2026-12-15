include!("project.rs");

fn paths(roots: &[P], p: &Path, text: &str, m: &Pairs, re: &Regex, out: &mut Vec<Fix>) {
    let mut seen = Set::new();
    let mut digest = None;
    for (i, line) in text.lines().enumerate() {
        if line.len() > 32768
            || ["//", "#", "/*", "* ", "-- "]
                .iter()
                .any(|s| line.trim_start().starts_with(*s))
        {
            continue;
        }
        for mat in re.find_iter(line) {
            let raw = mat.as_str().trim_end_matches([' ', ')', ',', ';', '}']);
            if raw.len() < 4
                || raw.contains(['$', '%', '*', '{', '}', '+', '|', '?'])
                || !seen.insert(raw.to_string())
            {
                continue;
            }
            let old = clean(&raw.replace("\\\\", "\\"));
            if !old.is_absolute()
                || old
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                continue;
            }
            let new = translate(&old, m);
            let changed = key(&new) != key(&old);
            let exists = old.exists();
            if !changed && exists && roots.iter().any(|r| under(&old, r)) {
                continue;
            }
            let sep = if raw.contains("\\\\") {
                "\\\\"
            } else if raw.contains('/') {
                "/"
            } else {
                "\\"
            };
            let target = txt(&new).replace('\\', sep);
            let reason = if !changed && exists {
                "Externa a la copia"
            } else if !changed {
                "Sin correspondencia"
            } else if !new.exists() {
                "No existe el destino"
            } else if raw.ends_with(['\\', '/'])
                || raw.contains('/') && raw.contains('\\')
                || line[mat.end()..].starts_with(['$', '+', '{'])
            {
                "Revisar expresión"
            } else {
                "Destino encontrado"
            };
            out.push(Fix {
                file: p.into(),
                hash: digest
                    .get_or_insert_with(|| Sha256::digest(text.as_bytes()).to_vec())
                    .clone(),
                from: raw.into(),
                to: target,
                line: i + 1,
                chosen: false,
                reason: reason.into(),
            });
        }
    }
}
// Keep source text, paths, chat titles, URLs and command arguments out of saved diagnostics.
pub fn summary(r: &Report) -> V {
    let projects:Vec<_>=r.projects.iter().map(|p|json!({
        "gestor":p.tool, "declaraciones":p.deps.len(), "pendientes":p.absent.len(), "acciones":p.plan.len()
    })).collect();
    json!({"archivos":r.files,"proyectos":projects,"rutas_pendientes":r.fixes.len(),"avisos":r.notes.len()})
}
pub fn scan(roots: &[P], m: &Pairs, excluded: &[P], l: &Log) -> Result<Report> {
    let mut r = Report {
        tools: tools(),
        ..Default::default()
    };
    let re = Regex::new(r#"(?i)\b[a-z]:[\\/][^"'\r\n\x00<>|?*:$;,\x60]{1,600}"#)?;
    let mut standalone: Map<(P, &str), Set<String>> = Map::new();
    let py = Regex::new(r"(?m)^\s*(?:from|import)\s+([A-Za-z_][\w]*)")?;
    let js = Regex::new(
        r#"(?m)(?:from\s+|require\(\s*|import\s+)["']([@a-zA-Z0-9_-]+(?:/[a-zA-Z0-9_-]+)?)"#,
    )?;
    let php = Regex::new(
        r"(?im)\b(mysqli|curl|mb|gd|openssl|pdo|sqlite|json|simplexml|zip|image|intl)_[a-z_]+\s*\(",
    )?;
    for root in compact(roots.to_vec()) {
        if under(&root, &home()) || !root.is_dir() {
            continue;
        }
        log(l, bi!("Analizando {}", "Scanning {}", txt(&root)));
        for e in WalkDir::new(&root)
            .into_iter()
            .filter_entry(|e| !e.file_type().is_dir() || !skip(e.path()))
        {
            let e = match e {
                Ok(e) => e,
                Err(e) => {
                    r.notes.push(e.to_string());
                    continue;
                }
            };
            let p = e.path();
            if !e.file_type().is_file() || !source(p) || excluded.iter().any(|a| under(p, a)) {
                continue;
            }
            let n = e.file_name().to_string_lossy().to_lowercase();
            if e.metadata()?.len() > 4_194_304 {
                r.notes
                    .push(bi!("Más de 4 MiB: {}", "Over 4 MiB: {}", txt(p)));
                continue;
            }
            let s = match fs::read_to_string(p) {
                Ok(s) if !s.contains('\0') => s,
                _ => {
                    r.notes.push(bi!(
                        "No es texto UTF-8 legible: {}",
                        "Not readable UTF-8 text: {}",
                        txt(p)
                    ));
                    continue;
                }
            };
            r.files += 1;
            if r.files.is_multiple_of(500) {
                log(
                    l,
                    bi!(
                        "{} archivos de código revisados",
                        "Scanned {} code files",
                        r.files
                    ),
                )
            }
            if manifest(&n) {
                match inspect(p, &s, &r.tools) {
                    Ok(x) => r.projects.push(x),
                    Err(_) => r.notes.push(bi!(
                        "No se pudo interpretar {}",
                        "Could not parse {}",
                        txt(p)
                    )),
                }
            } else if n.ends_with(".php") || n.ends_with(".py") || n.ends_with(".js") {
                let d = p.parent().unwrap();
                let k = if n.ends_with(".php") {
                    "php"
                } else if n.ends_with(".py") {
                    "python"
                } else {
                    "node"
                };
                let base = if let Ok(sub) = d.strip_prefix(&root) {
                    sub.components()
                        .next()
                        .map(|a| root.join(a))
                        .unwrap_or(root.clone())
                } else {
                    d.into()
                };
                let set = standalone.entry((base, k)).or_default();
                let rex = if k == "php" {
                    &php
                } else if k == "python" {
                    &py
                } else {
                    &js
                };
                for cap in rex.captures_iter(&s) {
                    set.insert(cap[1].to_string());
                }
            }
            paths(roots, p, &s, m, &re, &mut r.fixes);
        }
    }
    for ((p, k), imports) in standalone {
        if !r.projects.iter().any(|x| {
            under(&x.file, &p)
                && matches!(
                    (k, x.tool.as_str()),
                    ("python", "python") | ("php", "composer") | ("node", "npm")
                )
        }) {
            r.projects.push(Project {
                file: p,
                tool: k.into(),
                deps: imports.into_iter().collect(),
                status: if r.tools.contains_key(k) {
                    tr(
                        "Sin manifiesto detectado • revisar importaciones",
                        "No manifest found • check imports",
                    )
                    .into()
                } else {
                    bi!(
                        "Falta {k} en PATH • sin manifiesto",
                        "{k} missing from PATH • no manifest"
                    )
                },
                ..Default::default()
            })
        }
    }
    r.projects.sort_by_key(|x| {
        (
            !(x.status.starts_with("No se") || x.status.starts_with("Could not find")),
            x.absent.is_empty(),
            x.file.clone(),
        )
    });
    r.fixes
        .sort_by_key(|x| (x.reason != "Destino encontrado", x.file.clone(), x.line));
    Ok(r)
}
pub fn replace(file: &Path, data: &[u8]) -> Result<()> {
    let tmp = file.with_file_name(format!(".codex-{:016x}.tmp", rand::random::<u64>()));
    let mut w = File::create_new(&tmp)?;
    w.write_all(data)?;
    w.sync_all()?;
    drop(w);
    fs::rename(tmp, file)?;
    Ok(())
}
pub fn repair(r: &Report, folder: &Path, l: &Log) -> Result<String> {
    let mut groups: Map<P, Vec<&Fix>> = Map::new();
    for x in &r.fixes {
        if x.chosen {
            groups.entry(x.file.clone()).or_default().push(x)
        }
    }
    ensure!(
        !groups.is_empty(),
        tr("Selecciona al menos una ruta.", "Select at least one path.")
    );
    let dir = folder.join(format!(
        "Reparacion-Codex-{}-{:04x}",
        now(),
        rand::random::<u16>()
    ));
    ensure!(
        folder.is_dir() && !folder.ancestors().any(linked),
        tr(
            "Carpeta de recuperación no válida",
            "Invalid recovery folder"
        )
    );
    fs::create_dir(&dir)?;
    let mut journal = File::create_new(dir.join("Cambios.jsonl"))?;
    let mut count = 0;
    for (p, items) in groups {
        log(l, bi!("Corrigiendo {}", "Updating {}", txt(&p)));
        ensure!(
            safe(&p) && !under(&p, &home()) && p.ancestors().all(|x| !linked(x)),
            "{}",
            bi!("No se modificará {}", "Will not modify {}", txt(&p))
        );
        let old = fs::read_to_string(&p)?;
        ensure!(
            Sha256::digest(old.as_bytes()).to_vec() == items[0].hash,
            "{}",
            bi!(
                "Cambió {}, vuelve a analizar.",
                "{} has changed. Scan again.",
                txt(&p)
            )
        );
        let mut rules = Map::new();
        for x in items {
            ensure!(
                x.to != x.from && clean(&x.to.replace("\\\\", "\\")).exists(),
                "{}",
                bi!("Destino pendiente: {}", "Destination pending: {}", x.to)
            );
            rules.insert(x.from.clone(), x.to.clone());
        }
        let mut keys: Vec<_> = rules.keys().map(|s| regex::escape(s)).collect();
        keys.sort_by_key(|s| std::cmp::Reverse(s.len()));
        let regex = Regex::new(&keys.join("|"))?;
        let new = regex.replace_all(&old, |c: &regex::Captures| {
            let end = c.get(0).unwrap().end();
            if old[end..].starts_with(|v: char| v.is_alphanumeric() || "_.-\\/".contains(v)) {
                c[0].to_string()
            } else {
                rules[&c[0]].clone()
            }
        });
        if new == old {
            continue;
        }
        if p.extension().is_some_and(|s| s == "json") {
            serde_json::from_str::<V>(new.trim_start_matches('\u{feff}'))
                .context(tr("El resultado no es JSON válido", "Invalid JSON output"))?;
        }
        if p.extension().is_some_and(|s| s == "toml") {
            toml::from_str::<toml::Value>(&new)
                .context(tr("El resultado no es TOML válido", "Invalid TOML output"))?;
        }
        let original = dir.join(format!("{count}.original"));
        fs::copy(&p, &original)?;
        ensure!(
            hash(&original)? == Sha256::digest(old.as_bytes()).to_vec(),
            tr("No coincide la copia de seguridad", "Backup mismatch")
        );
        writeln!(
            journal,
            "{}",
            json!([p, original, Sha256::digest(new.as_bytes()).to_vec()])
        )?;
        journal.sync_all()?;
        replace(&p, new.as_bytes())?;
        count += 1;
    }
    Ok(bi!(
        "{count} archivos corregidos. Originales en {}",
        "Updated {count} files. Originals saved in {}",
        txt(&dir)
    ))
}
pub fn install(r: &Report, l: &Log) -> Result<String> {
    let mut result = String::new();
    let mut done = Set::new();
    let mut local_env = Set::new();
    for x in r.projects.iter().filter(|x| x.chosen && !x.plan.is_empty()) {
        let d = x.file.parent().unwrap();
        ensure!(
            safe(d) && !linked(&x.file),
            tr("Directorio no admitido", "Unsupported directory")
        );
        for args in &x.plan {
            if args[0] == "winget" && !done.insert(args.clone()) {
                continue;
            }
            if args[0] == "python" && args.iter().any(|a| a == "venv") {
                ensure!(
                    !d.join(".venv").exists() && !linked(&d.join(".venv")),
                    tr(
                        "Ya existe un entorno Python. Revisa la carpeta.",
                        "A Python environment already exists. Check the folder."
                    )
                );
            }
            let prog = if args[0].starts_with(".venv") {
                ensure!(
                    local_env.contains(d) && !d.join(&args[0]).ancestors().any(linked),
                    tr(
                        "No se ejecutan entornos Python copiados",
                        "Copied Python environments cannot be run"
                    )
                );
                d.join(&args[0])
            } else {
                bin(&args[0]).context(tr(
                    "No se encuentra la herramienta. Reabre la aplicación.",
                    "Tool not found. Reopen the app.",
                ))?
            };
            log(l, format!("{} • {}", txt(d), args.join(" ")));
            ensure!(
                !under(&prog, d) || args[0].starts_with(".venv"),
                tr(
                    "Herramienta ubicada dentro del proyecto",
                    "Tool located inside the project"
                )
            );
            let mut c = command(&prog);
            c.current_dir(if args[0] == "winget" {
                user()
            } else {
                d.to_owned()
            })
            .args(&args[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            let status = c.status().with_context(|| txt(&prog))?;
            if status.success() && args[0] == "python" && args.iter().any(|a| a == "venv") {
                local_env.insert(d.to_owned());
            }
            result.push_str(&format!(
                "{} • {} • {}\n",
                if status.success() {
                    tr("Completado", "Completed")
                } else {
                    "Error"
                },
                txt(d),
                args.join(" ")
            ));
            if !status.success() {
                break;
            }
        }
    }
    Ok(result)
}
