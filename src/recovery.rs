//! Crash recovery only changes a missing profile, never an existing one.
use super::*;
use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt};

// No MOVEFILE_REPLACE_EXISTING: a name claimed by another process wins.
// MOVEFILE_WRITE_THROUGH asks Windows to finish the move before returning.
#[link(name = "kernel32")]
extern "system" {
    fn MoveFileExW(src: *const u16, dst: *const u16, flags: u32) -> i32;
}
fn wide(p: &Path) -> Result<Vec<u16>> {
    ensure!(
        p.is_absolute(),
        tr(
            "Se requiere una ruta absoluta",
            "An absolute path is required"
        )
    );
    let p = std::path::absolute(p)?;
    let mut v: Vec<u16> = p.as_os_str().encode_wide().collect();
    ensure!(!v.contains(&0), tr("Ruta no válida", "Invalid path"));
    if !v.starts_with(&[92, 92]) {
        v.splice(0..0, [92, 92, 63, 92]);
    }
    v.push(0);
    Ok(v)
}
pub fn publish(a: &Path, b: &Path) -> Result<()> {
    let a = wide(a)?;
    let b = wide(b)?;
    // SAFETY: both vectors are NUL terminated, live and immutable during this synchronous call.
    if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 8) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

fn marker() -> P {
    user().join(".traslado-codex-pendiente.json")
}
pub fn pending() -> bool {
    fs::symlink_metadata(marker()).is_ok()
}
pub fn lock() -> Result<File> {
    let p = user().join(".traslado-codex.lock");
    ensure!(
        !linked(&p),
        tr(
            "No se admite un bloqueo enlazado",
            "Linked lock files are not supported"
        )
    );
    File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .share_mode(0)
        .custom_flags(0x00200000)
        .open(p)
        .context(tr(
            "Otra operación está activa o no se puede bloquear el perfil",
            "Another operation is running or the profile could not be locked",
        ))
}

#[derive(Serialize, Deserialize)]
struct Pending {
    folder: String,
    previous: bool,
}
pub fn begin(dir: &Path) -> Result<()> {
    let note = Pending {
        folder: dir
            .file_name()
            .context(tr("Directorio no válido", "Invalid directory"))?
            .to_string_lossy()
            .into(),
        previous: home().try_exists()?,
    };
    let tmp = dir.join("Pendiente.tmp");
    save(&tmp, &serde_json::to_vec(&note)?)?;
    publish(&tmp, &marker())
}
pub fn save(path: &Path, data: &[u8]) -> Result<()> {
    let mut f = File::create_new(path)?;
    f.write_all(data)?;
    f.sync_all()?;
    Ok(())
}
pub fn finish(dir: &Path, normal: bool) -> Result<()> {
    publish(
        &marker(),
        &dir.join(if normal {
            "Finalizado.json"
        } else {
            "Interrumpido.json"
        }),
    )
}
pub fn recover() -> Result<String> {
    let _guard = lock()?;
    if !pending() {
        return Ok(tr("No hay recuperación pendiente.", "No recovery pending.").into());
    }
    idle()?;
    ensure!(
        !linked(&marker()) && marker().metadata()?.len() < 512,
        tr("Registro de recuperación no válido", "Invalid recovery log")
    );
    let note: Pending = serde_json::from_slice(&fs::read(marker())?)?;
    ensure!(
        Regex::new(r"^Migracion-Codex-[0-9]{1,20}-[a-f0-9]{8}$")?.is_match(&note.folder),
        tr("Nombre de recuperación no válido", "Invalid recovery name")
    );
    let dir = user().join(&note.folder);
    let prev = dir.join("Codex-anterior");
    ensure!(
        dir.is_dir() && ![&dir, &prev, &home()].iter().any(|p| linked(p)),
        tr(
            "Directorio ausente o enlazado",
            "Missing or linked directory"
        )
    );
    let mut msg = tr(
        "El perfil anterior se conservó. Repite la restauración con la misma copia.",
        "Previous profile preserved. Repeat the restore using the same backup.",
    );
    if prev.try_exists()? && !home().try_exists()? {
        ensure!(
            note.previous && prev.is_dir(),
            "{}",
            bi!(
                "Perfil inesperado. Revisa {}",
                "Unexpected profile. Check {}",
                txt(&dir)
            )
        );
        publish(&prev, &home())?;
        msg = tr(
            "Se recuperó el perfil anterior. Repite la restauración.",
            "Previous profile recovered. Repeat the restore.",
        );
    } else if prev.try_exists()? || (!note.previous && home().try_exists()?) {
        let stamp = dir.join("Perfil.sha256");
        ensure!(
            !linked(&stamp)
                && stamp.is_file()
                && stamp.metadata()?.len() == 64
                && profile::fingerprint(&home())? == fs::read_to_string(stamp)?,
            "{}",
            bi!(
                "Hay un perfil diferente. No se reemplazó. Revisa {}",
                "Different profile found. It was left untouched. Check {}",
                txt(&dir)
            )
        );
        msg=tr("El perfil restaurado ya estaba activo y pasó la verificación. Comprueba los proyectos y conflictos.", "The restored profile was already active and passed verification. Check your projects and conflicts.");
    } else {
        ensure!(
            !note.previous || home().try_exists()?,
            "{}",
            bi!(
                "No aparece el perfil anterior. Revisa {}",
                "Previous profile not found. Check {}",
                txt(&dir)
            )
        );
        if !note.previous {
            msg = tr(
                "No se activó ningún perfil. Repite la restauración.",
                "No profile was activated. Repeat the restore.",
            );
        }
    }
    finish(&dir, false)?;
    Ok(bi!(
        "{msg} Carpeta privada: {}",
        "{msg} Private folder: {}",
        txt(&dir)
    ))
}

// Tests signal the parent, which terminates this child without unwinding.
#[inline]
pub fn point(_stage: &str) {
    #[cfg(test)]
    if std::env::var("TRASLADO_TEST_STAGE").as_deref() == Ok(_stage) {
        let signal = P::from(std::env::var_os("TRASLADO_TEST_SIGNAL").unwrap());
        File::create_new(signal).unwrap();
        std::thread::sleep(std::time::Duration::from_secs(40));
        panic!("Parent failed to interrupt worker")
    }
}
