use super::*;
use egui::{vec2, Frame, Margin};

fn name(p: &Path) -> String {
    p.file_name()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_else(|| txt(p))
}
fn chip(ui: &mut Ui, label: &str, c: C) {
    let fill = if c == GREEN {
        MINT
    } else if c == WARN {
        C::from_rgb(255, 242, 220)
    } else {
        PALE
    };
    Frame::new()
        .fill(fill)
        .corner_radius(7)
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(T::new(label).font(strong(13.)).color(c));
        });
}
fn panel(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    boxframe().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 11.;
        body(ui);
    });
}
fn split(ui: &mut Ui, left: impl FnOnce(&mut Ui, f32), right: impl FnOnce(&mut Ui, f32)) {
    let w = ui.available_width();
    let h = (ui.available_height() - 177.).max(320.);
    if w < 715. {
        panel(ui, |ui| left(ui, 162.));
        ui.add_space(6.);
        panel(ui, |ui| right(ui, 370.));
    } else {
        let side = (w * 0.37).clamp(272., 380.);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 18.;
            ui.allocate_ui_with_layout(
                vec2(side, 0.),
                egui::Layout::top_down(egui::Align::Min),
                |ui| panel(ui, |ui| left(ui, h - 80.)),
            );
            ui.vertical(|ui| panel(ui, |ui| right(ui, h)));
        });
    }
}
fn item(ui: &mut Ui, active: bool, title: &str, sub: &str, mark: bool) -> bool {
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 59.), egui::Sense::click());
    let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    if active || res.hovered() || res.has_focus() {
        p.rect_filled(r, 9, if active { PALE } else { BG });
    }
    if active {
        p.rect_filled(
            egui::Rect::from_min_size(r.min + vec2(0., 9.), vec2(3., 41.)),
            2,
            BLUE,
        );
    }
    let a = r.min + vec2(12., 8.);
    if mark {
        p.circle_filled(r.right_center() - vec2(10., 0.), 4., GREEN);
    }
    for (i, t) in [title, sub].iter().enumerate() {
        let font = strong(if i == 0 { 15. } else { 13. });
        let color = if i == 1 {
            MUTED
        } else if active {
            BLUE
        } else {
            INK
        };
        let mut job =
            egui::text::LayoutJob::simple_singleline(t.replace(['\r', '\n'], " "), font, color);
        job.wrap.max_width = r.width() - 32.;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let g = p.layout_job(job);
        p.galley(a + vec2(0., i as f32 * 23.), g, color);
    }
    res.on_hover_text(title)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
