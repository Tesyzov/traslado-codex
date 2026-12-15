#![windows_subsystem = "windows"]
use anyhow::{bail, ensure, Context, Result};
use eframe::egui;
use regex::Regex;
use rusqlite::Connection as Db;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fs::{self, File},
    io::{BufReader, BufWriter, Read, Write},
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::{Path, PathBuf as P},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use walkdir::WalkDir;
mod language;
use language::tr;
macro_rules! bi {
    ($es:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if crate::language::english(){format!($en $(,$arg)*)}else{format!($es $(,$arg)*)}
    };
}
mod archive;
mod audit;
mod gui;
mod profile;
mod recovery;
mod window;
type Log = Arc<Mutex<String>>;
fn log(l: &Log, s: impl Into<String>) {
    *l.lock().unwrap() = s.into();
}
#[cfg(test)]
thread_local! { static TEST_USER: std::cell::RefCell<P> = const { std::cell::RefCell::new(P::new()) }; }
#[cfg(test)]
fn user() -> P {
    TEST_USER.with(|p| {
        let u = p.borrow().clone();
        assert!(u.is_absolute(), "Tests must set an isolated profile");
        u
    })
}
#[cfg(not(test))]
fn user() -> P {
    P::from(std::env::var_os("USERPROFILE").unwrap())
}
fn home() -> P {
    user().join(".codex")
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}
fn txt(p: &Path) -> String {
    p.to_string_lossy().into()
}
fn clean(s: &str) -> P {
    P::from(s.trim_start_matches(r"\\?\").replace('/', "\\"))
}
fn key(p: &Path) -> String {
    txt(&clean(&txt(p))).to_lowercase()
}
fn under(p: &Path, r: &Path) -> bool {
    let (a, b) = (key(p), key(r));
    a == b || a.starts_with(&(b.trim_end_matches('\\').to_owned() + "\\"))
}
fn linked(p: &Path) -> bool {
    fs::symlink_metadata(p)
        .map(|m| m.file_attributes() & 1024 != 0)
        .unwrap_or(false)
}
fn safe(p: &Path) -> bool {
    let k = key(p);
    p.is_absolute()
        && k.as_bytes().get(1) == Some(&b':')
        && k.len() > 3
        && !k[2..].contains(':')
        && !k.split('\\').any(|s| s.ends_with(['.', ' ']))
        && k.as_bytes()[0].is_ascii_alphabetic()
        && !under(&user(), p)
        && !(under(p, &user().join(".codex")) && p != user().join(".codex"))
        && ![
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
        ]
        .iter()
        .filter_map(std::env::var_os)
        .any(|r| under(p, Path::new(&r)))
        && ![".ssh", ".aws", ".azure", ".gnupg", ".kube"]
            .iter()
            .any(|n| under(p, &user().join(n)))
        && !under(p, &user().join("AppData"))
        && !p.ancestors().any(linked)
        && ![
            r"C:\Windows",
            r"C:\Program Files",
            r"C:\Program Files (x86)",
            r"C:\ProgramData",
            r"C:\AppServ\MySQL\data",
        ]
        .iter()
        .any(|s| under(p, Path::new(s)))
}
fn compact(mut v: Vec<P>) -> Vec<P> {
    v.sort_by_key(|p| p.components().count());
    let mut out: Vec<P> = vec![];
    for p in v {
        if !out.iter().any(|r| under(&p, r)) {
            out.push(p)
        }
    }
    out
}
type Pairs = Vec<(P, P)>;
fn translate(p: &Path, m: &Pairs) -> P {
    if let Some((a, b)) = m
        .iter()
        .filter(|(a, _)| under(p, a))
        .max_by_key(|(a, _)| a.components().count())
    {
        if key(a) == key(p) {
            b.clone()
        } else {
            b.join(p.components().skip(a.components().count()).collect::<P>())
        }
    } else {
        p.into()
    }
}
fn hash(p: &Path) -> Result<Vec<u8>> {
    let mut h = Sha256::new();
    std::io::copy(&mut File::open(p)?, &mut h)?;
    Ok(h.finalize().to_vec())
}
fn command(p: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(p);
    c.creation_flags(0x08000000);
    c
}
#[cfg(test)]
mod tests;
#[cfg(test)]
fn idle() -> Result<()> {
    Ok(())
}
#[cfg(not(test))]
fn idle() -> Result<()> {
    let r = command(r"C:\Windows\System32\tasklist.exe")
        .args(["/fo", "csv", "/nh"])
        .output()?;
    ensure!(
        r.status.success()
            && !String::from_utf8_lossy(&r.stdout)
                .to_lowercase()
                .lines()
                .any(|s| [
                    "\"codex.exe\"",
                    "\"chatgpt.exe\"",
                    "\"codex-code-mode-host.exe\""
                ]
                .iter()
                .any(|p| s.starts_with(p))),
        tr(
            "Cierra Codex y ChatGPT por completo antes de continuar.",
            "Close Codex and ChatGPT completely before continuing."
        )
    );
    Ok(())
}
fn logo() -> egui::IconData {
    let image = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .expect("bundled icon")
        .into_rgba8();
    egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}
fn main() -> eframe::Result<()> {
    language::init();
    let options = eframe::NativeOptions {
        centered: true,
        viewport: egui::ViewportBuilder::default()
            .with_icon(logo())
            .with_inner_size([1150., 740.])
            .with_min_inner_size([840., 550.]),
        ..Default::default()
    };
    eframe::run_native(
        "Traslado Codex 3.1  ·  Beta 7",
        options,
        Box::new(|cc| {
            window::center(cc);
            Ok(Box::new(gui::App::new(cc)))
        }),
    )
}
