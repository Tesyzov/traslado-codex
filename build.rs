use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = env::var_os("RC")
        .map(PathBuf::from)
        .or_else(|| {
            let kits = PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
            fs::read_dir(kits)
                .ok()?
                .flatten()
                .map(|p| p.path().join("x64/rc.exe"))
                .filter(|p| p.is_file())
                .max()
        })
        .unwrap_or_else(|| "rc.exe".into());
    let script = out.join("icon.rc");
    let res = out.join("icon.res");
    fs::write(&script, "1 ICON \"assets/app.ico\"\n").unwrap();
    assert!(Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(script)
        .status()
        .expect("Install Windows SDK or set RC to rc.exe")
        .success());
    println!("cargo:rustc-link-arg-bin=TrasladoCodex3={}", res.display());
}
