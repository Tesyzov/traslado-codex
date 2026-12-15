use super::*;
fn set_user(p: &Path) {
    TEST_USER.with(|slot| *slot.borrow_mut() = p.into());
}
#[test]
fn roundtrip() -> Result<()> {
    let tmp = std::env::temp_dir().join(format!("traslado-test-{:016x}", rand::random::<u64>()));
    fs::create_dir(&tmp)?;
    let old = tmp.join("old");
    let new = tmp.join("new");
    set_user(&old);
    let h = home();
    fs::create_dir_all(&h)?;
    fs::create_dir_all(new.join(".codex"))?;
    fs::write(h.join("auth.json"), "not exported")?;
    fs::write(new.join(".codex/auth.json"), "new identity")?;
    let db = Db::open(h.join("state_5.sqlite"))?;
    db.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,name TEXT,title TEXT,cwd TEXT,is_pinned INTEGER,archived INTEGER,project_id TEXT,thread_section_id TEXT,section_position INTEGER,updated_at INTEGER,rollout_path TEXT,sandbox_policy TEXT);
    CREATE TABLE projects(id TEXT,name TEXT,position INTEGER);
    CREATE TABLE project_roots(project_id TEXT,position INTEGER,path TEXT);
    INSERT INTO threads VALUES ('a',NULL,'Synthetic chat','',1,0,'p','s',1,0,NULL,NULL);
    INSERT INTO projects VALUES ('p','Synthetic project',1);")?;
    drop(db);
    let src = old.join("Obra");
    fs::create_dir_all(src.join("Proyecto"))?;
    let d = src.join("Proyecto");
    fs::write(d.join("foo.txt"), "ok")?;
    let target = new.join("Destino ñ");
    let conf = d.join("config.json");
    fs::write(
        &conf,
        serde_json::to_vec(&json!({"ruta":d.join("foo.txt")}))?,
    )?;
    fs::write(
        d.join("package.json"),
        br#"{"dependencies":{"prueba-no-existe":"1.0.0"}}"#,
    )?;
    let db = Db::open(profile::state(&h)?)?;
    db.execute(
        "update threads set cwd=?1 where id=(select id from threads limit 1)",
        [txt(&d)],
    )?;
    db.execute("INSERT INTO project_roots VALUES ('p',1,?1)", [txt(&d)])?;
    drop(db);
    let pw = "prueba-migracion";
    let arc = tmp.join("prueba.cmw");
    let l = Log::default();
    archive::export(&arc, pw, vec![h.clone(), src.clone()], None, &l)?;
    assert!(archive::header(&arc, "wrong").is_err());
    set_user(&new);
    let info = archive::header(&arc, pw)?;
    let mut m = info.pairs();
    m.push((d, target.clone()));
    fs::create_dir_all(&target)?;
    fs::write(target.join("foo.txt"), "existing")?;
    let res = archive::restore(&arc, pw, &info, &m, &l)?;
    assert_eq!(res.conflicts.len(), 1);
    assert!(!fs::read_to_string(res.dir.join("Informe.json"))?.contains("Synthetic chat"));
    assert_eq!(fs::read_to_string(target.join("foo.txt"))?, "existing");
    let mut r = audit::scan(&[target.clone()], &m, &[], &l)?;
    assert_eq!(r.projects.len(), 1);
    assert_eq!(r.projects[0].absent.len(), 1);
    assert_eq!(r.fixes.len(), 1);
    assert_eq!(r.fixes[0].reason, "Destino encontrado");
    r.fixes[0].chosen = true;
    audit::repair(&r, &res.dir, &l)?;
    let data: V = serde_json::from_slice(&fs::read(target.join("config.json"))?)?;
    assert_eq!(data["ruta"], txt(&target.join("foo.txt")));
    assert_eq!(profile::fingerprint(&home())?, info.fingerprint);
    File::options().write(true).open(&arc)?.set_len(1024)?;
    assert!(archive::read(&arc, pw, None, &l).is_err());
    let count = fs::read_dir(&new)?.count();
    assert!(archive::restore(&arc, pw, &info, &m, &l).is_err());
    assert_eq!(count, fs::read_dir(&new)?.count());
    assert_eq!(
        fs::read_to_string(home().join("auth.json"))?,
        "new identity"
    );
    assert!(profile::inventory(&home())?[0].pinned);
    assert_eq!(tmp.parent(), Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(tmp)?;
    Ok(())
}

#[test]
fn reject_nonportable_archive_names() {
    for bad in [
        "../outside",
        "x/../y",
        "NUL.txt",
        "C:/data",
        "/abs",
        "x:stream",
        "x.",
        "x ",
        "a//b",
        "a\\b",
    ] {
        assert!(archive::entrypath(bad).is_err(), "{bad}");
    }
    assert!(archive::entrypath("ejemplo/niño.txt").is_ok());
}

#[test]
fn longest_mapping_wins_and_respects_boundaries() {
    let pairs = vec![
        (P::from(r"C:\work"), P::from(r"D:\new")),
        (P::from(r"C:\work\one"), P::from(r"E:\separate")),
    ];
    assert_eq!(
        translate(Path::new(r"C:\WORK\one\main.rs"), &pairs),
        P::from(r"E:\separate\main.rs")
    );
    assert_eq!(
        translate(Path::new(r"C:\work\oneMore"), &pairs),
        P::from(r"D:\new\oneMore")
    );
    assert_eq!(
        translate(Path::new(r"C:\workshop"), &pairs),
        P::from(r"C:\workshop")
    );
}

#[test]
fn avoid_private_folders_and_profile_ancestors() {
    set_user(Path::new(r"C:\Users\Example"));
    for p in [
        user(),
        user().join("AppData"),
        user().join(".ssh"),
        home().join(".sandbox-secrets"),
        P::from("C:\\"),
    ] {
        assert!(!safe(&p));
    }
}

#[test]
fn no_implicit_external_selection() {
    set_user(Path::new(r"C:\Users\Example"));
    let c = profile::Chat {
        paths: vec![(std::env::temp_dir(), "Trabajo".into())],
        ..Default::default()
    };
    assert!(!profile::roots(&[c]).contains(&std::env::temp_dir()));
}

#[test]
fn diagnostics_omit_private_strings() {
    let mut r = audit::Report::default();
    r.notes.push("private".into());
    r.projects.push(audit::Project {
        file: "private".into(),
        deps: vec!["private".into()],
        plan: vec![vec!["private".into()]],
        ..Default::default()
    });
    assert!(!audit::summary(&r).to_string().contains("private"));
}
#[test]
fn copied_python_environment_is_never_scheduled() -> Result<()> {
    let tmp = std::env::temp_dir().join(format!("traslado-env-{:016x}", rand::random::<u64>()));
    fs::create_dir(&tmp)?;
    set_user(&tmp);
    let dir = tmp.join("example");
    fs::create_dir_all(dir.join(".venv"))?;
    fs::write(dir.join("requirements.txt"), "sample==0.0.0")?;
    let r = audit::scan(&[dir], &vec![], &[], &Log::default())?;
    assert!(r.projects[0].plan.is_empty());
    assert_eq!(tmp.parent(), Some(std::env::temp_dir().as_path()));
    fs::remove_dir_all(tmp)?;
    Ok(())
}
