mod design;
use super::*;
use archive::Info;
use audit::Report;
use design::*;
use egui::{Color32 as C, RichText as T, ScrollArea, Ui};
use profile::Chat;
use rfd::FileDialog;
const TEAL: C = C::from_rgb(0, 107, 95);
const INK: C = C::from_rgb(22, 46, 65);
const WARN: C = C::from_rgb(153, 72, 16);
enum Done {
    Text(String),
    Found(Vec<P>),
    Plan(Info),
    Report(Report, String),
    Restored(archive::Restored, Result<Report>, Vec<Chat>),
}
pub struct App {
    page: usize,
    step: usize,
    folder_filter: String,
    key_restore: String,
    analyzed: bool,
    chats: Vec<Chat>,
    selected: usize,
    roots: Vec<(P, bool)>,
    search: String,
    output: P,
    input: P,
    password: String,
    repeat: String,
    sql: bool,
    login: String,
    secret: String,
    info: Option<Info>,
    pairs: Pairs,
    dir: P,
    excluded: Vec<P>,
    report: Report,
    filter: String,
    job: Option<std::thread::JoinHandle<Result<Done>>>,
    status: Log,
    message: String,
    confirm: usize,
    interrupted: bool,
}
fn open(p: &Path) {
    if let Some(d) = p.ancestors().find(|x| x.is_dir()) {
        let _ = command(r"C:\Windows\explorer.exe").arg(d).spawn();
    }
}
fn primary(ui: &mut Ui, s: &str) -> bool {
    action(ui, s, BLUE, true)
}
fn tag(ui: &mut Ui, s: &str) {
    ui.label(T::new(s).color(TEAL).strong());
}
fn secret(ui: &mut Ui, s: &mut String, h: &str) {
    ui.add(
        egui::TextEdit::singleline(s)
            .password(true)
            .hint_text(h)
            .desired_width(225.),
    );
}
fn pick() -> Option<P> {
    FileDialog::new()
        .add_filter("Copia cifrada", &["cmw"])
        .pick_file()
}
fn pathrow(ui: &mut Ui, p: &Path) {
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Abrir").clicked() {
            open(p)
        }
        if ui.small_button("Copiar ruta").clicked() {
            ui.ctx().copy_text(txt(p))
        }
        ui.label(txt(p));
    });
}
fn roots(chats: &[Chat]) -> Vec<(P, bool)> {
    let ps = profile::roots(chats);
    let mut out: Vec<_> = ps.iter().cloned().map(|p| (p, true)).collect();
    for c in chats {
        for (p, _) in &c.paths {
            if safe(p) && p.is_dir() && !out.iter().any(|(q, on)| p == q || (*on && under(p, q))) {
                out.push((p.clone(), false))
            }
        }
    }
    out
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme(&cc.egui_ctx);
        let mut message = String::new();
        let chats = if recovery::pending() {
            vec![]
        } else {
            profile::inventory(&home()).unwrap_or_else(|e| {
                message = format!("Sin inventario local. Puedes restaurar una copia. {e}");
                vec![]
            })
        };
        Self {
            page: 5,
            step: 0,
            folder_filter: String::new(),
            key_restore: String::new(),
            analyzed: false,
            roots: roots(&chats),
            chats,
            selected: 0,
            search: String::new(),
            output: P::new(),
            input: P::new(),
            password: String::new(),
            repeat: String::new(),
            sql: false,
            login: "root".into(),
            secret: String::new(),
            info: None,
            pairs: vec![],
            dir: P::new(),
            excluded: vec![],
            report: Report::default(),
            filter: String::new(),
            job: None,
            status: Log::default(),
            message,
            confirm: 0,
            interrupted: recovery::pending(),
        }
    }
    fn launch(&mut self, f: impl FnOnce(Log) -> Result<Done> + Send + 'static) {
        let l = self.status.clone();
        log(&l, "Preparando…");
        self.job = Some(std::thread::spawn(move || f(l)));
    }
    fn selected(&self) -> Vec<P> {
        compact(
            self.roots
                .iter()
                .filter(|(_, on)| *on)
                .map(|(p, _)| p.clone())
                .collect(),
        )
    }
    fn include(&mut self, p: P) {
        self.analyzed = false;
        if !safe(&p) || !p.is_dir() {
            self.message = "Carpeta no disponible o protegida.".into();
            return;
        }
        if let Some(row) = self.roots.iter_mut().find(|(x, _)| x == &p) {
            row.1 = true
        } else {
            self.roots.push((p, true))
        }
    }
    fn review(&mut self) {
        let roots = self.selected();
        let m = self.pairs.clone();
        let exc = self.excluded.clone();
        self.launch(move |l| {
            Ok(Done::Report(
                audit::scan(&roots, &m, &exc, &l)?,
                "Análisis completado. Revisa rutas y dependencias.".into(),
            ))
        })
    }
    fn done(&mut self, d: Done) {
        match d {
            Done::Text(t) => {
                self.message = t;
                if self.page == 2 {
                    return;
                }
                self.step = 0;
                self.page = 7;
                self.sql = false;
                self.password.clear();
                self.repeat.clear();
                self.secret.clear()
            }
            Done::Found(ps) => {
                let n = self.roots.len();
                for p in ps {
                    if !self
                        .roots
                        .iter()
                        .any(|(q, on)| p == *q || (*on && under(&p, q)))
                    {
                        self.roots.push((p, false))
                    }
                }
                self.folder_filter.clear();
                self.message = format!(
                    "Nuevos proyectos encontrados   {}. Marca los que quieras incluir.",
                    self.roots.len() - n
                )
            }
            Done::Plan(i) => {
                self.analyzed = false;
                self.pairs = i.pairs();
                self.info = Some(i);
                self.message.clear()
            }
            Done::Report(r, s) => {
                self.message = s;
                self.analyzed = true;
                self.report = r;
                self.filter.clear();
                if self.page != 4 {
                    self.page = 3
                }
            }
            Done::Restored(res, r, chats) => {
                self.dir = res.dir;
                self.excluded = res.conflicts;
                self.roots = self.pairs[1..]
                    .iter()
                    .map(|(_, p)| (p.clone(), true))
                    .collect();
                self.chats = chats;
                self.report = Report::default();
                self.selected = 0;
                self.info = None;
                self.key_restore.clear();
                self.step = 0;
                self.analyzed = r.is_ok();
                self.page = 3;
                self.message = format!(
                    "Restauración terminada. {} conflictos sin sobrescribir. {}\n{}",
                    self.excluded.len(),
                    txt(&self.dir),
                    res.warnings.join("\n")
                );
                match r {
                    Ok(a) => self.report = a,
                    Err(e) => self.message.push_str(&format!("\nAnálisis pendiente: {e}")),
                }
            }
        }
    }
    fn backup(&mut self, ui: &mut Ui) {
        head(
            ui,
            "PC ANTERIOR",
            "Crear una copia",
            "Prepara un archivo cifrado para llevar tus chats y proyectos al otro equipo.",
        );
        steps(ui, self.step, &["Contenido", "Protección", "Resumen"]);
        let ps = self.selected();
        match self.step {
            0 => {
                boxframe().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caption(ui, format!("Chats locales   {}      ·      Carpetas seleccionadas   {}", self.chats.len(), ps.len()));
                    small(ui, "El perfil de Codex guarda tus conversaciones y ajustes. Marca también los proyectos que quieras llevar. Cada carpeta incluye todas sus subcarpetas.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("+ Añadir carpeta").clicked() {
                            if let Some(p) = FileDialog::new().pick_folder() {
                                self.include(p);
                                self.folder_filter.clear()
                            }
                        }
                        if ui.button("Buscar proyectos").clicked() {
                            self.launch(|l| Ok(Done::Found(audit::search(&l))))
                        }
                        if ui.button("Ver carpetas por chat").clicked() {
                            self.page = 1
                        }
                    });
                    ui.add(egui::TextEdit::singleline(&mut self.folder_filter).hint_text("Filtrar por nombre o ubicación").desired_width(f32::INFINITY));
                    let f = self.folder_filter.to_lowercase();
                    let mut shown = false;
                    ScrollArea::vertical().max_height((ui.available_height() - 125.).clamp(130., 380.)).id_salt("roots").show(ui, |ui| {
                        for (p, on) in &mut self.roots {
                            if !txt(p).to_lowercase().contains(&f) {
                                continue;
                            }
                            shown = true;
                            let parent = ps.iter().any(|r| p != r && under(p, r));
                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                if parent {
                                    ui.add_enabled(false, egui::Checkbox::new(&mut true, ""));
                                    tag(ui, "Incluida en otra carpeta");
                                } else {
                                    if ui.add_enabled(*p != home(), egui::Checkbox::new(on, "")).changed() {
                                        self.analyzed = false;
                                    }
                                    if *p == home() {
                                        tag(ui, "Perfil de Codex");
                                    }
                                }
                                if ui.small_button("Abrir").clicked() {
                                    open(p)
                                }
                                ui.label(txt(p));
                            });
                        }
                        if !shown {
                            small(ui, "No hay carpetas que coincidan. Cambia el filtro o añade una carpeta.");
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    if action(
                        ui,
                        "Continuar",
                        BLUE,
                        ps.contains(&home()) && home().is_dir(),
                    ) {
                        self.step = 1
                    }
                    if ui.button("Analizar código y paquetes").clicked() {
                        self.review()
                    }
                });
                if !home().is_dir() {
                    ui.colored_label(
                        WARN,
                        "No se encontró el perfil local. En el PC nuevo elige Restaurar copia.",
                    );
                }
            }
            1 => {
                boxframe().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caption(ui, "¿Dónde quieres guardar la copia?");
                    small(ui, "Elige un archivo nuevo en un disco con espacio suficiente, fuera de las carpetas que vas a copiar.");
                    if ui.button("Elegir ubicación…").clicked() {
                        if let Some(p) = FileDialog::new().set_file_name(format!("Codex-{}.cmw", now())).add_filter("Copia cifrada", &["cmw"]).save_file() {
                            self.output = p
                        }
                    }
                    if self.output.is_absolute() {
                        pathrow(ui, &self.output)
                    }
                    ui.separator();
                    caption(ui, "Crea una contraseña para la copia");
                    small(ui, "Usa al menos 12 caracteres. Guárdala por separado. Sin ella no podrás recuperar tus archivos.");
                    ui.horizontal_wrapped(|ui| {
                        secret(ui, &mut self.password, "Nueva contraseña");
                        secret(ui, &mut self.repeat, "Repetir contraseña");
                    });
                    if self.password.chars().count() < 12 {
                        small(ui, format!("{} de 12 caracteres como mínimo", self.password.chars().count()));
                    } else if self.password != self.repeat {
                        ui.colored_label(WARN, "Las contraseñas aún no coinciden.");
                    } else {
                        tag(ui, "Las contraseñas coinciden")
                    }
                    ui.separator();
                    ui.checkbox(&mut self.sql, "Incluir MySQL y configuración de AppServ (opcional)");
                    if self.sql {
                        small(ui, "Solo para proyectos con un servidor AppServ local. Introduce los datos de MySQL.");
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Cuenta");
                            ui.text_edit_singleline(&mut self.login);
                            secret(ui, &mut self.secret, "Clave MySQL");
                        });
                    }
                });
                let valid = self.output.is_absolute()
                    && !self.output.exists()
                    && !ps.iter().any(|r| under(&self.output, r));
                if self.output.is_absolute() && !valid {
                    ui.colored_label(
                        WARN,
                        "Elige otro nombre o una ubicación fuera de la selección.",
                    );
                }
                ui.horizontal(|ui| {
                    if ui.button("Atrás").clicked() {
                        self.step = 0
                    }
                    if action(
                        ui,
                        "Revisar copia",
                        BLUE,
                        valid
                            && self.password == self.repeat
                            && self.password.chars().count() >= 12,
                    ) {
                        self.step = 2
                    }
                });
            }
            _ => {
                boxframe().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    caption(ui, "Archivo de destino");
                    pathrow(ui, &self.output);
                    ui.separator();
                    caption(ui, format!("Carpetas completas   {}", ps.len()));
                    ScrollArea::vertical().max_height(190.).show(ui, |ui| {
                        for p in ps {
                            ui.label(txt(&p));
                        }
                    });
                    small(
                        ui,
                        if self.sql {
                            "Incluye el volcado de MySQL."
                        } else {
                            "Sin volcado de MySQL."
                        },
                    );
                });
                small(ui, "Cierra Codex y ChatGPT. En el siguiente paso podrás comprobar las referencias ausentes antes de confirmar.");
                ui.horizontal(|ui| {
                    if ui.button("Atrás").clicked() {
                        self.step = 1
                    }
                    if primary(ui, "Crear copia de seguridad") {
                        self.confirm = 1
                    }
                });
            }
        }
    }
    fn chat(&mut self, ui: &mut Ui) {
        let preview = self.info.is_some();
        head(
            ui,
            "HERRAMIENTAS",
            "Chats y carpetas",
            if preview {
                "Estás viendo la copia abierta. Elige un chat para comparar las ubicaciones originales y sus destinos."
            } else {
                "Elige un chat para ver las carpetas que utiliza. Puedes añadir las que falten a la copia."
            },
        );
        if ui
            .button(if preview {
                "Volver a restaurar"
            } else {
                "Volver a crear copia"
            })
            .clicked()
        {
            self.page = if preview { 2 } else { 0 };
        }

        let chats = self.info.as_ref().map(|i| &i.chats).unwrap_or(&self.chats);
        let ps = if let Some(i) = &self.info {
            i.roots.clone()
        } else {
            self.selected()
        };
        if chats.is_empty() {
            small(ui, "No se encontraron conversaciones en este perfil.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("Chats   {}", chats.len()));
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Buscar por título, ID o carpeta")
                    .desired_width(350.),
            );
            if preview {
                tag(ui, "Vista previa del respaldo")
            }
        });
        let filter = self.search.to_lowercase();
        let matches: Vec<_> = chats
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                filter.is_empty()
                    || c.title.to_lowercase().contains(&filter)
                    || c.id.to_lowercase().contains(&filter)
                    || c.paths
                        .iter()
                        .any(|(path, _)| txt(path).to_lowercase().contains(&filter))
            })
            .collect();
        let Some(&(first, _)) = matches.first() else {
            small(
                ui,
                "No se encontraron chats. Prueba con otro nombre o borra el filtro.",
            );
            return;
        };
        if !matches.iter().any(|(i, _)| *i == self.selected) {
            self.selected = first;
        }
        ScrollArea::vertical()
            .max_height((ui.available_height() * 0.38).max(115.))
            .id_salt(("c", &filter))
            .show(ui, |ui| {
                for (i, c) in matches {
                    if ui
                        .selectable_label(
                            self.selected == i,
                            format!("{}{}", if c.pinned { "Fijado   ·   " } else { "" }, c.title),
                        )
                        .on_hover_text(&c.id)
                        .clicked()
                    {
                        self.selected = i
                    }
                }
            });
        ui.separator();
        let mut add = None;
        if let Some(c) = chats.get(self.selected) {
            ui.label(T::new(&c.title).strong());
            if c.paths.is_empty() {
                small(ui, "Este chat no tiene carpetas identificadas.")
            }
            ScrollArea::vertical()
                .id_salt(("paths", self.selected))
                .show(ui, |ui| {
                    for (p, k) in &c.paths {
                        let covered = ps.iter().any(|r| under(p, r));
                        let dest = if preview {
                            translate(p, &self.pairs)
                        } else {
                            p.clone()
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(
                                if covered { TEAL } else { WARN },
                                if !preview && !p.is_dir() {
                                    "Ausente"
                                } else if covered {
                                    "Incluida"
                                } else {
                                    "Sin incluir"
                                },
                            );
                            ui.label(k);
                            if !preview
                                && !covered
                                && p.is_dir()
                                && ui.button("Incluir carpeta").clicked()
                            {
                                add = Some(p.clone())
                            }
                            if preview {
                                ui.label(format!("{}  →", txt(p)));
                            }
                            pathrow(ui, &dest);
                        });
                        ui.separator();
                    }
                });
        }
        if let Some(p) = add {
            self.include(p)
        }
    }
    fn restore(&mut self, ui: &mut Ui) {
        head(
            ui,
            "PC NUEVO",
            "Restaurar una copia",
            "Abre el archivo del PC anterior y revisa dónde quedará cada proyecto.",
        );
        steps(
            ui,
            usize::from(self.info.is_some()),
            &["Abrir copia", "Revisar destinos"],
        );
        if self.info.is_none() {
            boxframe().show(ui, |ui| {
                ui.set_width(ui.available_width());
                caption(ui, "Selecciona tu archivo .cmw");
                small(ui, "Busca la copia cifrada que creaste en el otro PC. Usa solo copias de confianza.");
                if ui.button("Elegir copia…").clicked() {
                    if let Some(p) = pick() {
                        self.input = p;
                        self.key_restore.clear();
                        self.message.clear();
                    }
                }
                if self.input.is_absolute() {
                    pathrow(ui, &self.input)
                }
                ui.separator();
                caption(ui, "Contraseña de la copia");
                secret(ui, &mut self.key_restore, "Introduce la contraseña");
                let ready = self.input.is_file() && !self.key_restore.is_empty();
                ui.horizontal_wrapped(|ui| {
                    if action(ui, "Revisar destinos", GREEN, ready) {
                        let p = self.input.clone();
                        let pw = self.key_restore.clone();
                        self.selected = 0;
                        self.search.clear();
                        self.launch(move |_| Ok(Done::Plan(archive::header(&p, &pw)?)))
                    }
                    if action(ui, "Verificar archivo", BLUE, ready) {
                        let p = self.input.clone();
                        let pw = self.key_restore.clone();
                        self.launch(move |l| {
                            let (_, n, notes) = archive::read(&p, &pw, None, &l)?;
                            Ok(Done::Text(format!("{n} archivos verificados.\n{}", notes.join("\n"))))
                        })
                    }
                });
                small(ui, "Revisar destinos muestra las carpetas sin restaurarlas. Verificar archivo comprueba toda la copia y puede tardar.");
            });
            return;
        }
        if ui.button("Atrás · Cambiar archivo").clicked() {
            self.analyzed = false;
            self.info = None;
            self.pairs.clear();
            self.message.clear();
            self.selected = 0;
            return;
        }
        if let Some(info) = &self.info {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(format!("Ver {} chats y sus rutas", info.chats.len()))
                    .clicked()
                {
                    self.page = 1
                }
                if ui.button("Restablecer destinos").clicked() {
                    self.pairs = info.pairs()
                }
                let check = archive::validate(info, &self.pairs);
                if action(ui, "Restaurar y analizar", GREEN, check.is_ok()) {
                    self.confirm = 2
                }
                if let Err(e) = check {
                    ui.colored_label(WARN, e.to_string());
                }
            });
            small(ui, "El perfil se adapta a tu cuenta de Windows. Para cada proyecto elige su carpeta final, separada de las demás. Cierra Codex y ChatGPT antes de confirmar.");
            let mut sub = Set::new();
            for c in &info.chats {
                for (p, k) in &c.paths {
                    if (k.starts_with("Trabajo") || k.starts_with("Proyecto"))
                        && !under(p, &info.home)
                        && info.roots.iter().any(|r| under(p, r))
                        && !self.pairs.iter().any(|(a, _)| key(a) == key(p))
                    {
                        sub.insert(p.clone());
                    }
                }
            }
            ScrollArea::vertical().show(ui, |ui| {
                for (a, b) in &mut self.pairs[1..] {
                    caption(ui, format!("Antes   ·   {}", txt(a)));
                    ui.horizontal_wrapped(|ui| {
                        if a != &info.home && ui.button("Cambiar destino").clicked() {
                            if let Some(q) = FileDialog::new().pick_folder() {
                                *b = q
                            }
                        }
                        tag(ui, "Ahora");
                        pathrow(ui, b);
                    });
                    ui.separator();
                }
                for p in sub {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Separar proyecto").clicked() {
                            if let Some(q) = FileDialog::new().pick_folder() {
                                self.pairs.push((p.clone(), q))
                            }
                        }
                        ui.label(txt(&p));
                    });
                }
            });
        }
    }
    fn review_ui(&mut self, ui: &mut Ui) {
        let fixes = self.page == 3;
        if fixes {
            head(ui, "HERRAMIENTAS", "Rutas del código", "Algunos programas buscan archivos en el PC anterior. Revisa las ubicaciones que conviene cambiar.");
        } else {
            head(ui, "HERRAMIENTAS", "Dependencias", "Son herramientas y paquetes que necesitan tus proyectos para funcionar. Revisa qué falta antes de instalar.");
        }
        if !self.analyzed {
            boxframe().show(ui, |ui| {
                ui.set_width(ui.available_width());
                caption(ui, "Empieza con un análisis");
                small(ui, "Se revisarán las carpetas marcadas en Crear copia. Si ya restauraste tus proyectos, puedes cargar el archivo Rutas.json de los informes de migración.");
            });
        }

        ui.horizontal_wrapped(|ui| {
            if primary(
                ui,
                if self.analyzed {
                    "Volver a analizar"
                } else {
                    "Analizar proyectos"
                },
            ) {
                self.review()
            }
            if ui.button("Cargar Rutas.json").clicked() {
                if let Some(p) = FileDialog::new().add_filter("Rutas", &["json"]).pick_file() {
                    match fs::read(&p)
                        .ok()
                        .and_then(|b| serde_json::from_slice::<Pairs>(&b).ok())
                    {
                        Some(m)
                            if m.len() > 1
                                && m[0].1 == user()
                                && m[1..].iter().all(|(_, b)| safe(b)) =>
                        {
                            self.dir = user();
                            self.roots = m[1..].iter().map(|(_, b)| (b.clone(), true)).collect();
                            self.pairs = m;
                            self.info = None;
                            self.excluded = serde_json::from_slice::<V>(
                                &fs::read(p.with_file_name("Informe.json")).unwrap_or_default(),
                            )
                            .ok()
                            .and_then(|v| serde_json::from_value(v["conflictos"].clone()).ok())
                            .unwrap_or_default();
                            self.review()
                        }
                        _ => self.message = "Mapa no válido para este equipo".into(),
                    }
                }
            }
            if !self.analyzed {
                return;
            }
            if ui.button("Guardar diagnóstico").clicked() {
                if let Some(p) = FileDialog::new()
                    .set_file_name("Diagnostico.json")
                    .save_file()
                {
                    self.message = match fs::write(
                        p,
                        serde_json::to_vec_pretty(&audit::summary(&self.report)).unwrap(),
                    ) {
                        Ok(()) => {
                            "Resumen guardado sin rutas, nombres de chats ni comandos.".into()
                        }
                        Err(e) => e.to_string(),
                    }
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text("Filtrar por proyecto o ruta"),
            );
        });
        if !self.analyzed {
            return;
        }
        let mut extra = None;
        let r = &mut self.report;
        ui.label(format!("{} archivos de código   /   {} rutas a revisar   /   {} proyectos y manifiestos   /   {} avisos", r.files, r.fixes.len(), r.projects.len(), r.notes.len()));
        let filter = self.filter.to_lowercase();
        if fixes {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Marcar destinos encontrados").clicked() {
                    for x in &mut r.fixes {
                        x.chosen = x.reason == "Destino encontrado" && txt(&x.file).to_lowercase().contains(&filter)
                    }
                }
                if ui.button("Desmarcar").clicked() {
                    for x in &mut r.fixes {
                        x.chosen = false
                    }
                }
                if action(ui, &format!("Corregir seleccionadas ({})", r.fixes.iter().filter(|x| x.chosen).count()), BLUE, r.fixes.iter().any(|x| x.chosen)) {
                    if self.info.is_none() {
                        self.confirm = 3
                    } else {
                        self.message = "La vista previa no permite cambios en código. Completa la restauración.".into()
                    }
                }
            });
            ui.label("Se guardan los originales antes de sustituir el texto seleccionado en cada archivo. Comprueba las coincidencias.");
            ScrollArea::vertical().show(ui, |ui| {
                for x in &mut r.fixes {
                    if !format!("{} {}", txt(&x.file), x.from)
                        .to_lowercase()
                        .contains(&filter)
                    {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut x.chosen, "");
                        ui.label(T::new(format!("{} · línea {}", txt(&x.file), x.line)).strong());
                        if ui.small_button("Abrir").clicked() {
                            open(&x.file)
                        }
                    });
                    ui.colored_label(WARN, format!("{}   •   {}", x.reason, x.from));
                    ui.horizontal_wrapped(|ui| {
                        if x.reason == "Externa a la copia" {
                            let mut source = clean(&x.from.replace("\\\\", "\\"));
                            if source.is_file() {
                                source.pop();
                            }
                            if safe(&source)
                                && ui
                                    .small_button("Incluir carpeta externa en la copia")
                                    .clicked()
                            {
                                extra = Some(source.clone())
                            }
                            if ui.small_button("Abrir ubicación externa").clicked() {
                                open(&source)
                            }
                        }
                        let mut dest = None;
                        if ui.small_button("Localizar archivo").clicked() {
                            dest = FileDialog::new().pick_file()
                        }
                        if ui.small_button("Localizar carpeta").clicked() {
                            dest = FileDialog::new().pick_folder()
                        }
                        if let Some(d) = dest {
                            x.to = txt(&d).replace(
                                '\\',
                                if x.from.contains("\\\\") {
                                    "\\\\"
                                } else if x.from.contains('/') {
                                    "/"
                                } else {
                                    "\\"
                                },
                            );
                            x.reason = "Elegido manualmente".into();
                            x.chosen = true
                        }
                        ui.colored_label(TEAL, &x.to);
                    });
                    ui.separator();
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                if action(
                    ui,
                    &format!(
                        "Instalar seleccionadas ({})",
                        r.projects.iter().filter(|x| x.chosen).count()
                    ),
                    BLUE,
                    r.projects.iter().any(|x| x.chosen),
                ) {
                    if self.info.is_none() {
                        self.confirm = 4
                    } else {
                        self.message = "Completa la restauración antes de instalar.".into()
                    }
                }
                ui.label("Revisa los comandos. Solo para proyectos de confianza.");
            });
            ScrollArea::vertical().id_salt("packages").show(ui, |ui| {
                for (i, x) in r.projects.iter_mut().enumerate() {
                    if !format!("{} {} {}", txt(&x.file), x.tool, x.deps.join(" "))
                        .to_lowercase()
                        .contains(&filter)
                    {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled(!x.plan.is_empty(), egui::Checkbox::new(&mut x.chosen, ""));
                        tag(ui, &x.tool);
                        ui.label(T::new(txt(&x.file)).strong());
                        if ui.small_button("Abrir").clicked() {
                            open(&x.file)
                        }
                    });
                    ui.colored_label(WARN, &x.status);
                    ui.push_id(i, |ui| {
                        ui.collapsing(
                            format!(
                                "{} dependencias o indicios · {} pendientes",
                                x.deps.len(),
                                x.absent.len()
                            ),
                            |ui| {
                                for dep in &x.absent {
                                    ui.colored_label(WARN, dep);
                                }
                                ui.label(x.deps.join("  ·  "));
                            },
                        );
                    });
                    for cmd in &x.plan {
                        ui.monospace(cmd.join(" "));
                    }
                    ui.separator();
                }
                ui.collapsing("Archivos omitidos o no interpretados", |ui| {
                    for s in &r.notes {
                        ui.label(s);
                    }
                });
            });
        }
        if let Some(p) = extra {
            self.include(p.clone());
            self.message = format!(
                "Comprueba la carpeta completa antes de copiar. Se agregó {}",
                txt(&p)
            );
            self.page = 0
        }
    }

    fn execute(&mut self, n: usize) {
        let pw = if n == 2 {
            self.key_restore.clone()
        } else {
            self.password.clone()
        };
        match n {
            1 => {
                let p = self.output.clone();
                let r = self.selected();
                let cred = self.sql.then(|| (self.login.clone(), self.secret.clone()));
                self.launch(move |l| Ok(Done::Text(archive::export(&p, &pw, r, cred, &l)?)))
            }
            2 => {
                let p = self.input.clone();
                let i = self.info.clone().unwrap();
                let m = self.pairs.clone();
                self.launch(move |l| {
                    let res = archive::restore(&p, &pw, &i, &m, &l)?;
                    let roots: Vec<_> = m[1..].iter().map(|(_, b)| b.clone()).collect();
                    let chats = profile::inventory(&home())?;
                    let report = audit::scan(&roots, &m, &res.conflicts, &l);
                    if let Ok(r) = &report {
                        let _ = fs::write(
                            res.dir.join("Diagnostico.json"),
                            serde_json::to_vec_pretty(&audit::summary(r))?,
                        );
                    }
                    Ok(Done::Restored(res, report, chats))
                })
            }
            3 | 4 => {
                let r = self.report.clone();
                let dir = if self.dir.is_absolute() {
                    self.dir.clone()
                } else {
                    user()
                };
                let roots = self.selected();
                let m = self.pairs.clone();
                let exc = self.excluded.clone();
                self.launch(move |l| {
                    let s = if n == 3 {
                        audit::repair(&r, &dir, &l)?
                    } else {
                        audit::install(&r, &l)?
                    };
                    let report = audit::scan(&roots, &m, &exc, &l)?;
                    Ok(Done::Report(report, s))
                })
            }
            _ => {}
        }
    }
}
impl eframe::App for App {
    fn ui(&mut self, root: &mut Ui, _: &mut eframe::Frame) {
        let context = root.ctx().clone();
        let ctx = &context;

        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            match self.job.take().unwrap().join() {
                Ok(Ok(d)) => self.done(d),
                Ok(Err(e)) => self.message = format!("No se completó la operación. {e:#}"),
                Err(_) => self.message = "Operación interrumpida. Revisa el registro.".into(),
            }
        }
        let busy = self.job.is_some();
        if !busy && (self.interrupted || recovery::pending()) {
            egui::CentralPanel::default().show(root, |ui| {
                ui.heading("Restauración interrumpida");
                ui.label("Cierra Codex y ChatGPT antes de continuar. Se comprobará el perfil activo. Si falta y se conservó el anterior, volverá a colocarse en su sitio. Los archivos completos de proyecto se conservarán. Si la migración quedó incompleta tendrás que repetirla.");
                if primary(ui, "Comprobar y recuperar perfil") {
                    match recovery::recover() {
                        Ok(msg) => {
                            self.message = msg;
                            self.interrupted = false;
                            self.analyzed = false;
                            self.step = 0;
                            self.chats = profile::inventory(&home()).unwrap_or_default();
                            self.roots = roots(&self.chats);
                            self.info = None;
                            self.page = 2;
                            self.pairs.clear();
                            self.report = Report::default();
                            self.confirm = 0;
                            self.selected = 0;
                        }
                        Err(e) => self.message = format!("Recuperación pendiente. {e:#}"),
                    }
                }
                ui.label(&self.message);
            });
            return;
        }
        if busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose)
            }
        }
        let active = !busy && self.confirm == 0;
        egui::Panel::left("nav")
            .exact_size(224.)
            .resizable(false)
            .frame(egui::Frame::new().fill(RAIL).inner_margin(14))
            .show(root, |ui| {
                if !active {
                    ui.disable()
                }
                if let Some(page) = rail(ui, self.page) {
                    if self.page == 7 {
                        self.message.clear();
                        self.output.clear();
                    }
                    if page == 0 && self.info.is_some() {
                        self.info = None;
                        self.analyzed = false;
                        self.pairs.clear();
                        self.selected = 0;
                        self.search.clear();
                    }
                    self.page = page;
                    self.filter.clear();
                }
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(25)).show(root, |ui| {
            if !active {
                ui.disable()
            }
            ScrollArea::vertical().id_salt((self.page, self.step, self.info.is_some())).auto_shrink([false, false]).show(ui, |ui| {
                if !(matches!(self.page, 5..=7) || (self.page == 2 && self.message.starts_with("Sin inventario local"))) && (!self.message.is_empty() || self.dir.is_absolute()) {
                    boxframe().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if self.dir.is_absolute() && ui.button("Abrir informes y recuperación").clicked() {
                            open(&self.dir)
                        }
                        if !self.message.is_empty() {
                            ui.horizontal_top(|ui| {
                                if ui.small_button("Cerrar").clicked() {
                                    self.message.clear()
                                }
                                ScrollArea::vertical().id_salt("msg").max_height(85.).show(ui, |ui| {
                                    ui.colored_label(WARN, &self.message);
                                });
                            });
                        }
                    });
                }
                match self.page {
                    0 => self.backup(ui),
                    1 => self.chat(ui),
                    2 => self.restore(ui),
                    5 => {
                        if let Some(page) = landing(ui) {
                            self.page = page;
                            if page == 0 && self.info.is_some() {
                                self.info = None;
                                self.analyzed = false;
                                self.pairs.clear();
                                self.selected = 0;
                                self.search.clear();
                            }
                        }
                    }
                    6 => {
                        head(ui, "AYUDA", "Guía de migración", "Conserva el PC anterior y la copia hasta comprobar que todo funciona.");
                        for (title, body) in [
                            ("1   Crear la copia en el PC anterior", "Cierra Codex y ChatGPT. Revisa Chats y carpetas y añade proyectos externos. Guarda el archivo .cmw en un disco externo. Puede contener datos privados. Conserva la contraseña por separado."),
                            ("2   Restaurar en el PC nuevo", "Instala Codex y ciérralo. Conecta el disco y abre la copia. Verifica sus archivos y revisa los destinos. El perfil anterior se guarda aparte. Los historiales no se mezclan."),
                            ("3   Revisar tus proyectos", "Abre Codex y comprueba chats, fijados y proyectos. Rutas del código permite cambiar ubicaciones antiguas. Dependencias ayuda a instalar paquetes. Revisa cada cambio y prueba tus programas."),
                            ("Si la migración se interrumpe", "No borres los archivos originales. Si la copia quedó incompleta, crea otra con un nombre nuevo. Si la restauración se interrumpió, vuelve a abrir esta aplicación y sigue las indicaciones de recuperación."),
                        ] {
                            boxframe().show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                caption(ui, title);
                                small(ui, body);
                            });
                        }
                    }
                    7 => {
                        head(ui, "PC ANTERIOR", "Copia creada", "Lleva el archivo .cmw al otro PC y elige Restaurar copia. Conserva también la contraseña.");
                        boxframe().show(ui, |ui| {
                            pathrow(ui, &self.output);
                            ui.label(&self.message);
                        });
                        if primary(ui, "Volver al inicio") {
                            self.page = 5;
                            self.message.clear();
                            self.output.clear();
                        }
                    }
                    _ => self.review_ui(ui),
                }
            });
        });
        if busy {
            egui::Window::new("Operación en curso")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0., 0.])
                .default_width(470.)
                .show(ctx, |ui| {
                    ui.spinner();
                    ui.label(self.status.lock().unwrap().clone());
                    small(ui, "Mantén el equipo encendido y el disco conectado.");
                });
        }
        if self.confirm > 0 {
            let n = self.confirm;
            egui::Window::new("Confirmar operación").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0., 0.]).default_width(560.).show(ctx, |ui| {
                let t = match n {
                    1 => {
                        let ps = self.selected();
                        let gaps: Set<_> = self.chats.iter().flat_map(|c| &c.paths).filter(|(p, _)| !p.exists() || !ps.iter().any(|r| under(p, r))).map(|(p, _)| txt(p)).collect();
                        format!(
                            "Se copiarán Carpetas completas   {}, incluidos archivos privados y posibles secretos. MySQL {}.\n{} referencias fuera de la selección o ausentes.\n{}\n\nGuardar en {}",
                            ps.len(),
                            if self.sql { "incluido" } else { "sin volcado" },
                            gaps.len(),
                            gaps.into_iter().take(7).collect::<Vec<_>>().join("\n"),
                            txt(&self.output)
                        )
                    }
                    2 => "El perfil actual quedará guardado por separado. No se fusionan historiales. Los archivos en conflicto no se reemplazan. Se analizará el código sin modificarlo. Usa solo tu propio respaldo.".into(),
                    3 => format!(
                        "Se modificarán los archivos seleccionados en ESTE equipo. Se guardarán los originales antes de reemplazar coincidencias de texto. Revisa rutas y sintaxis después.\n\n{}",
                        self.report.fixes.iter().filter(|x| x.chosen).map(|x| format!("{} → {}", x.from, x.to)).collect::<Vec<_>>().join("\n")
                    ),
                    _ => format!(
                        "Los gestores pueden descargar paquetes, modificar archivos y ejecutar código de terceros. Continúa solo con proyectos de confianza. Si se instala una herramienta, reinicia la aplicación y repite el diagnóstico.\n\n{}",
                        self.report.projects.iter().filter(|x| x.chosen).map(|x| format!("{}\n{}", txt(&x.file), x.plan.iter().map(|a| a.join(" ")).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("\n")
                    ),
                };
                ScrollArea::vertical().max_height(320.).show(ui, |ui| {
                    ui.label(t);
                });
                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        self.confirm = 0
                    }
                    if primary(
                        ui,
                        match n {
                            1 => "Crear copia",
                            2 => "Restaurar en este PC",
                            3 => "Aplicar cambios",
                            _ => "Instalar selección",
                        },
                    ) {
                        self.confirm = 0;
                        self.execute(n)
                    }
                });
            });
        }
        if std::env::args().any(|a| a == "--prueba") {
            if self.page != 6 {
                self.page = match self.page {
                    5 => 0,
                    4 => 6,
                    n => n + 1,
                };
                ctx.request_repaint();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
            }
        }
    }
}
