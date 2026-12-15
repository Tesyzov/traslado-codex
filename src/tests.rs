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
    synthetic_db(&h)?;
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
    let mut r = audit::scan(std::slice::from_ref(&target), &m, &[], &l)?;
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

fn synthetic_db(h: &Path) -> Result<()> {
    let db = Db::open(h.join("state_5.sqlite"))?;
    db.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,name TEXT,title TEXT,cwd TEXT,is_pinned INTEGER,archived INTEGER,project_id TEXT,thread_section_id TEXT,section_position INTEGER,updated_at INTEGER,rollout_path TEXT,sandbox_policy TEXT);
    CREATE TABLE projects(id TEXT,name TEXT,position INTEGER);
    CREATE TABLE project_roots(project_id TEXT,position INTEGER,path TEXT);
    INSERT INTO threads VALUES ('a',NULL,'Synthetic chat','',1,0,'p','s',1,0,NULL,NULL);
    INSERT INTO projects VALUES ('p','Synthetic project',1);")?;
    drop(db);
    Ok(())
}

thread_local! {pub(crate) static LOW_SPACE:std::cell::Cell<bool>=const {std::cell::Cell::new(false)};}
const PW: &str = "synthetic-backup-only";

struct Lab(P);
impl Lab {
    fn new() -> Result<Self> {
        let root =
            std::env::temp_dir().join(format!("traslado-lab-{:016x}", rand::random::<u64>()));
        fs::create_dir(&root)?;
        let lab = Self(root);
        set_user(&lab.0.join("source"));
        fs::create_dir_all(home())?;
        synthetic_db(&home())?;
        fs::write(home().join("auth.json"), "source identity")?;
        fs::create_dir_all(home().join("sessions"))?;
        fs::write(
            home().join("sessions/dialog.jsonl"),
            "{\"id\":\"synthetic\"}\n",
        )?;
        let d = user().join("work");
        fs::create_dir_all(d.join("vacío"))?;
        fs::create_dir_all(d.join(".ssh"))?;
        fs::write(d.join(".ssh/private"), "omit")?;
        fs::write(d.join("data"), vec![137u8; 2_100_001])?;
        fs::write(d.join("preserve"), "source content")?;
        fs::write(d.join("zero"), [])?;
        Db::open(profile::state(&home())?)?.execute("update threads set cwd=?1", [txt(&d)])?;
        Ok(lab)
    }
    fn backup(&self, p: &Path) -> Result<String> {
        set_user(&self.0.join("source"));
        archive::export(
            p,
            PW,
            vec![home(), user().join("work")],
            None,
            &Log::default(),
        )
    }
    fn destination(&self, stage: &str) -> Result<P> {
        let dst = self.0.join(stage);
        fs::create_dir_all(dst.join(".codex"))?;
        fs::write(dst.join(".codex/auth.json"), "local identity")?;
        fs::write(dst.join(".codex/previous"), "original profile")?;
        fs::create_dir_all(dst.join("work"))?;
        fs::write(dst.join("work/preserve"), "local content")?;
        set_user(&dst);
        Ok(dst)
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        if self.0.parent() == Some(std::env::temp_dir().as_path())
            && self
                .0
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("traslado-lab-")
            && !linked(&self.0)
        {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

fn apply_test_copy(path: &Path) -> Result<archive::Restored> {
    let info = archive::header(path, PW)?;
    archive::restore(path, PW, &info, &info.pairs(), &Log::default())
}

fn run_child(stage: &str, lab: &Lab) -> Result<()> {
    let signal = lab.0.join(format!("signal-{stage}"));
    let mut child = command(std::env::current_exe()?)
        .args(["--exact", "tests::simulate_interruptions", "--nocapture"])
        .env("TRASLADO_TEST_STAGE", stage)
        .env("TRASLADO_TEST_SIGNAL", &signal)
        .env("TRASLADO_TEST_ROOT", &lab.0)
        .spawn()?;
    let start = std::time::Instant::now();
    'until_signal: loop {
        if signal.is_file() {
            break 'until_signal;
        }
        if let Some(status) = child.try_wait()? {
            bail!("Child exited before {stage}: {status}")
        }
        if start.elapsed().as_secs() > 25 {
            child.kill()?;
            child.wait()?;
            bail!("Timeout {stage}")
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    child.kill()?;
    assert!(!child.wait()?.success());
    Ok(())
}

#[test]
fn simulate_interruptions() -> Result<()> {
    if let Ok(stage) = std::env::var("TRASLADO_TEST_STAGE") {
        let root = P::from(std::env::var_os("TRASLADO_TEST_ROOT").unwrap());
        ensure!(
            root.parent() == Some(std::env::temp_dir().as_path())
                && root
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("traslado-lab-"),
            "Invalid test root"
        );
        if stage.starts_with("export-") {
            set_user(&root.join("source"));
            archive::export(
                &root.join(format!("{stage}.cmw")),
                PW,
                vec![home(), user().join("work")],
                None,
                &Log::default(),
            )?;
        } else if stage.starts_with("transfer-") {
            archive::copy_verified(&root.join("source/work/data"), &root.join(&stage))?;
        } else {
            set_user(&root.join(&stage));
            apply_test_copy(&root.join("snapshot.cmw"))?;
        }
        bail!("Missing checkpoint: {stage}");
    }
    let lab = Lab::new()?;
    let arc = lab.0.join("snapshot.cmw");
    let original = hash(&lab.0.join("source/work/data"))?;
    lab.backup(&arc)?;
    let archive_hash = hash(&arc)?;
    for stage in [
        "export-block",
        "export-flushed",
        "export-verified",
        "export-finished",
    ] {
        let out = lab.0.join(format!("{stage}.cmw"));
        run_child(stage, &lab)?;
        assert_eq!(out.exists(), stage == "export-finished");
        if !out.exists() {
            lab.backup(&out)?;
        }
        archive::read(&out, PW, None, &Log::default())?;
        assert_eq!(hash(&lab.0.join("source/work/data"))?, original);
        println!("PASS {stage}");
    }
    for stage in ["transfer-block", "transfer-verified"] {
        run_child(stage, &lab)?;
        let out = lab.0.join(stage);
        assert!(!out.exists());
        archive::copy_verified(&lab.0.join("source/work/data"), &out)?;
        assert_eq!(hash(&out)?, original);
        println!("PASS {stage}");
    }
    for stage in [
        "prepared",
        "extract-block",
        "extracted",
        "adapted",
        "project",
        "before-swap",
        "previous-moved",
        "activated",
        "validated",
        "completed",
    ] {
        let root = lab.destination(stage)?;
        run_child(stage, &lab)?;
        assert_eq!(recovery::pending(), stage != "completed");
        if stage == "previous-moved" {
            assert!(!home().exists());
        }
        if recovery::pending() {
            let i = archive::header(&arc, PW)?;
            assert!(archive::restore(&arc, PW, &i, &i.pairs(), &Log::default()).is_err());
            recovery::recover()?;
        }
        assert!(!recovery::pending());
        assert_eq!(
            fs::read_to_string(home().join("auth.json"))?,
            "local identity"
        );
        if !matches!(stage, "activated" | "validated" | "completed") {
            assert_eq!(
                fs::read_to_string(home().join("previous"))?,
                "original profile"
            );
            apply_test_copy(&arc)?;
        }
        assert!(profile::inventory(&home())?[0].pinned);
        assert!(root.join("work/vacío").is_dir());
        assert_eq!(root.join("work/zero").metadata()?.len(), 0);
        assert_eq!(
            fs::read_to_string(root.join("work/preserve"))?,
            "local content"
        );
        assert!(!root.join("work/.ssh/private").exists());
        assert_eq!(hash(&root.join("work/data"))?, original);
        assert_eq!(hash(&arc)?, archive_hash);
        assert!(fs::read_dir(&root)?
            .flatten()
            .any(|e| e.path().join("Codex-anterior/previous").is_file()));
        println!("PASS {stage}");
    }
    Ok(())
}
#[test]
fn reject_corrupt_copies_before_staging() -> Result<()> {
    let lab = Lab::new()?;
    let arc = lab.0.join("copy.cmw");
    lab.backup(&arc)?;
    let info = archive::header(&arc, PW)?;
    let root = lab.destination("dest")?;
    let pristine = fs::read(&arc)?;
    let count = pristine.len();
    for pos in [0, 8, 23, count / 2, count - 1] {
        let mut data = pristine.clone();
        data[pos] ^= 1;
        fs::write(&arc, data)?;
        assert!(archive::restore(&arc, PW, &info, &info.pairs(), &Log::default()).is_err());
        assert!(!recovery::pending());
    }
    for len in [0, 1, 20, 25, count / 2, count - 1] {
        fs::write(&arc, &pristine[..len])?;
        assert!(archive::read(&arc, PW, None, &Log::default()).is_err());
    }
    let mut data = pristine;
    data.push(0);
    fs::write(&arc, data)?;
    assert!(archive::read(&arc, PW, None, &Log::default()).is_err());
    assert!(!fs::read_dir(root)?.flatten().any(|e| e
        .file_name()
        .to_string_lossy()
        .starts_with("Migracion-Codex-")));
    assert_eq!(
        fs::read_to_string(home().join("previous"))?,
        "original profile"
    );
    Ok(())
}
#[test]
fn low_space_locking_and_overwrite_protection() -> Result<()> {
    let lab = Lab::new()?;
    let arc = lab.0.join("copy.cmw");
    let guard = recovery::lock()?;
    assert!(recovery::lock().is_err());
    drop(guard);
    LOW_SPACE.with(|v| v.set(true));
    assert!(lab.backup(&arc).is_err());
    assert!(!arc.exists());
    LOW_SPACE.with(|v| v.set(false));
    lab.backup(&arc)?;
    let h = hash(&arc)?;
    assert!(lab.backup(&arc).is_err());
    assert_eq!(h, hash(&arc)?);
    lab.destination("dest")?;
    LOW_SPACE.with(|v| v.set(true));
    assert!(apply_test_copy(&arc).is_err());
    LOW_SPACE.with(|v| v.set(false));
    assert!(!recovery::pending());
    let existing = user().join("work/preserve");
    assert!(recovery::publish(&arc, &existing).is_err());
    assert_eq!(fs::read_to_string(existing)?, "local content");
    assert_eq!(hash(&arc)?, h);
    Ok(())
}
#[test]
fn changed_destination_is_not_replaced_on_recovery() -> Result<()> {
    let lab = Lab::new()?;
    lab.destination("dest")?;
    let dir = user().join("Migracion-Codex-1234567890-1234abcd");
    fs::create_dir(&dir)?;
    recovery::begin(&dir)?;
    recovery::publish(&home(), &dir.join("Codex-anterior"))?;
    fs::create_dir(home())?;
    fs::write(home().join("new"), "new")?;
    assert!(recovery::recover().is_err());
    assert!(recovery::pending());
    assert!(dir.join("Codex-anterior/previous").exists());
    assert!(home().join("new").exists());
    Ok(())
}

#[test]
fn fresh_machine_large_tree_and_long_paths() -> Result<()> {
    let lab = Lab::new()?;
    let work = user().join("work");
    let relative = [
        "proyecto".repeat(11),
        "interfaz".repeat(11),
        "documentación".repeat(8),
        "猫-é-💾.txt".into(),
    ]
    .iter()
    .collect::<P>();
    let deep = work.join(&relative);
    assert!(txt(&deep).len() > 260);
    fs::create_dir_all(deep.parent().unwrap())?;
    fs::write(&deep, "áé — contenido de prueba")?;
    let many = work.join("matrix");
    fs::create_dir(&many)?;
    for i in 0..1000u32 {
        fs::write(many.join(format!("{i}.bin")), i.to_be_bytes())?;
    }
    let arc = lab.0.join("fresh.cmw");
    lab.backup(&arc)?;
    let dst = lab.0.join("fresh");
    fs::create_dir(&dst)?;
    set_user(&dst);
    assert!(!home().exists());
    let r = apply_test_copy(&arc)?;
    assert!(r.conflicts.is_empty());
    assert!(!home().join("auth.json").exists());
    assert!(!r.dir.join("Codex-anterior").exists());
    assert_eq!(hash(&deep)?, hash(&dst.join("work").join(relative))?);
    for i in 0..1000u32 {
        assert_eq!(
            fs::read(dst.join("work/matrix").join(format!("{i}.bin")))?,
            i.to_be_bytes()
        );
    }
    assert_eq!(hash(&dst.join("work/data"))?, hash(&work.join("data"))?);
    assert_eq!(
        fs::read(home().join("sessions/dialog.jsonl"))?,
        fs::read(lab.0.join("source/.codex/sessions/dialog.jsonl"))?
    );
    Ok(())
}
#[test]
fn locked_source_and_target_then_retry() -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let lab = Lab::new()?;
    let arc = lab.0.join("locked.cmw");
    let blocked = File::options()
        .read(true)
        .share_mode(0)
        .open(user().join("work/data"))?;
    assert!(lab.backup(&arc).is_err());
    assert!(!arc.exists());
    drop(blocked);
    lab.backup(&arc)?;
    lab.destination("receiver")?;
    let blocked = File::options()
        .read(true)
        .share_mode(0)
        .open(user().join("work/preserve"))?;
    assert!(apply_test_copy(&arc).is_err());
    assert!(recovery::pending());
    assert_eq!(
        fs::read_to_string(home().join("previous"))?,
        "original profile"
    );
    drop(blocked);
    recovery::recover()?;
    assert_eq!(apply_test_copy(&arc)?.conflicts.len(), 1);
    assert_eq!(
        fs::read_to_string(user().join("work/preserve"))?,
        "local content"
    );
    Ok(())
}
#[test]
fn verify_incompatible_database_and_archive_change() -> Result<()> {
    let lab = Lab::new()?;
    let arc = lab.0.join("profile.cmw");
    lab.backup(&arc)?;
    let mut oldinfo = archive::header(&arc, PW)?;
    let mut pairs = oldinfo.pairs();
    pairs.push(pairs[1].clone());
    assert!(archive::restore(&arc, PW, &oldinfo, &pairs, &Log::default()).is_err());
    lab.destination("schema")?;
    fs::write(home().join("state_99.sqlite"), "existing")?;
    assert!(apply_test_copy(&arc).is_err());
    assert!(!recovery::pending());
    lab.destination("changed")?;
    oldinfo.fingerprint = "different".into();
    assert!(archive::restore(&arc, PW, &oldinfo, &oldinfo.pairs(), &Log::default()).is_err());
    assert!(!recovery::pending());
    Ok(())
}
#[test]
fn repeated_restore_is_non_destructive() -> Result<()> {
    let lab = Lab::new()?;
    let arc = lab.0.join("retry.cmw");
    lab.backup(&arc)?;
    lab.destination("duplicate")?;
    let first = apply_test_copy(&arc)?;
    let fingerprint = profile::fingerprint(&home())?;
    fs::write(user().join("work/data"), "edited after restore")?;
    let second = apply_test_copy(&arc)?;
    assert_ne!(first.dir, second.dir);
    assert_eq!(second.conflicts.len(), 2);
    assert_eq!(profile::fingerprint(&home())?, fingerprint);
    assert_eq!(
        fs::read_to_string(user().join("work/data"))?,
        "edited after restore"
    );
    assert!(first.dir.join("Codex-anterior/previous").exists());
    Ok(())
}
#[test]
fn bad_recovery_record_never_redirects_profile() -> Result<()> {
    let lab = Lab::new()?;
    lab.destination("redirect")?;
    fs::write(
        user().join(".traslado-codex-pendiente.json"),
        br#"{"folder":"../source","previous":true}"#,
    )?;
    assert!(recovery::recover().is_err());
    assert!(recovery::pending());
    assert_eq!(
        fs::read_to_string(home().join("previous"))?,
        "original profile"
    );
    assert!(lab.0.join("source/.codex/state_5.sqlite").exists());
    Ok(())
}
#[test]
fn fresh_backup_is_random_and_no_plaintext() -> Result<()> {
    let lab = Lab::new()?;
    let a = lab.0.join("one.cmw");
    let b = lab.0.join("two.cmw");
    lab.backup(&a)?;
    lab.backup(&b)?;
    let first = fs::read(a)?;
    let second = fs::read(b)?;
    assert_ne!(&first[4..20], &second[4..20]);
    for needle in [
        "Synthetic chat",
        "source identity",
        "source content",
        "SQLite format 3",
    ] {
        assert!(!first.windows(needle.len()).any(|s| s == needle.as_bytes()));
    }
    Ok(())
}

#[test]
fn detect_same_length_source_changes() -> Result<()> {
    let lab = Lab::new()?;
    let arc = lab.0.join("compare.cmw");
    lab.backup(&arc)?;
    let src = user().join("work/preserve");
    let mt = src.metadata()?.modified()?;
    fs::write(&src, "edited content")?;
    File::options().write(true).open(&src)?.set_modified(mt)?;
    assert_eq!(src.metadata()?.len(), "source content".len() as u64);
    assert!(archive::read_checked(
        &arc,
        PW,
        None,
        &Log::default(),
        Some(&[home(), user().join("work")])
    )
    .is_err());
    assert!(archive::read(&arc, PW, None, &Log::default()).is_ok());
    Ok(())
}
