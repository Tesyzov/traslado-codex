use super::*;
use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit};
use profile::Chat;
use rand::RngCore;
use recovery::{point, publish};
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Info {
    pub roots: Vec<P>,
    pub user: P,
    pub home: P,
    #[serde(default)]
    pub chats: Vec<Chat>,
    pub schema: String,
    #[serde(default)]
    pub fingerprint: String,
    #[serde(default)]
    pub tools: Map<String, String>,
    #[serde(default)]
    pub mysql: bool,
    #[serde(default)]
    pub stats: V,
    #[serde(default)]
    pub apps: V,
}
impl Info {
    pub fn pairs(&self) -> Pairs {
        let mut ps = vec![(self.user.clone(), user())];
        for p in &self.roots {
            ps.push((p.clone(), translate(p, &ps)))
        }
        ps
    }
}
struct Cipher(Aes256Gcm, u64);
impl Cipher {
    fn new(pass: &str, salt: &[u8]) -> Self {
        let mut key = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<Sha256>(pass.as_bytes(), salt, 700000, &mut key);
        Self(Aes256Gcm::new(&key.into()), 0)
    }
    fn put(&mut self, w: &mut impl Write, b: &[u8]) -> Result<()> {
        self.1 += 1;
        let a = self
            .0
            .encrypt((&(self.1 as u128).to_be_bytes()[4..]).into(), b)
            .map_err(|_| anyhow::anyhow!(tr("Error de cifrado", "Encryption failed")))?;
        ensure!(
            a.len() <= 67108864,
            tr("Bloque demasiado grande", "Block too large")
        );
        w.write_all(&(a.len() as u32).to_le_bytes())?;
        w.write_all(&a)?;
        Ok(())
    }
    fn get(&mut self, r: &mut impl Read) -> Result<Vec<u8>> {
        self.1 += 1;
        let mut size = [0; 4];
        r.read_exact(&mut size)?;
        let n = u32::from_le_bytes(size) as usize;
        ensure!(
            (16..=67108864).contains(&n),
            tr("Bloque inválido", "Invalid block")
        );
        let mut a = vec![0; n];
        r.read_exact(&mut a)?;
        self.0
            .decrypt((&(self.1 as u128).to_be_bytes()[4..]).into(), a.as_slice())
            .map_err(|_| {
                anyhow::anyhow!(tr(
                    "Contraseña incorrecta o archivo alterado",
                    "Incorrect password or damaged file"
                ))
            })
    }
    fn copy(&mut self, w: &mut impl Write, r: &mut impl Read) -> Result<u64> {
        let mut d = Sha256::new();
        let mut b = vec![0; 1024 * 1024];
        let mut size = 0;
        loop {
            let n = r.read(&mut b)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            d.update(&b[..n]);
            self.put(w, &b[..n])?;
            point("export-block");
        }
        self.put(w, &[])?;
        self.put(w, &d.finalize())?;
        Ok(size)
    }
}
fn start(path: &Path, pw: &str) -> Result<(BufReader<File>, Cipher, Info)> {
    let mut r = BufReader::new(File::open(path)?);
    let mut magic = [0; 20];
    r.read_exact(&mut magic)?;
    ensure!(
        &magic[..4] == b"CMW2",
        tr("No es un archivo CMW2", "Not a CMW2 file")
    );
    let mut c = Cipher::new(pw, &magic[4..]);
    let info: Info = serde_json::from_slice(&c.get(&mut r)?)?;
    ensure!(
        info.user.is_absolute()
            && info.home == info.user.join(".codex")
            && info.roots.contains(&info.home)
            && info.roots.iter().all(|p| p.is_absolute()
                && !under(&info.user, p)
                && !p
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir)))
            && compact(info.roots.clone()).len() == info.roots.len(),
        tr("Perfil incompatible", "Incompatible profile")
    );
    Ok((r, c, info))
}
pub fn header(path: &Path, pw: &str) -> Result<Info> {
    Ok(start(path, pw)?.2)
}
pub(crate) fn entrypath(name: &str) -> Result<P> {
    if name == "." {
        return Ok(P::new());
    }
    ensure!(
        !name.contains(['\\', ':', '\0', '<', '>', '|', '?', '*', '"'])
            && !name.chars().any(char::is_control)
            && name.split('/').all(|s| !s.is_empty()
                && !s.ends_with(['.', ' '])
                && !matches!(
                    s.split('.').next().unwrap().to_ascii_uppercase().as_str(),
                    "CON" | "NUL" | "AUX" | "PRN"
                )
                && !["COM", "LPT"]
                    .iter()
                    .any(|pre| s.to_uppercase().starts_with(pre)
                        && s.as_bytes().get(3).is_some_and(u8::is_ascii_digit))),
        "{}",
        bi!("Nombre no válido: {name}", "Invalid name: {name}")
    );
    Ok(P::from(name))
}
pub fn read(
    path: &Path,
    pw: &str,
    stage: Option<&Path>,
    l: &Log,
) -> Result<(Info, usize, Vec<String>)> {
    read_checked(path, pw, stage, l, None)
}
pub(crate) fn read_checked(
    path: &Path,
    pw: &str,
    stage: Option<&Path>,
    l: &Log,
    source: Option<&[P]>,
) -> Result<(Info, usize, Vec<String>)> {
    let (mut r, mut c, info) = start(path, pw)?;
    if let Some(roots) = source {
        ensure!(
            roots == info.roots,
            tr("Origen distinto al previsto", "Unexpected source")
        );
    }
    let mut n = 0;
    loop {
        let data = c.get(&mut r)?;
        let o: V = serde_json::from_slice(&data)?;
        if o["end"] == true {
            ensure!(
                r.read(&mut [0])? == 0,
                tr("Datos inesperados", "Unexpected data")
            );
            return Ok((info, n, serde_json::from_value(o["notes"].clone())?));
        }
        let (i, name, dir, mt, len): (i32, String, bool, u64, i64) = serde_json::from_value(o)?;
        ensure!(
            i >= -1 && i < info.roots.len() as i32,
            tr("Índice inválido", "Invalid index")
        );
        let rel = entrypath(&name)?;
        ensure!(
            dir || !rel.as_os_str().is_empty(),
            tr("Archivo sin nombre", "Missing file name")
        );
        if i >= 0 && info.roots[i as usize] == info.home {
            let first = rel
                .iter()
                .next()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            ensure!(
                !first.starts_with("auth.")
                    && !matches!(
                        first.as_str(),
                        "auth.json" | "installation_id" | "cap_sid" | ".sandbox-secrets"
                    ),
                tr(
                    "El archivo contiene identidad local",
                    "Archive contains local identity data"
                )
            );
        }
        let p = stage.map(|s| s.join(i.to_string()).join(&rel));
        if dir {
            if let Some(p) = p {
                fs::create_dir_all(p)?
            }
            continue;
        }
        let mut dst = if let Some(p) = &p {
            fs::create_dir_all(p.parent().unwrap())?;
            Some(File::create_new(p).with_context(|| txt(p))?)
        } else {
            None
        };
        let mut d = Sha256::new();
        let mut size = 0;
        loop {
            let b = c.get(&mut r)?;
            if b.is_empty() {
                break;
            }
            size += b.len() as i64;
            d.update(&b);
            if let Some(f) = dst.as_mut() {
                f.write_all(&b)?;
                point("extract-block");
            }
        }
        let h = c.get(&mut r)?;
        ensure!(
            h == d.finalize().to_vec() && (len == size || len == -1 && size > 0),
            "{}",
            bi!(
                "Error de integridad en {name}",
                "Integrity check failed for {name}"
            )
        );
        if let Some(roots) = source {
            if i >= 0 {
                let src = roots[i as usize].join(&rel);
                ensure!(
                    !src.ancestors().any(linked) && hash(&src).with_context(|| txt(&src))? == h,
                    "{}",
                    bi!(
                        "El contenido cambió durante la copia: {}",
                        "Contents changed during backup: {}",
                        txt(&src)
                    )
                );
            }
        }
        if let Some(f) = dst {
            if mt > 0 {
                f.set_modified(UNIX_EPOCH + std::time::Duration::from_nanos(mt))?;
            }
            f.sync_data()?;
            drop(f);
            ensure!(
                hash(&p.unwrap())? == h,
                "{}",
                bi!("Error al grabar {name}", "Could not write {name}")
            )
        }
        n += 1;
        if n % 500 == 0 {
            log(l, bi!("Verificando {n} archivos…", "Verifying {n} files…"))
        }
    }
}
type Entry = (usize, P, bool, u64, u64);
fn entries(roots: &[P], notes: &mut Vec<String>) -> Result<Vec<Entry>> {
    let mut v = vec![];
    for (i, r) in roots.iter().enumerate() {
        let mut iter = WalkDir::new(r).sort_by_file_name().into_iter();
        while let Some(e) = iter.next() {
            let e = e?;
            let p = e.path();
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            let skip = r == &home()
                && e.depth() == 1
                && ([
                    "auth.json",
                    "installation_id",
                    "cap_sid",
                    ".sandbox",
                    ".sandbox-secrets",
                    ".sandbox-bin",
                    ".tmp",
                    "tmp",
                    "browser",
                    "cache",
                    "thread-writer-locks",
                    "process_manager",
                    "node_repl",
                ]
                .contains(&n.as_str())
                    || n.starts_with("auth.")
                    || n.ends_with(".lock")
                    || n.starts_with("chrome-native-hosts")
                    || n.starts_with(".codex-provisioning-"));
            if e.depth() > 0
                && e.file_type().is_dir()
                && (n.starts_with("migracion-codex-")
                    || n.starts_with("reparacion-codex-")
                    || [".ssh", ".aws", ".azure", ".gnupg", ".kube"].contains(&n.as_str())
                    || under(p, Path::new(r"C:\AppServ\MySQL\data")))
            {
                iter.skip_current_dir();
                notes.push(bi!(
                    "Carpeta privada omitida: {}",
                    "Skipped private folder: {}",
                    txt(p)
                ));
                continue;
            }
            if skip || linked(p) {
                if !skip {
                    notes.push(bi!("Enlace omitido {}", "Skipped link {}", txt(p)))
                }
                if e.file_type().is_dir() {
                    iter.skip_current_dir()
                }
                continue;
            }
            let m = fs::symlink_metadata(p)?;
            ensure!(
                m.is_dir() || m.is_file(),
                tr("Tipo de archivo inesperado", "Unexpected file type")
            );
            v.push((
                i,
                p.to_owned(),
                m.is_dir(),
                // Directory timestamps can change without a change to their children.
                if m.is_dir() {
                    0
                } else {
                    m.modified()?
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos() as u64
                },
                if m.is_dir() { 0 } else { m.len() },
            ));
        }
    }
    Ok(v)
}
const MYSQL_DUMP: &str = r"C:\AppServ\MySQL\bin\mysqldump.exe";
pub fn has_appserv() -> bool {
    Path::new(MYSQL_DUMP).is_file()
}
pub fn export(
    path: &Path,
    pw: &str,
    roots: Vec<P>,
    sql: Option<(String, String)>,
    l: &Log,
) -> Result<String> {
    idle()?;
    let _guard = recovery::lock()?;
    ensure!(
        !recovery::pending(),
        tr(
            "Recupera primero la operación pendiente",
            "Recover the pending operation first"
        )
    );
    ensure!(
        pw.chars().count() >= 12,
        tr("Usa al menos 12 caracteres", "Use at least 12 characters")
    );
    let roots = compact(roots);
    let dir = path
        .parent()
        .context(tr("Elige un archivo", "Choose a file"))?;
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("cmw")),
        tr(
            "El archivo debe terminar en .cmw",
            "The file name must end in .cmw"
        )
    );
    ensure!(
        !path.exists()
            && roots.contains(&home())
            && roots.iter().all(|r| safe(r)
                && r.is_dir()
                && !under(path, r)
                && !under(&dir.canonicalize().unwrap_or_default(), r)),
        tr(
            "Usa un archivo nuevo fuera de la selección y comprueba las carpetas.",
            "Choose a new file outside the selected folders and check the folders."
        )
    );
    log(
        l,
        tr(
            "Validando el perfil y calculando el tamaño…",
            "Checking your profile and calculating the required space…",
        ),
    );
    let chats = profile::inventory(&home())?;
    let fingerprint = profile::fingerprint(&home())?;
    let mut notes = vec![];
    for ch in &chats {
        for (p, _) in &ch.paths {
            if !p.exists() || !roots.iter().any(|r| under(p, r)) {
                notes.push(bi!(
                    "Referencia sin cubrir: {}",
                    "Reference outside the backup: {}",
                    txt(p)
                ))
            }
        }
    }
    let info = Info {
        schema: profile::state(&home())?
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into(),
        home: home(),
        user: user(),
        roots,
        chats,
        fingerprint,
        tools: audit::tools(),
        mysql: sql.is_some(),
        stats: V::Null,
        apps: json!({}),
    };
    let list = entries(&info.roots, &mut notes)?;
    let size: u64 = list.iter().map(|x| x.4 + 300).sum();
    ensure!(
        free(dir)? > size,
        "{}",
        bi!(
            "Se necesitan al menos {:.1} GiB",
            "At least {:.1} GiB required",
            size as f64 / 1073741824.
        )
    );
    let tmp = path.with_extension(format!("{:016x}.parcial", rand::random::<u64>()));
    let mut w = BufWriter::new(File::create_new(&tmp).context(tr(
        "Elige otro nombre, ya existe un parcial o no hay permisos",
        "Choose another name. A partial file already exists or access was denied.",
    ))?);
    let mut salt = [0; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    w.write_all(b"CMW2")?;
    w.write_all(&salt)?;
    let mut c = Cipher::new(pw, &salt);
    c.put(&mut w, &serde_json::to_vec(&info)?)?;
    for (j, (i, p, dir, mt, len)) in list.iter().enumerate() {
        if j % 500 == 0 {
            log(
                l,
                bi!(
                    "Copiando {j} de {} elementos",
                    "Copying {j} of {} items",
                    list.len()
                ),
            )
        }
        let name = if p == &info.roots[*i] {
            ".".into()
        } else {
            p.strip_prefix(&info.roots[*i])?
                .to_str()
                .context(tr("Nombre no Unicode", "Non-Unicode name"))?
                .replace('\\', "/")
        };
        entrypath(&name)?;
        c.put(&mut w, &serde_json::to_vec(&(i, name, dir, mt, len))?)?;
        if !dir {
            ensure!(
                c.copy(&mut w, &mut File::open(p).with_context(|| txt(p))?)? == *len,
                "{}",
                bi!("Cambió {}", "Changed during backup: {}", txt(p))
            )
        }
    }
    if let Some((u, pass)) = sql {
        for x in [
            r"C:\AppServ\MySQL\my.ini",
            r"C:\AppServ\Apache24\conf\httpd.conf",
            r"C:\AppServ\php7\php.ini",
        ] {
            let p = Path::new(x);
            if p.is_file() {
                c.put(
                    &mut w,
                    &serde_json::to_vec(&(
                        -1,
                        p.file_name().unwrap().to_string_lossy(),
                        false,
                        0,
                        p.metadata()?.len(),
                    ))?,
                )?;
                c.copy(&mut w, &mut File::open(p)?)?;
            }
        }
        log(l, tr("Exportando MySQL…", "Exporting MySQL…"));
        let mut child = command(MYSQL_DUMP)
            .args([
                "--no-defaults",
                "--host=127.0.0.1",
                "--port=3306",
                "--single-transaction",
                "--quick",
                "--routines",
                "--events",
                "--triggers",
                "--hex-blob",
                "--all-databases",
            ])
            .arg(format!("--user={u}"))
            .env("MYSQL_PWD", pass)
            .stdout(Stdio::piped())
            .spawn()?;
        c.put(&mut w, br#"[-1,"MySQL.sql",false,0,-1]"#)?;
        let n = c.copy(&mut w, &mut child.stdout.take().unwrap());
        if n.is_err() {
            let _ = child.kill();
        }
        ensure!(
            child.wait()?.success() && n? > 0,
            tr("Error al exportar MySQL", "MySQL export failed")
        )
    } else if has_appserv() {
        notes.push(tr("Sin volcado MySQL", "No MySQL dump").into())
    }
    idle()?;
    notes.sort();
    notes.dedup();
    c.put(
        &mut w,
        &serde_json::to_vec(&json!({"end":true,"notes":notes}))?,
    )?;
    w.flush()?;
    w.get_ref().sync_all()?;
    drop(w);
    point("export-flushed");
    log(
        l,
        tr(
            "Comparando la copia cifrada con el contenido del origen…",
            "Comparing the encrypted backup with the source…",
        ),
    );
    let (_, n, notes) = read_checked(&tmp, pw, None, l, Some(&info.roots))?;
    idle()?;
    let end = entries(&info.roots, &mut vec![])?;
    if list != end {
        let pos = list
            .iter()
            .zip(&end)
            .position(|(a, b)| a != b)
            .unwrap_or(list.len().min(end.len()));

        let item = list.get(pos).or_else(|| end.get(pos)).context(tr(
            "Inventario inconsistente",
            "Inconsistent file inventory",
        ))?;
        bail!(
            "{}",
            bi!(
                "Cambió el contenido o los metadatos durante la copia. Revisa {} y repite.",
                "File contents or metadata changed during backup. Check {} and try again.",
                txt(&item.1)
            )
        );
    }
    drop(end);

    ensure!(
        !path.exists(),
        tr("Ya existe el destino", "Destination already exists")
    );
    point("export-verified");
    publish(&tmp, path)?;
    point("export-finished");
    Ok(bi!(
        "{n} archivos verificados. {}\n{}",
        "{n} files verified. {}\n{}",
        txt(path),
        notes.join("\n")
    ))
}

pub fn validate(info: &Info, m: &Pairs) -> Result<()> {
    ensure!(
        m.len() >= 2
            && m[0] == (info.user.clone(), user())
            && translate(&info.home, m) == home()
            && info.roots.iter().all(|p| m.iter().any(|(a, _)| a == p)),
        tr("Mapa de perfil no válido", "Invalid profile map")
    );
    ensure!(
        m.iter().map(|(a, _)| key(a)).collect::<Set<_>>().len() == m.len(),
        tr("Origen duplicado", "Duplicate source")
    );
    let mut dest = vec![];
    for (a, b) in &m[1..] {
        ensure!(
            safe(b)
                && !under(b, &user().join("AppData"))
                && !under(b, &user().join("Start Menu"))
                && (!b.exists() || b.is_dir())
                && (a == &info.home || !under(b, &home()))
                && !a
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir)),
            "{}",
            bi!("Destino no válido: {}", "Invalid destination: {}", txt(b))
        );
        ensure!(
            info.roots.contains(a)
                || (!under(a, &info.home) && info.roots.iter().any(|r| under(a, r))),
            tr("Origen no válido", "Invalid source")
        );
        dest.push(b.clone());
    }
    ensure!(
        compact(dest).len() == m.len() - 1,
        tr(
            "Los destinos deben ser distintos y no estar anidados.",
            "Destinations must be separate and cannot be nested."
        )
    );
    Ok(())
}
pub(crate) fn copy_verified(a: &Path, b: &Path) -> Result<()> {
    let tmp = b.with_file_name(format!(".traslado-{:016x}.parcial", rand::random::<u64>()));
    let mut out = File::create_new(&tmp)?;
    let mut src = File::open(a)?;
    let mut block = vec![0; 1024 * 1024];
    loop {
        let n = src.read(&mut block)?;
        if n == 0 {
            break;
        }
        out.write_all(&block[..n])?;
        point("transfer-block");
    }
    out.set_modified(a.metadata()?.modified()?)?;
    out.sync_all()?;
    drop(out);
    ensure!(
        hash(a)? == hash(&tmp)?,
        "{}",
        bi!("Error al copiar {}", "Could not copy {}", txt(b))
    );
    point("transfer-verified");
    publish(&tmp, b)
}
fn merge(a: &Path, b: &Path, conf: &mut Vec<P>, moves: &mut File) -> Result<()> {
    if b.ancestors().any(linked) {
        conf.push(b.into());
        return Ok(());
    }
    if !b.exists() {
        fs::create_dir_all(b.parent().unwrap())?;
        writeln!(moves, "{}", json!([a, b]))?;
        moves.sync_data()?;
        if a.components().next() == b.components().next() {
            publish(a, b).with_context(|| txt(b))?;
            return Ok(());
        }
        if a.is_dir() {
            fs::create_dir(b)?
        } else {
            copy_verified(a, b)?;
            return Ok(());
        }
    }
    if a.is_dir() && b.is_dir() {
        for e in fs::read_dir(a)? {
            let e = e?;
            merge(&e.path(), &b.join(e.file_name()), conf, moves)?
        }
    } else if !(a.is_file() && b.is_file() && hash(a)? == hash(b)?) {
        conf.push(b.into())
    }
    Ok(())
}
pub struct Restored {
    pub dir: P,
    pub conflicts: Vec<P>,
    pub warnings: Vec<String>,
}
pub fn restore(path: &Path, pw: &str, info: &Info, m: &Pairs, l: &Log) -> Result<Restored> {
    idle()?;
    let _guard = recovery::lock()?;
    ensure!(
        !recovery::pending(),
        tr(
            "Hay otra restauración pendiente",
            "Another restore is pending"
        )
    );
    validate(info, m)?;
    ensure!(
        !m[1..].iter().any(|(_, b)| under(path, b)),
        tr(
            "Coloca el respaldo fuera de los destinos.",
            "Keep the backup outside the destination folders."
        )
    );
    ensure!(
        !linked(&home()),
        tr(
            "El perfil de destino es un enlace",
            "Destination profile is a link"
        )
    );
    if let Ok(s) = profile::state(&home()) {
        ensure!(
            s.file_name().unwrap().to_string_lossy() == info.schema,
            tr(
                "Versión de base diferente. Iguala las versiones de Codex.",
                "Database version mismatch. Use matching versions of Codex."
            )
        )
    }
    ensure!(
        free(&user())? > path.metadata()?.len() + 536870912,
        tr(
            "Falta espacio en la unidad del perfil",
            "Not enough free space on the profile drive"
        )
    );
    // Authenticate the entire file before creating any plaintext on disk.
    log(
        l,
        tr(
            "Verificando la copia antes de extraer los archivos…",
            "Verifying backup before extracting files…",
        ),
    );
    let (checked, _, _) = read(path, pw, None, l)?;
    ensure!(
        serde_json::to_value(&checked)? == serde_json::to_value(info)?,
        tr("Cambió la copia seleccionada", "Selected backup changed")
    );
    let dir = user().join(format!(
        "Migracion-Codex-{}-{:08x}",
        now(),
        rand::random::<u32>()
    ));
    ensure!(
        !m[1..].iter().any(|(_, b)| under(b, &dir) || under(&dir, b)),
        tr(
            "Destino dentro de recuperación",
            "Destination inside the recovery folder"
        )
    );
    fs::create_dir(&dir)?;
    recovery::begin(&dir)?;
    point("prepared");
    let stage = dir.join("Archivos");
    fs::create_dir(&stage)?;
    let (current, n, mut notes) = read(path, pw, Some(&stage), l)
        .with_context(|| bi!("Preparación en {}", "Staging in {}", txt(&dir)))?;
    ensure!(
        serde_json::to_value(&current)? == serde_json::to_value(info)?,
        tr("Cambió el archivo", "File changed")
    );
    idle()?;
    let h = stage.join(
        info.roots
            .iter()
            .position(|p| p == &info.home)
            .unwrap()
            .to_string(),
    );
    point("extracted");
    let before = profile::fingerprint(&h)?;
    ensure!(
        info.fingerprint.is_empty() || info.fingerprint == before,
        tr(
            "El historial o la organización no coinciden con el origen.",
            "Chat history or organization differs from the source."
        )
    );
    profile::adapt(&h, m)?;
    ensure!(
        profile::fingerprint(&h)? == before,
        tr(
            "Cambió el historial al adaptar rutas.",
            "History changed while updating paths."
        )
    );
    recovery::save(&dir.join("Perfil.sha256"), before.as_bytes())?;
    point("adapted");
    let chats = profile::inventory(&h)?;
    for c in &info.chats {
        if let Some((a, _)) = c.paths.iter().find(|(_, k)| k.starts_with("Trabajo")) {
            ensure!(
                chats.iter().any(|x| x.id == c.id
                    && x.paths.iter().any(|(p, _)| key(p) == key(&translate(a, m)))),
                "{}",
                bi!(
                    "Ruta de chat incompatible: {}",
                    "Incompatible chat path: {}",
                    c.id
                )
            )
        }
    }
    for x in ["auth.json", "installation_id", "cap_sid"] {
        ensure!(
            !linked(&home().join(x)),
            tr(
                "Identidad enlazada, se canceló la restauración",
                "Linked identity detected. Restore canceled"
            )
        );
        if home().join(x).is_file() {
            fs::copy(home().join(x), h.join(x))?;
            File::options().write(true).open(h.join(x))?.sync_data()?;
        }
    }
    if stage.join("-1").is_dir() {
        fs::rename(stage.join("-1"), dir.join("Servidor"))?
    }
    let mut jobs = vec![];
    let mut pairs = m[1..].to_vec();
    pairs.sort_by_key(|(a, _)| std::cmp::Reverse(a.components().count()));
    for (i, (a, b)) in pairs.iter().enumerate() {
        if a == &info.home {
            continue;
        }
        let j = info
            .roots
            .iter()
            .position(|r| under(a, r))
            .context(tr("Raíz ausente", "Missing root folder"))?;
        let mut src = stage.join(j.to_string());
        if a != &info.roots[j] {
            let sub = src.join(
                a.components()
                    .skip(info.roots[j].components().count())
                    .collect::<P>(),
            );
            src = stage.join(format!("Proyecto-{i}"));
            fs::rename(&sub, &src).with_context(|| txt(a))?;
        }
        ensure!(src.is_dir(), "{}", bi!("Falta {}", "Missing {}", txt(a)));
        jobs.push((src, b.clone()));
    }
    let mut conf = vec![];
    let mut moves = File::create_new(dir.join("Movimientos.jsonl"))?;
    let tools = audit::tools();
    for k in info.tools.keys() {
        if !tools.contains_key(k) {
            notes.push(bi!("Herramienta no localizada: {k}", "Tool not found: {k}"))
        }
    }
    recovery::save(&dir.join("Rutas.json"), &serde_json::to_vec_pretty(m)?)?;
    for (a, b) in jobs {
        log(l, bi!("Restaurando {}", "Restoring {}", txt(&b)));
        merge(&a, &b, &mut conf, &mut moves)
            .with_context(|| bi!("Revisa {}", "Check {}", txt(&dir)))?;
        point("project");
    }
    recovery::save(
        &dir.join("Informe.json"),
        &serde_json::to_vec_pretty(
            &json!({"archivos":n,"conflictos":conf,"cantidad_avisos":notes.len(),"numero_chats":chats.len()}),
        )?,
    )?;
    idle()?;
    point("before-swap");
    let prev = dir.join("Codex-anterior");
    if home().exists() {
        publish(&home(), &prev)?;
        point("previous-moved");
    }
    if let Err(e) = publish(&h, &home()) {
        if prev.exists() {
            publish(&prev, &home())?
        }
        return Err(e);
    }
    point("activated");
    if profile::fingerprint(&home()).ok().as_ref() != Some(&before) {
        publish(&home(), &h)?;
        if prev.exists() {
            publish(&prev, &home())?
        }
        bail!(tr(
            "El perfil no pasó la validación, se revirtió.",
            "Profile verification failed. Changes rolled back."
        ))
    }
    point("validated");
    recovery::finish(&dir, true)?;
    point("completed");
    Ok(Restored {
        dir,
        conflicts: conf,
        warnings: notes,
    })
}

fn free(p: &Path) -> Result<u64> {
    #[cfg(test)]
    if crate::tests::LOW_SPACE.with(|v| v.get()) {
        return Ok(0);
    }
    Ok(fs2::available_space(p)?)
}
