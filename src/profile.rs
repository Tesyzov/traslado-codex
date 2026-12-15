use super::*;
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    pub paths: Vec<(P, String)>,
}
fn add(c: &mut Chat, s: &str, k: &str, file: bool) {
    let mut p = clean(s);
    if file {
        p.pop();
    }
    if p.is_absolute()
        && txt(&p).as_bytes().get(1) == Some(&b':')
        && !c.paths.iter().any(|(a, _)| key(a) == key(&p))
    {
        c.paths.push((p, k.into()));
    }
}
pub fn state(h: &Path) -> Result<P> {
    fs::read_dir(h)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("state_")
                && p.extension().is_some_and(|x| x == "sqlite")
        })
        .max_by_key(|p| {
            p.file_stem()
                .unwrap()
                .to_string_lossy()
                .split('_')
                .next_back()
                .unwrap()
                .parse::<usize>()
                .unwrap_or(0)
        })
        .context(tr("Falta state_*.sqlite", "Missing state_*.sqlite"))
}
fn harden(db: Db) -> Result<Db> {
    use rusqlite::config::DbConfig;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    db.pragma_update(None, "trusted_schema", false)?;
    Ok(db)
}
fn db(p: &Path) -> Result<Db> {
    ensure!(
        !linked(p),
        tr(
            "No se admiten bases de datos enlazadas",
            "Linked databases are not supported"
        )
    );
    harden(
        Db::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .with_context(|| txt(p))?,
    )
}
pub fn inventory(h: &Path) -> Result<Vec<Chat>> {
    let c = db(&state(h)?)?;
    let mut result = vec![];
    let mut q=c.prepare("select id,coalesce(nullif(name,''),title,''),cwd,is_pinned,project_id from threads order by updated_at desc")?;
    let mut rows = q.query([])?;
    let projects = c
        .prepare("select project_id,path from project_roots")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    while let Some(r) = rows.next()? {
        let mut chat = Chat {
            id: r.get(0)?,
            title: r
                .get::<_, String>(1)?
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(155)
                .collect(),
            pinned: r.get(3)?,
            paths: vec![],
        };
        let cwd = r.get::<_, String>(2)?;
        add(&mut chat, &cwd, "Trabajo", false);
        for (id, p) in &projects {
            if r.get::<_, Option<String>>(4)?.as_ref() == Some(id) || under(&clean(&cwd), &clean(p))
            {
                add(&mut chat, p, "Proyecto", false)
            }
        }
        add(&mut chat, &txt(h), "Historial", false);
        result.push(chat);
    }
    let mut ix: Map<String, usize> = result
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.clone(), i))
        .collect();
    let f = h.join("sqlite/codex.db");
    if f.exists() {
        let c = db(&f)?;
        let mut q=c.prepare("select thread_id,display_title,cwd from local_thread_catalog where cwd is not null and cwd<>''")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            let id: String = r.get(0)?;
            let i = *ix.entry(id.clone()).or_insert_with(|| {
                result.push(Chat {
                    id,
                    title: r.get(1).unwrap_or_default(),
                    ..Default::default()
                });
                result.len() - 1
            });
            add(&mut result[i], &r.get::<_, String>(2)?, "Catálogo", false);
        }
    }
    let f = h.join(".codex-global-state.sqlite");
    if f.exists() {
        let c = db(&f)?;
        let mut q=c.prepare("select key,value from settings where key like '%thread-workspace-root-hints%' or key like '%thread-projectless-output-directories%' or key in ('pinned-thread-ids','app-server-pinned-thread-order-v1')")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            let v: V = serde_json::from_str(&r.get::<_, String>(1)?)?;
            if let Some(a) = v.as_array() {
                for id in a {
                    if let Some(i) = ix.get(id.as_str().unwrap_or("")) {
                        result[*i].pinned = true
                    }
                }
            }
            if let Some(o) = v.as_object() {
                for (id, p) in o {
                    if let Some(i) = ix.get(id) {
                        add(
                            &mut result[*i],
                            p.as_str().unwrap_or(""),
                            "Resultados / espacio",
                            false,
                        )
                    }
                }
            }
        }
    }
    let re = Regex::new(r"\]\((?:file:///|/)?([a-zA-Z]:[\\/][^\n)]{1,500})\)")?;
    for p in fs::read_dir(h)?.flatten().map(|e| e.path()).filter(|p| {
        txt(p.file_name().unwrap().as_ref()).starts_with("thread_history_")
            && p.extension().is_some_and(|x| x == "sqlite")
    }) {
        let c = db(&p)?;
        let mut q=c.prepare("select thread_id,item_type,item_json from thread_items where item_type in ('fileChange','imageView','commandExecution','imageGeneration','agentMessage')")?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            if let Some(i) = ix.get(&r.get::<_, String>(0)?) {
                let ch = &mut result[*i];
                let v: V = serde_json::from_str(&r.get::<_, String>(2)?)?;
                if let Some(a) = v["changes"].as_array() {
                    for x in a {
                        if let Some(p) = x["path"].as_str() {
                            add(ch, p, "Cambios", true)
                        }
                    }
                }
                for k in ["cwd", "path", "savedPath"] {
                    if let Some(p) = v[k].as_str() {
                        add(
                            ch,
                            p,
                            if k == "cwd" { "Comando" } else { "Imagen" },
                            k != "cwd",
                        )
                    }
                }
                if let Some(t) = v["text"].as_str() {
                    for cap in re.captures_iter(t) {
                        let s = cap[1].replace("%20", " ");
                        add(ch, &s, "Enlace", Path::new(&s).extension().is_some())
                    }
                }
            }
        }
    }
    result.sort_by_key(|c| !c.pinned);
    Ok(result)
}
pub fn roots(_chats: &[Chat]) -> Vec<P> {
    [home(), user().join("Documents/Codex")]
        .into_iter()
        .filter(|p| safe(p) && p.is_dir())
        .collect()
}
pub fn fingerprint(h: &Path) -> Result<String> {
    let mut d = Sha256::new();
    let mut files: Vec<_> = WalkDir::new(h)
        .max_depth(2)
        .into_iter()
        .filter_entry(|e| e.depth() != 1 || !e.file_type().is_dir() || e.file_name() == "sqlite")
        .filter_map(Result::ok)
        .filter(|e| {
            e.path()
                .extension()
                .is_some_and(|s| s == "sqlite" || s == "db")
        })
        .map(|e| e.into_path())
        .collect();
    files.sort();
    for p in files {
        let c = db(&p)?;
        let s: String = c.query_row("pragma integrity_check", [], |r| r.get(0))?;
        ensure!(
            s == "ok",
            "{}",
            bi!("SQLite dañado {}", "Damaged SQLite database {}", txt(&p))
        );
        let name = p.file_name().unwrap().to_string_lossy();
        let sql = if name.starts_with("state_") {
            "select json_array(id,is_pinned,archived,project_id,thread_section_id,section_position) from threads order by id"
        } else if name.starts_with("thread_history_") {
            "select json_array(thread_id,count(*)) from thread_items group by thread_id order by thread_id"
        } else if name == ".codex-global-state.sqlite" {
            "select key||value from settings where key in ('pinned-thread-ids','app-server-pinned-thread-order-v1','project-order','sidebar-project-thread-orders','unified-sidebar-pinned-order-v1') order by scope,key"
        } else if name == "codex.db" {
            "select json_array(thread_id,project_id) from local_thread_catalog order by thread_id,project_id"
        } else {
            continue;
        };
        for row in c.prepare(sql)?.query_map([], |r| r.get::<_, String>(0))? {
            d.update(row?.as_bytes())
        }
        if name.starts_with("state_") {
            for row in c
                .prepare("select json_array(id,name,position) from projects order by id")?
                .query_map([], |r| r.get::<_, String>(0))?
            {
                d.update(row?.as_bytes())
            }
        }
    }
    Ok(format!("{:x}", d.finalize()))
}
pub fn adapt(h: &Path, m: &Pairs) -> Result<()> {
    let mut rules = Map::new();
    for (a, b) in m {
        for sep in ["\\", "\\\\", "/"] {
            rules.insert(
                txt(&clean(&txt(a))).replace('\\', sep).to_lowercase(),
                txt(&clean(&txt(b))).replace('\\', sep),
            );
        }
    }
    let mut keys: Vec<_> = rules.keys().map(|s| regex::escape(s)).collect();
    keys.sort_by_key(|s| std::cmp::Reverse(s.len()));
    let re = Regex::new(&format!(
        r#"(?i)(?P<root>{})(?P<end>[/\\"']|$)"#,
        keys.join("|")
    ))?;
    let swap = |s: &str| {
        re.replace_all(s, |c: &regex::Captures| {
            format!(
                "{}{}",
                rules
                    .get(&c["root"].to_lowercase())
                    .map(String::as_str)
                    .unwrap_or(&c["root"]),
                &c["end"]
            )
        })
        .into_owned()
    };
    for (p, t, cols, ids) in [
        (
            state(h)?,
            "threads",
            "cwd,rollout_path,sandbox_policy",
            "id",
        ),
        (state(h)?, "project_roots", "path", "project_id,position"),
        (
            h.join("sqlite/codex.db"),
            "local_thread_catalog",
            "cwd",
            "host_id,thread_id",
        ),
        (
            h.join(".codex-global-state.sqlite"),
            "settings",
            "value",
            "scope,key",
        ),
    ] {
        if !p.exists() {
            continue;
        }
        let mut c = harden(Db::open(p)?)?;
        let tx = c.transaction()?;
        if t == "threads"
            && tx.query_row(
                "select count(*) from sqlite_master where name='remote_control_enrollments'",
                [],
                |r| r.get::<_, i64>(0),
            )? > 0
        {
            tx.execute("delete from remote_control_enrollments", [])?;
        }
        let pred = ids
            .split(',')
            .map(|k| format!("{k}=?"))
            .collect::<Vec<_>>()
            .join(" and ");
        for col in cols.split(',') {
            let mut q = tx.prepare(&format!(
                "select {col},{ids} from {t} where {col} is not null"
            ))?;
            let values = q
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        (1..=ids.split(',').count())
                            .map(|i| r.get::<_, rusqlite::types::Value>(i))
                            .collect::<rusqlite::Result<Vec<_>>>()?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for (v, mut pk) in values {
                let w = swap(&v);
                if v != w {
                    pk.insert(0, w.into());
                    tx.execute(
                        &format!("update {t} set {col}=? where {pred}"),
                        rusqlite::params_from_iter(pk),
                    )?;
                }
            }
        }
        tx.commit()?;
    }
    let mut paths = vec![h.join("config.toml"), h.join(".codex-global-state.json")];
    paths.extend(
        WalkDir::new(h.join("automations"))
            .into_iter()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|s| s == "toml"))
            .map(|e| e.into_path()),
    );
    for p in paths {
        if p.is_file() {
            let s = swap(&fs::read_to_string(&p)?);
            if p.ends_with(".codex-global-state.json") {
                let mut j: V = serde_json::from_str(&s)?;
                if let Some(o) = j.as_object_mut() {
                    o.remove("electron-local-remote-control-installation-id");
                }
                fs::write(p, serde_json::to_vec(&j)?)?
            } else {
                fs::write(p, s)?
            }
        }
    }
    Ok(())
}
