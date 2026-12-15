use super::*;
use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit};
use profile::Chat;
use rand::RngCore;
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
            .map_err(|_| anyhow::anyhow!("Error de cifrado"))?;
        ensure!(a.len() <= 67108864, "Bloque demasiado grande");
        w.write_all(&(a.len() as u32).to_le_bytes())?;
        w.write_all(&a)?;
        Ok(())
    }
    fn get(&mut self, r: &mut impl Read) -> Result<Vec<u8>> {
        self.1 += 1;
        let mut size = [0; 4];
        r.read_exact(&mut size)?;
        let n = u32::from_le_bytes(size) as usize;
        ensure!((16..=67108864).contains(&n), "Bloque inválido");
        let mut a = vec![0; n];
        r.read_exact(&mut a)?;
        self.0
            .decrypt((&(self.1 as u128).to_be_bytes()[4..]).into(), a.as_slice())
            .map_err(|_| anyhow::anyhow!("Contraseña incorrecta o archivo alterado"))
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
    ensure!(&magic[..4] == b"CMW2", "No es un archivo CMW2");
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
        "Perfil incompatible"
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
        "Nombre no válido: {name}"
    );
    Ok(P::from(name))
}
pub fn read(
    path: &Path,
    pw: &str,
    stage: Option<&Path>,
    l: &Log,
) -> Result<(Info, usize, Vec<String>)> {
    let (mut r, mut c, info) = start(path, pw)?;
    let mut n = 0;
    loop {
        let data = c.get(&mut r)?;
        let o: V = serde_json::from_slice(&data)?;
        if o["end"] == true {
            ensure!(r.read(&mut [0])? == 0, "Datos inesperados");
            return Ok((info, n, serde_json::from_value(o["notes"].clone())?));
        }
        let (i, name, dir, mt, len): (i32, String, bool, u64, i64) = serde_json::from_value(o)?;
        ensure!(i >= -1 && i < info.roots.len() as i32, "Índice inválido");
        let rel = entrypath(&name)?;
        ensure!(dir || !rel.as_os_str().is_empty(), "Archivo sin nombre");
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
                "El archivo contiene identidad local"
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
                f.write_all(&b)?
            }
        }
        let h = c.get(&mut r)?;
        ensure!(
            h == d.finalize().to_vec() && (len == size || len == -1 && size > 0),
            "Error de integridad en {name}"
        );
        if let Some(f) = dst {
            if mt > 0 {
                f.set_modified(UNIX_EPOCH + std::time::Duration::from_nanos(mt))?;
            }
            drop(f);
            ensure!(hash(&p.unwrap())? == h, "Error al grabar {name}")
        }
        n += 1;
        if n % 500 == 0 {
            log(l, format!("Verificando {n} archivos…"))
        }
    }
}
fn entries(roots: &[P], notes: &mut Vec<String>) -> Result<Vec<(usize, P, bool, u64, u64)>> {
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
                notes.push(format!("Carpeta privada omitida: {}", txt(p)));
                continue;
            }
            if skip || linked(p) {
                if !skip {
                    notes.push(format!("Enlace omitido {}", txt(p)))
                }
                if e.file_type().is_dir() {
                    iter.skip_current_dir()
                }
                continue;
            }
            let m = e.metadata()?;
            v.push((
                i,
                p.to_owned(),
                m.is_dir(),
                m.modified()?
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as u64,
                if m.is_dir() { 0 } else { m.len() },
            ));
        }
    }
    Ok(v)
}
pub fn export(
    path: &Path,
    pw: &str,
    roots: Vec<P>,
    sql: Option<(String, String)>,
    l: &Log,
) -> Result<String> {
    idle()?;
    ensure!(pw.chars().count() >= 12, "Usa al menos 12 caracteres");
    let roots = compact(roots);
    let dir = path.parent().context("Elige un archivo")?;
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("cmw")),
        "El archivo debe terminar en .cmw"
    );
    ensure!(
        !path.exists()
            && roots.contains(&home())
            && roots.iter().all(|r| safe(r)
                && r.is_dir()
                && !under(path, r)
                && !under(&dir.canonicalize().unwrap_or_default(), r)),
        "Usa un archivo nuevo fuera de la selección y comprueba las carpetas."
    );
    log(l, "Validando el perfil y calculando el tamaño…");
    let chats = profile::inventory(&home())?;
    let fingerprint = profile::fingerprint(&home())?;
    let mut notes = vec![];
    for ch in &chats {
        for (p, _) in &ch.paths {
            if !p.exists() || !roots.iter().any(|r| under(p, r)) {
                notes.push(format!("Referencia sin cubrir: {}", txt(p)))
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
        fs2::available_space(dir)? > size,
        "Se necesitan al menos {:.1} GiB",
        size as f64 / 1073741824.
    );
    let tmp = path.with_extension("parcial");
    let mut w = BufWriter::new(
        File::create_new(&tmp)
            .context("Elige otro nombre, ya existe un parcial o no hay permisos")?,
    );
    let mut salt = [0; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    w.write_all(b"CMW2")?;
    w.write_all(&salt)?;
    let mut c = Cipher::new(pw, &salt);
    c.put(&mut w, &serde_json::to_vec(&info)?)?;
    for (j, (i, p, dir, mt, len)) in list.iter().enumerate() {
        if j % 500 == 0 {
            log(l, format!("Copiando {j} de {} elementos", list.len()))
        }
        let name = if p == &info.roots[*i] {
            ".".into()
        } else {
            p.strip_prefix(&info.roots[*i])?
                .to_str()
                .context("Nombre no Unicode")?
                .replace('\\', "/")
        };
        entrypath(&name)?;
        c.put(&mut w, &serde_json::to_vec(&(i, name, dir, mt, len))?)?;
        if !dir {
            ensure!(
                c.copy(&mut w, &mut File::open(p).with_context(|| txt(p))?)? == *len,
                "Cambió {}",
                txt(p)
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
        log(l, "Exportando MySQL…");
        let mut child = command(r"C:\AppServ\MySQL\bin\mysqldump.exe")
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
        ensure!(child.wait()?.success() && n? > 0, "Error al exportar MySQL")
    } else {
        notes.push("Sin volcado MySQL".into())
    }
    idle()?;
    ensure!(
        entries(&info.roots, &mut vec![])? == list,
        "Cambió algún archivo durante la copia, cierra los programas y repite."
    );
    notes.sort();
    notes.dedup();
    c.put(
        &mut w,
        &serde_json::to_vec(&json!({"end":true,"notes":notes}))?,
    )?;
    w.flush()?;
    w.get_ref().sync_all()?;
    drop(w);
    let (_, n, notes) = read(&tmp, pw, None, l)?;
    ensure!(!path.exists(), "Ya existe el destino");
    fs::rename(tmp, path)?;
    Ok(format!(
        "{n} archivos verificados. {}\n{}",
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
        "Mapa de perfil no válido"
    );
    ensure!(
        m.iter().map(|(a, _)| key(a)).collect::<Set<_>>().len() == m.len(),
        "Origen duplicado"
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
            "Destino no válido: {}",
            txt(b)
        );
        ensure!(
            info.roots.contains(a)
                || (!under(a, &info.home) && info.roots.iter().any(|r| under(a, r))),
            "Origen no válido"
        );
        dest.push(b.clone());
    }
    ensure!(
        compact(dest).len() == m.len() - 1,
        "Los destinos deben ser distintos y no estar anidados."
    );
    Ok(())
}
fn merge(a: &Path, b: &Path, conf: &mut Vec<P>, moves: &mut File) -> Result<()> {
    if linked(b) {
        conf.push(b.into());
        return Ok(());
    }
    if !b.exists() {
        fs::create_dir_all(b.parent().unwrap())?;
        writeln!(moves, "{}", json!([a, b]))?;
        if a.components().next() == b.components().next() {
            fs::rename(a, b).with_context(|| txt(b))?;
            return Ok(());
        }
        if a.is_dir() {
            fs::create_dir(b)?
        } else {
            let mut out = File::create_new(b)?;
            std::io::copy(&mut File::open(a)?, &mut out)?;
            out.set_modified(a.metadata()?.modified()?)?;
            drop(out);
            ensure!(hash(a)? == hash(b)?, "Error al copiar {}", txt(b));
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
    validate(info, m)?;
    ensure!(
        !m[1..].iter().any(|(_, b)| under(path, b)),
        "Coloca el respaldo fuera de los destinos."
    );
    ensure!(!linked(&home()), "El perfil de destino es un enlace");
    if let Ok(s) = profile::state(&home()) {
        ensure!(
            s.file_name().unwrap().to_string_lossy() == info.schema,
            "Versión de base diferente. Iguala las versiones de Codex."
        )
    }
    ensure!(
        fs2::available_space(user())? > path.metadata()?.len() + 536870912,
        "Falta espacio en la unidad del perfil"
    );
    // Authenticate the entire file before creating any plaintext on disk.
    log(l, "Verificando la copia antes de extraer los archivos…");
    let (checked, _, _) = read(path, pw, None, l)?;
    ensure!(
        serde_json::to_value(&checked)? == serde_json::to_value(info)?,
        "Cambió la copia seleccionada"
    );
    let dir = user().join(format!(
        "Migracion-Codex-{}-{:08x}",
        now(),
        rand::random::<u32>()
    ));
    ensure!(
        !m[1..].iter().any(|(_, b)| under(b, &dir) || under(&dir, b)),
        "Destino dentro de recuperación"
    );
    fs::create_dir(&dir)?;
    let stage = dir.join("Archivos");
    fs::create_dir(&stage)?;
    let (current, n, mut notes) =
        read(path, pw, Some(&stage), l).with_context(|| format!("Preparación en {}", txt(&dir)))?;
    ensure!(
        serde_json::to_value(&current)? == serde_json::to_value(info)?,
        "Cambió el archivo"
    );
    idle()?;
    let h = stage.join(
        info.roots
            .iter()
            .position(|p| p == &info.home)
            .unwrap()
            .to_string(),
    );
    let before = profile::fingerprint(&h)?;
    ensure!(
        info.fingerprint.is_empty() || info.fingerprint == before,
        "El historial o la organización no coinciden con el origen."
    );
    profile::adapt(&h, m)?;
    ensure!(
        profile::fingerprint(&h)? == before,
        "Cambió el historial al adaptar rutas."
    );
    let chats = profile::inventory(&h)?;
    for c in &info.chats {
        if let Some((a, _)) = c.paths.iter().find(|(_, k)| k.starts_with("Trabajo")) {
            ensure!(
                chats.iter().any(|x| x.id == c.id
                    && x.paths.iter().any(|(p, _)| key(p) == key(&translate(a, m)))),
                "Ruta de chat incompatible: {}",
                c.id
            )
        }
    }
    for x in ["auth.json", "installation_id", "cap_sid"] {
        ensure!(
            !linked(&home().join(x)),
            "Identidad enlazada, se canceló la restauración"
        );
        if home().join(x).is_file() {
            fs::copy(home().join(x), h.join(x))?;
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
            .context("Raíz ausente")?;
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
        ensure!(src.is_dir(), "Falta {}", txt(a));
        jobs.push((src, b.clone()));
    }
    let mut conf = vec![];
    let mut moves = File::create_new(dir.join("Movimientos.jsonl"))?;
    let tools = audit::tools();
    for k in info.tools.keys() {
        if !tools.contains_key(k) {
            notes.push(format!("Herramienta no localizada: {k}"))
        }
    }
    fs::write(dir.join("Rutas.json"), serde_json::to_vec_pretty(m)?)?;
    for (a, b) in jobs {
        log(l, format!("Restaurando {}", txt(&b)));
        merge(&a, &b, &mut conf, &mut moves).with_context(|| format!("Revisa {}", txt(&dir)))?
    }
    fs::write(
        dir.join("Informe.json"),
        serde_json::to_vec_pretty(
            &json!({"archivos":n,"conflictos":conf,"cantidad_avisos":notes.len(),"numero_chats":chats.len()}),
        )?,
    )?;
    idle()?;
    let prev = dir.join("Codex-anterior");
    if home().exists() {
        fs::rename(home(), &prev)?
    }
    if let Err(e) = fs::rename(&h, home()) {
        if prev.exists() {
            fs::rename(prev, home())?
        }
        return Err(e.into());
    }
    if profile::fingerprint(&home()).ok().as_ref() != Some(&before) {
        fs::rename(home(), &h)?;
        if prev.exists() {
            fs::rename(prev, home())?
        }
        bail!("El perfil no pasó la validación, se revirtió.")
    }
    Ok(Restored {
        dir,
        conflicts: conf,
        warnings: notes,
    })
}
