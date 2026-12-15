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
                tr("Abrir carpeta", "Open folder")
            } else {
                tr("Abrir ubicación", "Open location")
            })
            .clicked()
        {
            open(p)
        }
        if ui.small_button(tr("Copiar ruta", "Copy path")).clicked() {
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
                tr("VISTA PREVIA DE LA COPIA", "BACKUP PREVIEW")
            } else {
                tr("ESTE EQUIPO", "THIS PC")
            },
            tr("Chats y carpetas", "Chats and folders"),
            if preview {
                tr("Elige una conversación para ver qué carpetas viajaron con ella y dónde se restaurarán.", "Choose a chat to see which folders were backed up and where they will be restored.")
            } else {
                tr("Los chats se guardan con tu perfil. Elige uno para comprobar si también se copiarán sus archivos.", "Chats are saved with your profile. Choose one to check whether its files will also be backed up.")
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
                caption(
                    ui,
                    tr(
                        "No hay conversaciones disponibles",
                        "No conversations available",
                    ),
                );
                small(ui, tr("Comprueba que tienes un perfil local de Codex o abre una copia desde Restaurar copia.", "Check for a local Codex profile or open a file in Restore backup."));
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
                        &bi!("Conversaciones  ·  {}", "Conversations  ·  {}", chats.len()),
                        &mut self.search,
                        tr("Buscar chat o carpeta", "Search chats or folders"),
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
                        small(ui, tr("Sin coincidencias", "No matches"));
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
                                    if c.pinned {
                                        tr("Fijado   ·   ", "Pinned   ·   ")
                                    } else {
                                        ""
                                    },
                                    match count {
                                        0 => tr("Solo historial", "Chat history only").into(),
                                        1 => tr("1 carpeta vinculada", "1 linked folder").into(),
                                        n => bi!("{n} carpetas vinculadas", "{n} linked folders"),
                                    }
                                );
                                if item(
                                    ui,
                                    selected.get() == idx,
                                    if c.title.is_empty() {
                                        tr("Chat sin título", "Untitled chat")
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
                        small(
                            ui,
                            tr(
                                "Prueba con otro título o borra la búsqueda.",
                                "Try a different title or clear the search.",
                            ),
                        );
                        return;
                    }
                    let c = &chats[selected.get()];
                    ui.add(
                        egui::Label::new(
                            T::new(if c.title.is_empty() {
                                tr("Chat sin título", "Untitled chat")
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
                            small(ui, tr("Este chat no tiene carpetas de proyecto identificadas.", "No project folders were identified for this chat."));
                        }
                        for (p, k) in c.paths.iter().filter(|(_, k)| k != "Historial") {
                            let covered = roots.iter().any(|r| under(p, r));
                            let missing = !preview && !p.is_dir();
                            ui.horizontal_wrapped(|ui| {
                                chip(
                                    ui,
                                    if missing {
                                        tr("No encontrada", "Not found")
                                    } else if covered {
                                        if preview {
                                            tr("En la copia", "In backup")
                                        } else {
                                            tr("Seleccionada", "Selected")
                                        }
                                    } else {
                                        tr("Fuera de la copia", "Outside backup")
                                    },
                                    if missing || !covered { WARN } else { GREEN },
                                );
                                small(
                                    ui,
                                    match k.as_str() {
                                        "Trabajo" => tr("Carpeta de trabajo", "Working folder"),
                                        "Cambios" => tr("Archivos modificados", "Modified files"),
                                        "Enlace" => tr("Enlace del chat", "Chat link"),
                                        "Comando" => tr("Comando ejecutado", "Command run"),
                                        "Imagen" => tr("Imagen del chat", "Chat image"),
                                        _ => language::label(k),
                                    },
                                );
                            });
                            caption(ui, name(p));
                            if preview {
                                small(ui, bi!("PC anterior   ·   {}", "Old PC   ·   {}", txt(p)));
                                if covered {
                                    small(ui, tr("Destino en este PC", "Destination on this PC"));
                                    location(ui, &translate(p, &self.pairs));
                                }
                            } else {
                                location(ui, p);
                                if missing {
                                    small(ui, tr("Comprueba si la moviste o si hace falta conectar otro disco.", "Check if the folder moved or if another drive needs to be connected."));
                                } else if !covered {
                                    if safe(p) {
                                        if primary(ui, tr("Añadir carpeta completa", "Add entire folder")) {
                                            add = Some(p.clone())
                                        }
                                    } else {
                                        small(ui, tr("Ubicación protegida. Añade una carpeta de proyecto específica en Crear copia.", "Protected location. Add a specific project folder in Create backup."));
                                    }
                                }
                            }
                            ui.add_space(4.);
                            ui.separator();
                        }
                        for (p, _) in c.paths.iter().filter(|(_, k)| k == "Historial") {
                            ui.collapsing(tr("Dónde se guarda el historial", "Where chat history is stored"), |ui| {
                                small(ui, tr("Forma parte del perfil de Codex.", "Included in your Codex profile."));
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
                tr("Volver a los destinos", "Back to destinations")
            } else {
                tr("Revisar toda la copia", "Review entire backup")
            })
            .clicked()
        {
            self.page = if preview { 2 } else { 0 };
        }
    }

    pub(super) fn review_ui(&mut self, ui: &mut Ui) {
        let fixes = self.page == 3;
        let (title, desc) = if fixes {
            (tr("Rutas del código", "Code paths"), tr("Detecta si un programa busca archivos en una ubicación antigua o fuera de la copia.", "Find programs that look for files at old locations or outside your backup."))
        } else {
            (tr("Dependencias", "Dependencies"), tr("Comprueba qué herramientas y paquetes necesita cada proyecto para funcionar en este PC.", "Check which tools and packages each project needs to run on this PC."))
        };
        head(
            ui,
            tr("REVISIÓN DE PROYECTOS", "PROJECT REVIEW"),
            title,
            desc,
        );
        if self.info.is_some() {
            panel(ui, |ui| {
                caption(
                    ui,
                    tr("Estás revisando una copia", "You are previewing a backup"),
                );
                small(ui, tr("Termina la restauración para analizar los proyectos en sus carpetas nuevas o vuelve a Crear copia para revisar los archivos locales.", "Finish restoring to scan projects in their new folders, or return to Create backup to check local files."));
                if primary(ui, tr("Volver a los destinos", "Back to destinations")) {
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
                        tr("ARCHIVOS Y CARPETAS", "FILES AND FOLDERS")
                    } else {
                        tr("PROGRAMAS Y PAQUETES", "TOOLS AND PACKAGES")
                    },
                    if fixes { BLUE } else { GREEN },
                );
                ui.add_space(4.);
                ui.label(
                    T::new(if fixes {
                        tr(
                            "¿Dónde busca tus archivos el programa?",
                            "Where does your program look for files?",
                        )
                    } else {
                        tr(
                            "¿Qué necesita tu proyecto para arrancar?",
                            "What does your project need to run?",
                        )
                    })
                    .font(strong(21.)),
                );
                small(
                    ui,
                    if fixes {
                        tr("Por ejemplo, si una imagen estaba en el escritorio del PC anterior, podrás indicar dónde está ahora y revisar el cambio antes de aplicarlo.", "For example, if an image was on your old desktop, you can select its new location and review the change before applying it.")
                    } else {
                        tr("Por ejemplo, un proyecto de Python puede necesitar paquetes adicionales. Verás lo que se detectó y qué se puede instalar.", "For example, a Python project may need extra packages. See what was detected and which packages can be installed.")
                    },
                );
                ui.add_space(6.);
                ui.separator();
                caption(
                    ui,
                    bi!(
                        "Carpetas que se revisarán   ·   {}",
                        "Folders to scan   ·   {}",
                        roots.len()
                    ),
                );
                for p in roots.iter().take(3) {
                    small(ui, txt(p));
                }
                if roots.len() > 3 {
                    ui.collapsing(
                        bi!(
                            "Ver otras {} carpetas",
                            "Show {} more folders",
                            roots.len() - 3
                        ),
                        |ui| {
                            for p in &roots[3..] {
                                small(ui, txt(p));
                            }
                        },
                    );
                }
                ui.add_space(6.);
                ui.horizontal_wrapped(|ui| {
                    if action(
                        ui,
                        tr("Analizar proyectos", "Scan projects"),
                        BLUE,
                        !roots.is_empty(),
                    ) {
                        self.review()
                    }
                    if ui.button(tr("Elegir carpetas", "Choose folders")).clicked() {
                        self.page = 0;
                        self.step = 0;
                    }
                });
                small(ui, tr("El análisis solo lee archivos. Los cambios y las instalaciones requieren tu confirmación.", "Scanning only reads files. Changes and installations require your confirmation."));
            });
            ui.add_space(6.);
            ui.collapsing(
                tr(
                    "Ya restauré una copia y quiero recuperar las rutas anteriores",
                    "I already restored a backup and want to load the original paths",
                ),
                |ui| {
                    small(
                        ui,
                        tr(
                            "Abre Rutas.json desde la carpeta de informes de tu migración.",
                            "Open Rutas.json from your migration reports folder.",
                        ),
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
                        tr("No se detectaron rutas que revisar", "No paths to review")
                    } else {
                        tr(
                            "No se detectaron proyectos compatibles",
                            "No supported projects found",
                        )
                    },
                );
                small(ui, bi!("Se revisaron {} archivos de código. Comprueba la selección de carpetas y los avisos del análisis.", "Scanned {} code files. Review your selected folders and any scan warnings.", r.files));
                if ui
                    .button(tr("Revisar carpetas", "Review folders"))
                    .clicked()
                {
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
                            if fixes {
                                tr("Referencias", "References")
                            } else {
                                tr("Proyectos", "Projects")
                            }
                        ),
                        &mut self.filter,
                        if fixes {
                            tr("Buscar archivo o ruta", "Search files or paths")
                        } else {
                            tr("Buscar proyecto o paquete", "Search projects or packages")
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
                        small(ui, tr("Sin coincidencias", "No matches"));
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
                                        bi!(
                                            "Línea {}  ·  {}",
                                            "Line {}  ·  {}",
                                            x.line,
                                            language::label(&x.reason)
                                        ),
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
                                                bi!(
                                                    "Pendientes   {}",
                                                    "Pending   {}",
                                                    x.absent.len()
                                                )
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
                        small(
                            ui,
                            tr(
                                "Borra la búsqueda o prueba con otro nombre.",
                                "Clear the search or try a different name.",
                            ),
                        );
                        return;
                    }
                    let i = selected.get();
                    ScrollArea::vertical().max_height(h).id_salt(("detail", fixes, i)).show(ui, |ui| {
                        if fixes {
                            let x = &r.fixes[i];
                            chip(ui, language::label(&x.reason), if x.reason == "Destino encontrado" { GREEN } else { WARN });
                            caption(ui, bi!("{}   ·   Línea {}", "{}   ·   Line {}", name(&x.file), x.line));
                            ui.collapsing(tr("Ver archivo de código", "View source file"), |ui| location(ui, &x.file));
                            ui.separator();
                            small(ui, tr("Ubicación escrita en el código", "Path in the code"));
                            ui.label(&x.from);
                            if x.from != x.to {
                                small(ui, tr("Nueva ubicación propuesta", "Suggested new path"));
                                ui.colored_label(GREEN, &x.to);
                            } else {
                                small(ui, tr("Elige la ubicación correcta para proponer un cambio.", "Choose the correct location to propose a change."));
                            }
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(tr("Elegir archivo", "Choose file")).clicked() {
                                    target = FileDialog::new().pick_file()
                                }
                                if ui.button(tr("Elegir carpeta", "Choose folder")).clicked() {
                                    target = FileDialog::new().pick_folder()
                                }
                            });
                            if x.reason == "Externa a la copia" {
                                let mut p = clean(&x.from.replace("\\\\", "\\"));
                                if p.is_file() {
                                    p.pop();
                                }
                                if safe(&p) && ui.button(tr("Añadir carpeta a la copia", "Add folder to backup")).clicked() {
                                    extra = Some(p.clone())
                                }
                                if ui.small_button(tr("Abrir ubicación externa", "Open external location")).clicked() {
                                    open(&p)
                                }
                            }
                            ui.separator();
                            let mut chosen = x.chosen;
                            if ui.add_enabled(x.from != x.to, egui::Checkbox::new(&mut chosen, tr("Seleccionar este cambio", "Select this change"))).changed() {
                                toggled = true;
                            }
                        } else {
                            let x = &r.projects[i];
                            chip(ui, &x.tool, BLUE);
                            caption(ui, name(&x.file));
                            ui.label(&x.status);
                            ui.collapsing(tr("Ver ubicación del proyecto", "View project location"), |ui| location(ui, &x.file));
                            ui.separator();
                            if !x.absent.is_empty() {
                                caption(ui, tr("Paquetes pendientes", "Pending packages"));
                                ui.colored_label(WARN, x.absent.join("  ·  "));
                            }
                            if !x.deps.is_empty() {
                                ui.collapsing(bi!("Ver todas las referencias ({})", "Show all references ({})", x.deps.len()), |ui| {
                                    ui.label(x.deps.join("  ·  "));
                                });
                            }
                            if x.plan.is_empty() {
                                small(ui, tr("No hay una instalación automática disponible para este elemento.", "Automatic installation is unavailable for this item."));
                            } else {
                                ui.collapsing(tr("Ver comandos de instalación", "Show install commands"), |ui| {
                                    for cmd in &x.plan {
                                        ui.monospace(cmd.join(" "));
                                    }
                                });
                                let mut chosen = x.chosen;
                                if ui.checkbox(&mut chosen, tr("Seleccionar para instalar", "Select for installation")).changed() {
                                    toggled = true;
                                }
                                small(ui, tr("Solo instala paquetes de proyectos de confianza.", "Only install packages from trusted projects."));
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
                            tr("Revisar cambios", "Review changes")
                        } else {
                            tr("Revisar instalación", "Review installation")
                        }
                    ),
                    BLUE,
                    n > 0,
                ) {
                    self.confirm = if fixes { 3 } else { 4 }
                }
                if n > 0
                    && ui
                        .button(tr("Quitar selección", "Clear selection"))
                        .clicked()
                {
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
                if fixes
                    && ui
                        .button(tr(
                            "Marcar destinos encontrados",
                            "Select matching destinations",
                        ))
                        .clicked()
                {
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
            ui.collapsing(
                bi!(
                    "Avisos del análisis ({})",
                    "Scan warnings ({})",
                    r.notes.len()
                ),
                |ui| {
                    for note in &r.notes {
                        small(ui, note);
                    }
                },
            );
        }
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Volver a analizar", "Scan again")).clicked() {
                self.review()
            }
            ui.menu_button(tr("Más opciones", "More options"), |ui| {
                self.save_report(ui);
                self.load_map(ui);
            });
        });
        if let Some(p) = extra {
            self.include(p.clone());
            self.message = bi!(
                "Comprueba la carpeta añadida antes de copiar. {}",
                "Review the added folder before continuing. {}",
                txt(&p)
            );
            self.step = 0;
            self.page = 0;
        }
    }

    fn load_map(&mut self, ui: &mut Ui) {
        if ui
            .button(tr("Cargar Rutas.json", "Load Rutas.json"))
            .clicked()
        {
            if let Some(p) = FileDialog::new()
                .add_filter(tr("Rutas", "Paths"), &["json"])
                .pick_file()
            {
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
                    _ => {
                        self.message = tr(
                            "Mapa no válido para este equipo",
                            "Invalid path map for this PC",
                        )
                        .into()
                    }
                }
            }
        }
    }
    fn save_report(&mut self, ui: &mut Ui) {
        if ui
            .button(tr("Guardar diagnóstico", "Save diagnostics"))
            .clicked()
        {
            if let Some(p) = FileDialog::new()
                .set_file_name("Diagnostico.json")
                .save_file()
            {
                self.message = match fs::write(
                    p,
                    serde_json::to_vec_pretty(&audit::summary(&self.report)).unwrap(),
                ) {
                    Ok(()) => tr(
                        "Resumen guardado sin rutas, nombres de chats ni comandos.",
                        "Summary saved without paths, chat titles or commands.",
                    )
                    .into(),
                    Err(e) => e.to_string(),
                }
            }
        }
    }
}