fn list(ui: &mut Ui, height: f32, heading: &str, filter: &mut String, hint: &str) {
    ui.set_min_height(height + 89.);
    caption(ui, heading);
    ui.add(
        egui::TextEdit::singleline(filter)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
}
fn location(ui: &mut Ui, p: &Path) {
    ui.label(txt(p));
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button(if p.is_dir() {
                "Abrir carpeta"
            } else {
                "Abrir ubicación"
            })
            .clicked()
        {
            open(p)
        }
        if ui.small_button("Copiar ruta").clicked() {
            ui.ctx().copy_text(txt(p))
        }
    });
}
impl App {
    pub(super) fn chat(&mut self, ui: &mut Ui) {
        let preview = self.info.is_some();
        head(
            ui,
            if preview {
                "VISTA PREVIA DE LA COPIA"
            } else {
                "ESTE EQUIPO"
            },
            "Chats y carpetas",
            if preview {
                "Elige una conversación para ver qué carpetas viajaron con ella y dónde se restaurarán."
            } else {
                "Los chats se guardan con tu perfil. Elige uno para comprobar si también se copiarán sus archivos."
            },
        );
        let roots = self
            .info
            .as_ref()
            .map(|i| i.roots.clone())
            .unwrap_or_else(|| self.selected());
        let chats = self.info.as_ref().map(|i| &i.chats).unwrap_or(&self.chats);
        let mut add = None;
        if chats.is_empty() {
            panel(ui, |ui| {
                caption(ui, "No hay conversaciones disponibles");
                small(ui, "Comprueba que tienes un perfil local de Codex o abre una copia desde Restaurar copia.");
            });
        } else {
            let selected = std::cell::Cell::new(self.selected);

            let shown = std::cell::Cell::new(true);
            split(
                ui,
                |ui, h| {
                    list(
                        ui,
                        h,
                        &format!("Conversaciones  ·  {}", chats.len()),
                        &mut self.search,
                        "Buscar chat o carpeta",
                    );
                    let q = self.search.trim().to_lowercase();
                    let mut ids: Vec<_> = chats
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| {
                            q.is_empty()
                                || c.title.to_lowercase().contains(&q)
                                || c.id.to_lowercase().contains(&q)
                                || c.paths
                                    .iter()
                                    .any(|(p, _)| txt(p).to_lowercase().contains(&q))
                        })
                        .map(|(i, _)| i)
                        .collect();
                    ids.sort_by_key(|&i| !chats[i].pinned);
                    if ids.is_empty() {
                        small(ui, "Sin coincidencias");
                        shown.set(false);
                        return;
                    }
                    if !ids.contains(&selected.get()) {
                        selected.set(ids[0])
                    }
                    ScrollArea::vertical()
                        .id_salt(("chats", &q, preview))
                        .max_height(h)
                        .show_rows(ui, 59., ids.len(), |ui, range| {
                            for j in range {
                                let idx = ids[j];
                                let c = &chats[idx];
                                let count =
                                    c.paths.iter().filter(|(_, k)| k != "Historial").count();
                                let label = format!(
                                    "{}{}",
                                    if c.pinned { "Fijado   ·   " } else { "" },
                                    match count {
                                        0 => "Solo historial".into(),
                                        1 => "1 carpeta vinculada".into(),
                                        n => format!("{n} carpetas vinculadas"),
                                    }
                                );
                                if item(
                                    ui,
                                    selected.get() == idx,
                                    if c.title.is_empty() {
                                        "Chat sin título"
                                    } else {
                                        &c.title
                                    },
                                    &label,
                                    false,
                                ) {
                                    selected.set(idx)
                                }
                            }
                        });
                },
                |ui, h| {
                    ui.set_min_height(h + 9.);
                    if !shown.get() {
                        small(ui, "Prueba con otro título o borra la búsqueda.");
                        return;
                    }
                    let c = &chats[selected.get()];
                    ui.add(
                        egui::Label::new(
                            T::new(if c.title.is_empty() {
                                "Chat sin título"
                            } else {
                                &c.title
                            })
                            .font(strong(19.)),
                        )
                        .truncate(),
                    )
                    .on_hover_text(format!("{}\n{}", c.title, c.id));
                    ui.separator();
                    ScrollArea::vertical().id_salt(("folders", preview, selected.get())).max_height(h - 48.).show(ui, |ui| {
                        if c.paths.iter().all(|(_, k)| k == "Historial") {
                            small(ui, "Este chat no tiene carpetas de proyecto identificadas.");
                        }
                        for (p, k) in c.paths.iter().filter(|(_, k)| k != "Historial") {
                            let covered = roots.iter().any(|r| under(p, r));
                            let missing = !preview && !p.is_dir();
                            ui.horizontal_wrapped(|ui| {
                                chip(
                                    ui,
                                    if missing {
                                        "No encontrada"
                                    } else if covered {
                                        if preview {
                                            "En la copia"
                                        } else {
                                            "Seleccionada"
                                        }
                                    } else {
                                        "Fuera de la copia"
                                    },
                                    if missing || !covered { WARN } else { GREEN },
                                );
                                small(
                                    ui,
                                    match k.as_str() {
                                        "Trabajo" => "Carpeta de trabajo",
                                        "Cambios" => "Archivos modificados",
                                        "Enlace" => "Enlace del chat",
                                        "Comando" => "Comando ejecutado",
                                        "Imagen" => "Imagen del chat",
                                        _ => k,
                                    },
                                );
                            });
                            caption(ui, name(p));
                            if preview {
                                small(ui, format!("PC anterior   ·   {}", txt(p)));
                                if covered {
                                    small(ui, "Destino en este PC");
                                    location(ui, &translate(p, &self.pairs));
                                }
                            } else {
                                location(ui, p);
                                if missing {
                                    small(ui, "Comprueba si la moviste o si hace falta conectar otro disco.");
                                } else if !covered {
                                    if safe(p) {
                                        if primary(ui, "Añadir carpeta completa") {
                                            add = Some(p.clone())
                                        }
                                    } else {
                                        small(ui, "Ubicación protegida. Añade una carpeta de proyecto específica en Crear copia.");
                                    }
                                }
                            }
                            ui.add_space(4.);
                            ui.separator();
                        }
                        for (p, _) in c.paths.iter().filter(|(_, k)| k == "Historial") {
                            ui.collapsing("Dónde se guarda el historial", |ui| {
                                small(ui, "Forma parte del perfil de Codex.");
                                if preview {
                                    location(ui, &translate(p, &self.pairs));
                                } else {
                                    location(ui, p);
                                }
                            });
                        }
                    });
                },
            );
            self.selected = selected.get();
        }
        if let Some(p) = add {
            self.include(p);
            self.step = 0;
        }
        ui.add_space(5.);
        if ui
            .button(if preview {
                "Volver a los destinos"
            } else {
                "Revisar toda la copia"
            })
            .clicked()
        {
            self.page = if preview { 2 } else { 0 };
        }
    }

    pub(super) fn review_ui(&mut self, ui: &mut Ui) {
        let fixes = self.page == 3;
        let (title, desc) = if fixes {
            ("Rutas del código", "Detecta si un programa busca archivos en una ubicación antigua o fuera de la copia.")
        } else {
            ("Dependencias", "Comprueba qué herramientas y paquetes necesita cada proyecto para funcionar en este PC.")
        };
        head(ui, "REVISIÓN DE PROYECTOS", title, desc);
        if self.info.is_some() {
            panel(ui, |ui| {
                caption(ui, "Estás revisando una copia");
                small(ui, "Termina la restauración para analizar los proyectos en sus carpetas nuevas o vuelve a Crear copia para revisar los archivos locales.");
                if primary(ui, "Volver a los destinos") {
                    self.page = 2
                }
            });
            return;
        }
        if !self.analyzed {
            let roots = self.selected();
            panel(ui, |ui| {
                chip(
                    ui,
                    if fixes {
                        "ARCHIVOS Y CARPETAS"
                    } else {
                        "PROGRAMAS Y PAQUETES"
                    },
                    if fixes { BLUE } else { GREEN },
                );
                ui.add_space(4.);
                ui.label(
                    T::new(if fixes {
                        "¿Dónde busca tus archivos el programa?"
                    } else {
                        "¿Qué necesita tu proyecto para arrancar?"
                    })
                    .font(strong(21.)),
                );
                small(
                    ui,
                    if fixes {
                        "Por ejemplo, si una imagen estaba en el escritorio del PC anterior, podrás indicar dónde está ahora y revisar el cambio antes de aplicarlo."
                    } else {
                        "Por ejemplo, un proyecto de Python puede necesitar paquetes adicionales. Verás lo que se detectó y qué se puede instalar."
                    },
                );
                ui.add_space(6.);
                ui.separator();
                caption(
                    ui,
                    format!("Carpetas que se revisarán   ·   {}", roots.len()),
                );
                for p in roots.iter().take(3) {
                    small(ui, txt(p));
                }
                if roots.len() > 3 {
                    ui.collapsing(format!("Ver otras {} carpetas", roots.len() - 3), |ui| {
                        for p in &roots[3..] {
                            small(ui, txt(p));
                        }
                    });
                }
                ui.add_space(6.);
                ui.horizontal_wrapped(|ui| {
                    if action(ui, "Analizar proyectos", BLUE, !roots.is_empty()) {
                        self.review()
                    }
                    if ui.button("Elegir carpetas").clicked() {
                        self.page = 0;
                        self.step = 0;
                    }
                });
                small(ui, "El análisis solo lee archivos. Los cambios y las instalaciones requieren tu confirmación.");
            });
            ui.add_space(6.);
            ui.collapsing(
                "Ya restauré una copia y quiero recuperar las rutas anteriores",
                |ui| {
                    small(
                        ui,
                        "Abre Rutas.json desde la carpeta de informes de tu migración.",
                    );
                    self.load_map(ui);
                },
            );
            return;
        }
        let r = &mut self.report;
        let total = if fixes {
            r.fixes.len()
        } else {
            r.projects.len()
        };
        let selected = std::cell::Cell::new(if fixes {
            self.fix_index
        } else {
            self.project_index
        });
        let shown = std::cell::Cell::new(false);
        let mut extra = None;
        let mut target = None;
        let mut mark = false;
        let mut toggled = false;
        if total == 0 {
            panel(ui, |ui| {
                caption(
                    ui,
                    if fixes {
                        "No se detectaron rutas que revisar"
                    } else {
                        "No se detectaron proyectos compatibles"
                    },
                );
                small(ui, format!("Se revisaron {} archivos de código. Comprueba la selección de carpetas y los avisos del análisis.", r.files));
                if ui.button("Revisar carpetas").clicked() {
                    self.page = 0;
                    self.step = 0;
                }
            });
        } else {
            split(
                ui,
                |ui, h| {
                    list(
                        ui,
                        h,
                        &format!(
                            "{}   ·   {total}",
                            if fixes { "Referencias" } else { "Proyectos" }
                        ),
                        &mut self.filter,
                        if fixes {
                            "Buscar archivo o ruta"
                        } else {
                            "Buscar proyecto o paquete"
                        },
                    );
                    let q = self.filter.trim().to_lowercase();
                    let ids: Vec<_> = (0..total)
                        .filter(|&i| {
                            q.is_empty()
                                || if fixes {
                                    let x = &r.fixes[i];
                                    format!("{} {} {}", txt(&x.file), x.from, x.to)
                                        .to_lowercase()
                                        .contains(&q)
                                } else {
                                    let x = &r.projects[i];
                                    format!("{} {} {}", txt(&x.file), x.tool, x.deps.join(" "))
                                        .to_lowercase()
                                        .contains(&q)
                                }
                        })
                        .collect();
                    if ids.is_empty() {
                        small(ui, "Sin coincidencias");
                        return;
                    }
                    shown.set(true);
                    if !ids.contains(&selected.get()) {
                        selected.set(ids[0])
                    }
                    ScrollArea::vertical()
                        .id_salt(("results", &q, fixes))
                        .max_height(h)
                        .show_rows(ui, 59., ids.len(), |ui, range| {
                            for j in range {
                                let i = ids[j];
                                let (name, subtitle, chosen) = if fixes {
                                    let x = &r.fixes[i];
                                    (
                                        name(&x.file),
                                        format!("Línea {}  ·  {}", x.line, x.reason),
                                        x.chosen,
                                    )
                                } else {
                                    let x = &r.projects[i];
                                    (
                                        name(if x.file.is_dir() {
                                            &x.file
                                        } else {
                                            x.file.parent().unwrap_or(&x.file)
                                        }),
                                        format!(
                                            "{}  ·  {}",
                                            x.tool,
                                            if x.absent.is_empty() {
                                                x.status.clone()
                                            } else {
                                                format!("Pendientes   {}", x.absent.len())
                                            }
                                        ),
                                        x.chosen,
                                    )
                                };
                                if item(ui, i == selected.get(), &name, &subtitle, chosen) {
                                    selected.set(i)
                                }
                            }
                        });
                },
                |ui, h| {
                    ui.set_min_height(h + 9.);
                    if !shown.get() {
                        small(ui, "Borra la búsqueda o prueba con otro nombre.");
                        return;
                    }
                    let i = selected.get();
                    ScrollArea::vertical().max_height(h).id_salt(("detail", fixes, i)).show(ui, |ui| {
                        if fixes {
                            let x = &r.fixes[i];
                            chip(ui, &x.reason, if x.reason == "Destino encontrado" { GREEN } else { WARN });
                            caption(ui, format!("{}   ·   Línea {}", name(&x.file), x.line));
                            ui.collapsing("Ver archivo de código", |ui| location(ui, &x.file));
                            ui.separator();
                            small(ui, "Ubicación escrita en el código");
                            ui.label(&x.from);
                            if x.from != x.to {
                                small(ui, "Nueva ubicación propuesta");
                                ui.colored_label(GREEN, &x.to);
                            } else {
                                small(ui, "Elige la ubicación correcta para proponer un cambio.");
                            }
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("Elegir archivo").clicked() {
                                    target = FileDialog::new().pick_file()
                                }
                                if ui.button("Elegir carpeta").clicked() {
                                    target = FileDialog::new().pick_folder()
                                }
                            });
                            if x.reason == "Externa a la copia" {
                                let mut p = clean(&x.from.replace("\\\\", "\\"));
                                if p.is_file() {
                                    p.pop();
                                }
                                if safe(&p) && ui.button("Añadir carpeta a la copia").clicked() {
                                    extra = Some(p.clone())
                                }
                                if ui.small_button("Abrir ubicación externa").clicked() {
                                    open(&p)
                                }
                            }
                            ui.separator();
                            let mut chosen = x.chosen;
                            if ui.add_enabled(x.from != x.to, egui::Checkbox::new(&mut chosen, "Seleccionar este cambio")).changed() {
                                toggled = true;
                            }
                        } else {
                            let x = &r.projects[i];
                            chip(ui, &x.tool, BLUE);
                            caption(ui, name(&x.file));
                            ui.label(&x.status);
                            ui.collapsing("Ver ubicación del proyecto", |ui| location(ui, &x.file));
                            ui.separator();
                            if !x.absent.is_empty() {
                                caption(ui, "Paquetes pendientes");
                                ui.colored_label(WARN, x.absent.join("  ·  "));
                            }
                            if !x.deps.is_empty() {
                                ui.collapsing(format!("Ver todas las referencias ({})", x.deps.len()), |ui| {
                                    ui.label(x.deps.join("  ·  "));
                                });
                            }
                            if x.plan.is_empty() {
                                small(ui, "No hay una instalación automática disponible para este elemento.");
                            } else {
                                ui.collapsing("Ver comandos de instalación", |ui| {
                                    for cmd in &x.plan {
                                        ui.monospace(cmd.join(" "));
                                    }
                                });
                                let mut chosen = x.chosen;
                                if ui.checkbox(&mut chosen, "Seleccionar para instalar").changed() {
                                    toggled = true;
                                }
                                small(ui, "Solo instala paquetes de proyectos de confianza.");
                            }
                        }
                    });
                },
            );
            let i = selected.get();
            if fixes {
                self.fix_index = i;
                let x = &mut r.fixes[i];
                if toggled {
                    x.chosen = !x.chosen
                }
                if let Some(d) = target {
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
                    x.chosen = x.from != x.to;
                }
            } else {
                self.project_index = i;
                if toggled {
                    r.projects[i].chosen = !r.projects[i].chosen;
                }
            }
            ui.add_space(6.);
            ui.horizontal_wrapped(|ui| {
                let n = if fixes {
                    r.fixes.iter().filter(|x| x.chosen).count()
                } else {
                    r.projects.iter().filter(|x| x.chosen).count()
                };
                if action(
                    ui,
                    &format!(
                        "{} ({n})",
                        if fixes {
                            "Revisar cambios"
                        } else {
                            "Revisar instalación"
                        }
                    ),
                    BLUE,
                    n > 0,
                ) {
                    self.confirm = if fixes { 3 } else { 4 }
                }
                if n > 0 && ui.button("Quitar selección").clicked() {
                    if fixes {
                        for x in &mut r.fixes {
                            x.chosen = false
                        }
                    } else {
                        for x in &mut r.projects {
                            x.chosen = false
                        }
                    }
                }
                if fixes && ui.button("Marcar destinos encontrados").clicked() {
                    mark = true;
                }
            });
            if mark {
                let q = self.filter.trim().to_lowercase();
                for x in &mut r.fixes {
                    x.chosen = x.reason == "Destino encontrado"
                        && format!("{} {} {}", txt(&x.file), x.from, x.to)
                            .to_lowercase()
                            .contains(&q);
                }
            }
        }
        if !r.notes.is_empty() {
            ui.collapsing(format!("Avisos del análisis ({})", r.notes.len()), |ui| {
                for note in &r.notes {
                    small(ui, note);
                }
            });
        }
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Volver a analizar").clicked() {
                self.review()
            }
            ui.menu_button("Más opciones", |ui| {
                self.save_report(ui);
                self.load_map(ui);
            });
        });
        if let Some(p) = extra {
            self.include(p.clone());
            self.message = format!("Comprueba la carpeta añadida antes de copiar. {}", txt(&p));
            self.step = 0;
            self.page = 0;
        }
    }

    fn load_map(&mut self, ui: &mut Ui) {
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
    }
    fn save_report(&mut self, ui: &mut Ui) {
        if ui.button("Guardar diagnóstico").clicked() {
            if let Some(p) = FileDialog::new()
                .set_file_name("Diagnostico.json")
                .save_file()
            {
                self.message = match fs::write(
                    p,
                    serde_json::to_vec_pretty(&audit::summary(&self.report)).unwrap(),
                ) {
                    Ok(()) => "Resumen guardado sin rutas, nombres de chats ni comandos.".into(),
                    Err(e) => e.to_string(),
                }
            }
        }
    }
}
