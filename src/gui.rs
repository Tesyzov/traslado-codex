use super::*;
use archive::Info;
use audit::Report;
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
    ui.add(
        egui::Button::new(T::new(s).color(C::WHITE).strong())
            .fill(TEAL)
            .min_size(egui::vec2(0., 32.)),
    )
    .clicked()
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
        let mut style = (*cc.egui_ctx.global_style()).clone();
        style.visuals = egui::Visuals::light();
        style.visuals.panel_fill = C::from_rgb(245, 248, 250);
        style.visuals.selection.bg_fill = TEAL;
        style.spacing.item_spacing = egui::vec2(9., 8.);
        style.spacing.button_padding = egui::vec2(10., 6.);
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(14.));
        cc.egui_ctx.set_global_style(style);
        let mut message =
            "Selecciona las carpetas. Cierra ChatGPT y Codex antes de copiar o restaurar."
                .to_string();
        let chats = if recovery::pending() {
            vec![]
        } else {
            profile::inventory(&home()).unwrap_or_else(|e| {
                message = format!("Sin inventario local. Puedes restaurar una copia. {e}");
                vec![]
            })
        };
        Self {
            page: 0,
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
                self.message = format!("{} candidatos nuevos sin marcar.", self.roots.len() - n)
            }
            Done::Plan(i) => {
                self.pairs = i.pairs();
                self.info = Some(i);
                self.message = "Revisa los destinos y confirma la restauración.".into()
            }
            Done::Report(r, s) => {
                self.message = s;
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
                self.password.clear();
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
        ui.heading("Carpetas de la copia");
        ui.label("Marca tus proyectos externos. Elegir una carpeta incluye todo su contenido, aunque desmarques una subcarpeta.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Añadir carpeta").clicked() {
                if let Some(p) = FileDialog::new().pick_folder() {
                    self.include(p)
                }
            }
            if ui.button("Buscar proyectos").clicked() {
                self.launch(|l| Ok(Done::Found(audit::search(&l))))
            }
            if ui.button("Analizar código y paquetes").clicked() {
                self.review()
            }
            ui.label(format!("{} raíces seleccionadas", self.selected().len()));
        });
        ScrollArea::vertical()
            .max_height((ui.available_height() - 228.).max(100.))
            .id_salt("roots")
            .show(ui, |ui| {
                for (p, on) in &mut self.roots {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled(*p != home(), egui::Checkbox::new(on, ""));
                        if ui.small_button("Abrir").clicked() {
                            open(p)
                        }
                        ui.label(txt(p));
                        if *p == home() {
                            tag(ui, "Perfil completo")
                        }
                    });
                }
            });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui.button("Elegir dónde guardar").clicked() {
                if let Some(p) = FileDialog::new()
                    .set_file_name(format!("Codex-{}.cmw", now()))
                    .add_filter("Respaldo", &["cmw"])
                    .save_file()
                {
                    self.output = p
                }
            }
            if self.output.is_absolute() {
                pathrow(ui, &self.output)
            }
        });
        ui.horizontal_wrapped(|ui| {
            secret(ui, &mut self.password, "Contraseña de 12 caracteres o más");
            secret(ui, &mut self.repeat, "Repetir contraseña");
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut self.sql,
                "AppServ • incluir MySQL y configuración del servidor",
            );
            if self.sql {
                ui.text_edit_singleline(&mut self.login);
                secret(ui, &mut self.secret, "Clave MySQL")
            }
        });
        if primary(ui, "Crear copia de seguridad") {
            if self.output.as_os_str().is_empty()
                || self.password != self.repeat
                || self.password.chars().count() < 12
            {
                self.message="Elige el archivo y comprueba que ambas contraseñas coincidan y tengan al menos 12 caracteres.".into()
            } else {
                self.confirm = 1
            }
        }
    }
    fn chat(&mut self, ui: &mut Ui) {
        let preview = self.info.is_some();
        let chats = self.info.as_ref().map(|i| &i.chats).unwrap_or(&self.chats);
        let ps = if let Some(i) = &self.info {
            i.roots.clone()
        } else {
            self.selected()
        };
        ui.horizontal(|ui| {
            ui.heading(format!("{} chats", chats.len()));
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
        ScrollArea::vertical()
            .max_height(ui.available_height() * 0.38)
            .id_salt("c")
            .show(ui, |ui| {
                for (i, c) in chats.iter().enumerate() {
                    if (filter.is_empty()
                        || format!("{} {} {:?}", c.title, c.id, c.paths)
                            .to_lowercase()
                            .contains(&filter))
                        && ui
                            .selectable_label(
                                self.selected == i,
                                format!(
                                    "{}{}   ·   {}",
                                    if c.pinned { "[Fijado]  " } else { "" },
                                    c.title,
                                    c.id
                                ),
                            )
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
            ScrollArea::vertical().id_salt("paths").show(ui, |ui| {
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
        ui.heading("Restaurar en este equipo");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Elegir copia .cmw").clicked() {
                if let Some(p) = pick() {
                    self.input = p;
                    self.info = None;
                    self.report = Report::default();
                    self.password.clear();
                    self.pairs.clear();
                    self.selected = 0
                }
            }
            if self.input.is_absolute() {
                pathrow(ui, &self.input)
            }
        });
        ui.horizontal_wrapped(|ui| {
            secret(ui, &mut self.password, "Contraseña del respaldo");
            let p = self.input.clone();
            let pw = self.password.clone();
            if ui.button("Verificar archivo").clicked() {
                let (p, pw) = (p.clone(), pw.clone());
                self.launch(move |l| {
                    let (_, n, notes) = archive::read(&p, &pw, None, &l)?;
                    Ok(Done::Text(format!(
                        "{n} archivos verificados.\n{}",
                        notes.join("\n")
                    )))
                })
            }
            if primary(ui, "Revisar destinos") {
                self.selected = 0;
                self.launch(move |_| Ok(Done::Plan(archive::header(&p, &pw)?)))
            }
        });
        if let Some(info) = &self.info {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ver rutas por chat").clicked() {
                    self.page = 1
                }
                if ui.button("Restablecer destinos").clicked() {
                    self.pairs = info.pairs()
                }
                if primary(ui, "Restaurar y diagnosticar") {
                    self.confirm = 2
                }
            });
            ui.label("Elige la carpeta final exacta. Los destinos deben quedar separados. El perfil se adapta al usuario actual.");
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
                    ui.label(T::new(txt(a)).strong());
                    ui.horizontal_wrapped(|ui| {
                        if a != &info.home && ui.button("Cambiar destino").clicked() {
                            if let Some(q) = FileDialog::new().pick_folder() {
                                *b = q
                            }
                        }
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
        } else {
            ui.label("Primero revisa la copia. Puedes cambiar las rutas antes de activar el nuevo perfil.");
        }
    }
    fn review_ui(&mut self, ui: &mut Ui) {
        let fixes = self.page == 3;
        ui.horizontal_wrapped(|ui| {
            if primary(ui, "Volver a analizar") {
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
        let mut extra = None;
        let r = &mut self.report;
        ui.label(format!("{} archivos de código   /   {} rutas a revisar   /   {} proyectos y manifiestos   /   {} avisos",r.files,r.fixes.len(),r.projects.len(),r.notes.len()));
        let filter = self.filter.to_lowercase();
        if fixes {
            ui.horizontal_wrapped(|ui|{
 if ui.button("Marcar destinos encontrados").clicked(){for x in &mut r.fixes{x.chosen=x.reason=="Destino encontrado"&&txt(&x.file).to_lowercase().contains(&filter)}}
 if ui.button("Desmarcar").clicked(){for x in &mut r.fixes{x.chosen=false}}
 if primary(ui,&format!("Corregir seleccionadas ({})",r.fixes.iter().filter(|x|x.chosen).count())){if self.info.is_none(){self.confirm=3}else{self.message="La vista previa no permite cambios en código. Completa la restauración.".into()}}});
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
                if primary(
                    ui,
                    &format!(
                        "Instalar seleccionadas ({})",
                        r.projects.iter().filter(|x| x.chosen).count()
                    ),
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
        let pw = self.password.clone();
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
                if primary(ui,"Comprobar y recuperar perfil"){
                    match recovery::recover(){
                        Ok(msg)=>{self.message=msg;self.interrupted=false;self.chats=profile::inventory(&home()).unwrap_or_default();self.roots=roots(&self.chats);self.info=None;self.page=2;self.pairs.clear();self.report=Report::default();self.confirm=0;self.selected=0;},
                        Err(e)=>self.message=format!("Recuperación pendiente. {e:#}")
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
        egui::Panel::top("header")
            .frame(egui::Frame::new().fill(INK).inner_margin(15))
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.label(T::new("Traslado Codex").size(25.).strong().color(C::WHITE));
                    ui.label(T::new("3.1 beta     /     Windows x64").color(C::LIGHT_GRAY));
                });
                ui.add_enabled_ui(!busy && self.confirm == 0, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (i, s) in [
                            "Copia de seguridad",
                            "Chats y carpetas",
                            "Restaurar",
                            "Rutas en código",
                            "Dependencias",
                        ]
                        .iter()
                        .enumerate()
                        {
                            if ui
                                .add(egui::Button::new(T::new(*s).color(C::WHITE)).fill(
                                    if self.page == i {
                                        TEAL
                                    } else {
                                        C::from_rgb(49, 76, 95)
                                    },
                                ))
                                .clicked()
                            {
                                self.page = i;
                                self.filter.clear();
                            }
                        }
                    });
                });
            });
        egui::Panel::bottom("status")
            .resizable(true)
            .default_size(84.)
            .show(root, |ui| {
                if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(self.status.lock().unwrap().clone());
                    });
                } else {
                    if self.dir.is_absolute()
                        && ui.small_button("Abrir informes y recuperación").clicked()
                    {
                        open(&self.dir)
                    }
                    ScrollArea::vertical().show(ui, |ui| {
                        ui.label(&self.message);
                    });
                }
            });
        egui::CentralPanel::default().show(root, |ui| {
            ui.add_enabled_ui(!busy && self.confirm == 0, |ui| match self.page {
                0 => self.backup(ui),
                1 => self.chat(ui),
                2 => self.restore(ui),
                _ => self.review_ui(ui),
            });
        });
        if self.confirm > 0 {
            let n = self.confirm;
            egui::Window::new("Confirmar operación").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER,[0.,0.]).default_width(560.).show(ctx,|ui|{
 let t=match n{
 1=>{let ps=self.selected();let gaps:Set<_>=self.chats.iter().flat_map(|c|&c.paths).filter(|(p,_)|!p.exists()||!ps.iter().any(|r|under(p,r))).map(|(p,_)|txt(p)).collect();
 format!("Se copiarán {} carpetas completas, incluidos archivos privados y posibles secretos. MySQL {}.\n{} referencias fuera de la selección o ausentes.\n{}\n\nGuardar en {}",ps.len(),if self.sql{"incluido"}else{"sin volcado"},gaps.len(),gaps.into_iter().take(7).collect::<Vec<_>>().join("\n"),txt(&self.output))},
 2=>"El perfil actual quedará guardado por separado. No se fusionan historiales. Los archivos en conflicto no se reemplazan. Se analizará el código sin modificarlo. Usa solo tu propio respaldo.".into(),
 3=>format!("Se modificarán los archivos seleccionados en ESTE equipo. Se guardarán los originales antes de reemplazar coincidencias de texto. Revisa rutas y sintaxis después.\n\n{}",self.report.fixes.iter().filter(|x|x.chosen).map(|x|format!("{} → {}",x.from,x.to)).collect::<Vec<_>>().join("\n")),
 _=>format!("Los gestores pueden descargar paquetes, modificar archivos y ejecutar código de terceros. Continúa solo con proyectos de confianza. Si se instala una herramienta, reinicia la aplicación y repite el diagnóstico.\n\n{}",self.report.projects.iter().filter(|x|x.chosen).map(|x|format!("{}\n{}",txt(&x.file),x.plan.iter().map(|a|a.join(" ")).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("\n"))
 };
 ScrollArea::vertical().max_height(320.).show(ui,|ui|{ui.label(t);});
 ui.horizontal(|ui|{if ui.button("Cancelar").clicked(){self.confirm=0}
 if primary(ui,"Confirmar y continuar"){self.confirm=0;self.execute(n)}});
 });
        }
        if std::env::args().any(|a| a == "--prueba") {
            if self.page < 4 {
                self.page += 1;
                ctx.request_repaint();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
            }
        }
    }
}
