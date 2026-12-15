use super::*;
use egui::{
    vec2, Align2, FontFamily, FontId, Frame, Painter, Pos2, Rect, Sense, Stroke, StrokeKind,
};
pub const BG: C = C::from_rgb(244, 247, 252);
pub const MUTED: C = C::from_rgb(79, 96, 123);
pub const BLUE: C = C::from_rgb(52, 82, 219);
pub const LINE: C = C::from_rgb(218, 225, 237);
pub const PALE: C = C::from_rgb(234, 240, 255);
pub const MINT: C = C::from_rgb(222, 247, 241);
pub const GREEN: C = C::from_rgb(0, 119, 103);
pub const RAIL: C = C::from_rgb(22, 32, 59);
const LIGHT: C = C::from_rgb(187, 201, 227);
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
fn heavy(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn theme(ctx: &egui::Context) {
    let logo = crate::logo();
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [logo.width as usize, logo.height as usize],
        &logo.rgba,
    );
    let tex = ctx.load_texture("brand", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique("brand"), tex));
    let mut fonts = egui::FontDefinitions::default();
    for (family, file) in [
        ("regular", "segoeui.ttf"),
        ("semibold", "seguisb.ttf"),
        ("bold", "segoeuib.ttf"),
    ] {
        let mut stack = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(bytes) = fs::read(Path::new(r"C:\Windows\Fonts").join(file)) {
            fonts
                .font_data
                .insert(family.into(), Arc::new(egui::FontData::from_owned(bytes)));
            stack.insert(0, family.into());
        }
        let key = if family == "regular" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(family.into())
        };
        fonts.families.insert(key, stack);
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.global_style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = C::WHITE;
    style.visuals.widgets.noninteractive.fg_stroke.color = INK;
    style.visuals.selection.bg_fill = BLUE;
    style.visuals.selection.stroke = Stroke::new(1.5, C::WHITE);
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., LINE);
    style.visuals.widgets.inactive.weak_bg_fill = C::WHITE;
    style.visuals.widgets.inactive.bg_fill = C::WHITE;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1., LINE);
    style.visuals.widgets.hovered.weak_bg_fill = PALE;
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1., BLUE);
    style.visuals.widgets.active.weak_bg_fill = PALE;
    style.visuals.widgets.inactive.corner_radius = 8.into();
    style.visuals.widgets.hovered.corner_radius = 8.into();
    style.visuals.widgets.active.corner_radius = 8.into();
    style.visuals.extreme_bg_color = BG;
    style.spacing.item_spacing = vec2(9., 8.);
    style.spacing.interact_size.y = 31.;
    style.spacing.button_padding = vec2(13., 7.);
    style.spacing.icon_width = 18.;
    style
        .text_styles
        .insert(egui::TextStyle::Body, FontId::proportional(15.));
    style
        .text_styles
        .insert(egui::TextStyle::Button, strong(14.));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, heavy(25.));
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|v| *v = style.clone());
}
pub fn head(ui: &mut Ui, k: &str, title: &str, desc: &str) {
    ui.label(T::new(k).font(strong(12.)).color(BLUE));
    ui.label(
        T::new(title)
            .font(heavy(if ui.available_width() < 670. {
                26.
            } else {
                31.
            }))
            .color(INK),
    );
    ui.label(T::new(desc).size(16.).color(MUTED));
    ui.add_space(10.);
}
pub fn boxframe() -> Frame {
    Frame::new()
        .fill(C::WHITE)
        .corner_radius(15)
        .stroke(Stroke::new(1., LINE))
        .inner_margin(18)
}
pub fn small(ui: &mut Ui, s: impl Into<String>) {
    ui.label(T::new(s.into()).size(14.).color(MUTED));
}
pub fn caption(ui: &mut Ui, s: impl Into<String>) {
    ui.label(T::new(s.into()).font(strong(16.)));
}
pub fn action(ui: &mut Ui, t: &str, color: C, enabled: bool) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(T::new(t).font(strong(15.)).color(C::WHITE))
            .fill(if enabled {
                color
            } else {
                C::from_rgb(123, 137, 158)
            })
            .corner_radius(9)
            .stroke(Stroke::NONE)
            .min_size(vec2(120., 39.)),
    )
    .clicked()
}
fn line(p: &Painter, a: Pos2, b: Pos2, s: f32, c: C) {
    p.line_segment([a, b], Stroke::new(s, c));
}
fn trace(p: &Painter, a: Pos2, xy: &[(f32, f32)], c: C, w: f32) {
    p.add(egui::Shape::line(
        xy.iter().map(|(x, y)| a + vec2(*x, *y)).collect(),
        Stroke::new(w, c),
    ));
}
fn outline(p: &Painter, r: Rect, rad: u8, c: C, w: f32) {
    p.rect_stroke(r, rad, Stroke::new(w, c), StrokeKind::Inside);
}
fn icon(p: &Painter, a: Pos2, n: usize, c: C) {
    let draw = |xy: &[(f32, f32)]| trace(p, a, xy, c, 1.75);
    match n {
        5 => {
            draw(&[(-10., 0.), (0., -9.), (10., 0.)]);
            draw(&[
                (-7., -2.),
                (-7., 8.),
                (-2., 8.),
                (-2., 2.),
                (2., 2.),
                (2., 8.),
                (7., 8.),
                (7., -2.),
            ]);
        }
        0 | 2 => {
            let d = if n == 0 { -1. } else { 1. };
            draw(&[(0., -6. * d), (0., 8. * d)]);
            draw(&[(-5., 3. * d), (0., 8. * d), (5., 3. * d)]);
            draw(&[(-8., -4. * d), (-8., -9. * d), (8., -9. * d), (8., -4. * d)]);
        }
        1 => {
            outline(
                p,
                Rect::from_center_size(a - vec2(0., 1.), vec2(19., 15.)),
                4,
                c,
                1.6,
            );
            draw(&[(-5., 6.), (-6., 10.), (0., 6.)]);
            draw(&[(-5., -3.), (5., -3.)]);
            draw(&[(-5., 1.), (2., 1.)]);
        }
        3 => {
            draw(&[(-5., -5.), (-10., 0.), (-5., 5.)]);
            draw(&[(5., -5.), (10., 0.), (5., 5.)]);
            draw(&[(2., -8.), (-2., 8.)]);
        }
        4 => {
            draw(&[
                (-8., -5.),
                (0., -9.),
                (8., -5.),
                (8., 5.),
                (0., 9.),
                (-8., 5.),
                (-8., -5.),
                (0., -1.),
                (8., -5.),
            ]);
            draw(&[(0., -1.), (0., 9.)]);
        }
        6 => {
            p.circle_stroke(a, 9., Stroke::new(1.6, c));
            p.text(a, Align2::CENTER_CENTER, "?", strong(14.), c);
        }
        7 => {
            outline(
                p,
                Rect::from_center_size(a + vec2(0., 3.), vec2(15., 12.)),
                3,
                c,
                1.6,
            );
            draw(&[
                (-5., -2.),
                (-5., -6.),
                (-3., -9.),
                (3., -9.),
                (5., -6.),
                (5., -2.),
            ]);
            draw(&[(0., 2.), (0., 5.)]);
        }
        8 => {
            outline(p, Rect::from_center_size(a, vec2(18., 18.)), 4, c, 1.6);
            draw(&[(-5., -4.), (2., -4.), (2., -8.)]);
            draw(&[(-5., 8.), (-5., 2.), (5., 2.), (5., 8.)]);
        }
        _ => {
            p.circle_stroke(a, 9., Stroke::new(1.6, c));
            draw(&[(-4., -4.), (4., 4.)]);
            draw(&[(-4., 4.), (4., -4.)]);
        }
    }
}
pub fn rail(ui: &mut Ui, current: usize) -> Option<usize> {
    let mut next = None;
    ui.add_space(10.);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.), Sense::hover());
    let p = ui.painter();
    let a = r.left_center() + vec2(24., 0.);
    let texture = ui
        .ctx()
        .data_mut(|data| data.get_temp::<egui::TextureHandle>(egui::Id::unique("brand")));
    if let Some(texture) = texture {
        p.image(
            texture.id(),
            Rect::from_center_size(a, vec2(40., 40.)),
            Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            C::WHITE,
        );
    }
    p.text(
        a + vec2(30., 0.),
        Align2::LEFT_CENTER,
        "Traslado Codex",
        heavy(18.),
        C::WHITE,
    );
    let compact = ui.available_height() < 570.;
    ui.add_space(if compact { 5. } else { 22. });
    for (t, items) in [
        (
            tr("MIGRACIÓN", "MIGRATION"),
            &[
                (5, tr("Inicio", "Home")),
                (0, tr("Crear copia", "Create backup")),
                (2, tr("Restaurar copia", "Restore backup")),
            ][..],
        ),
        (
            tr("HERRAMIENTAS", "TOOLS"),
            &[
                (1, tr("Chats y carpetas", "Chats and folders")),
                (3, tr("Rutas del código", "Code paths")),
                (4, tr("Dependencias", "Dependencies")),
            ][..],
        ),
    ] {
        ui.horizontal(|ui| {
            ui.add_space(7.);
            ui.label(
                T::new(t)
                    .color(C::from_rgb(143, 162, 200))
                    .font(strong(11.)),
            );
        });
        for &(n, s) in items {
            let (r, resp) = ui.allocate_exact_size(
                vec2(ui.available_width(), if compact { 29. } else { 43. }),
                Sense::click(),
            );
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let active = n == current;
            let c = if active || resp.hovered() {
                C::WHITE
            } else {
                LIGHT
            };
            let p = ui.painter();
            if active || resp.hovered() {
                p.rect_filled(
                    r,
                    9,
                    if active {
                        BLUE
                    } else {
                        C::from_rgb(36, 50, 83)
                    },
                );
            }
            icon(p, r.left_center() + vec2(23., 0.), n, c);
            p.text(
                r.left_center() + vec2(46., 0.),
                Align2::LEFT_CENTER,
                s,
                strong(15.),
                c,
            );
            if resp.clicked() {
                next = Some(n)
            }
        }
        ui.add_space(if compact { 4. } else { 14. });
    }
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.label(
            T::new(tr("   Versión 3.1  ·  Beta 6", "   Version 3.1  ·  Beta 6"))
                .size(12.)
                .color(LIGHT),
        );
        language::picker(ui);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::click());
        if current == 6 || resp.hovered() {
            ui.painter().rect_filled(r, 9, C::from_rgb(36, 50, 83));
        }
        icon(ui.painter(), r.left_center() + vec2(23., 0.), 6, LIGHT);
        ui.painter().text(
            r.left_center() + vec2(46., 0.),
            Align2::LEFT_CENTER,
            tr("Guía y ayuda", "Guide and help"),
            strong(15.),
            C::WHITE,
        );
        if resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            next = Some(6)
        }
    });
    next
}
fn computer(p: &Painter, a: Pos2, laptop: bool, c: C) {
    let tint = if laptop {
        C::from_rgb(187, 233, 220)
    } else {
        C::from_rgb(198, 211, 254)
    };
    let at = |x, y| a + vec2(x, y);
    let rect = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    for x in [-100., -90., -80., 80., 90., 100.] {
        for y in [-15., -5., 5., 15.] {
            p.circle_filled(at(x, y), 1.55, tint);
        }
    }
    p.rect_filled(rect(-76., 35., 152., 5.), 3, tint);
    if !laptop {
        p.rect_filled(rect(-11., 15., 22., 20.), 3, c);
        p.rect_filled(rect(-30., 31., 60., 5.), 3, c);
    }
    let y = if laptop { -31. } else { -37. };
    p.rect_filled(rect(-56., y, 108., 65.), 7, c);
    p.rect_filled(rect(-51., y + 5., 98., 55.), 4, C::WHITE);
    p.rect_filled(rect(-45., y + 10., 86., 7.), 2, tint);
    for j in 0..3 {
        p.circle_filled(at(-40. + j as f32 * 4., y + 13.5), 1., c);
    }
    p.rect_filled(rect(-42., y + 24., 29., 5.), 2, c);
    for j in 0..3 {
        p.rect_filled(
            rect(
                -42.,
                y + 34. + j as f32 * 7.,
                if j == 2 { 20. } else { 35. },
                3.,
            ),
            2,
            tint,
        );
    }
    if laptop {
        p.rect_filled(rect(-65., 29., 126., 7.), 4, c);
        p.rect_filled(rect(-16., 29., 26., 3.), 1, tint);
    }
    let badge = at(40., 11.);
    p.circle_filled(badge, 26., C::WHITE);
    p.circle_filled(badge, 22., c);
    let d = if laptop { 1. } else { -1. };
    trace(p, badge, &[(0., -11. * d), (0., 9. * d)], C::WHITE, 3.);
    trace(
        p,
        badge,
        &[(-8., 2. * d), (0., 10. * d), (8., 2. * d)],
        C::WHITE,
        3.,
    );
}
fn option(ui: &mut Ui, dest: bool) -> bool {
    let color = if dest { GREEN } else { BLUE };
    let shade = if dest { MINT } else { PALE };
    let w = ui.available_width();
    let h = if w < 355. { 322. } else { 299. };
    let (r, res) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let res = res.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let inset = 19.;
    p.rect_filled(r.translate(vec2(0., 3.)), 16, C::from_rgb(228, 233, 242));
    p.rect_filled(r, 16, C::WHITE);
    outline(
        p,
        r,
        16,
        if res.hovered() || res.has_focus() {
            color
        } else {
            LINE
        },
        1.3,
    );
    let top = Rect::from_min_size(r.min + vec2(10., 10.), vec2(w - 20., 105.));
    p.rect_filled(top, 10, shade);
    computer(p, top.center(), dest, color);
    let a = r.min + vec2(inset, 130.);
    p.text(
        a,
        Align2::LEFT_TOP,
        if dest {
            tr("PC NUEVO", "NEW PC")
        } else {
            tr("PC ANTERIOR", "OLD PC")
        },
        strong(12.),
        color,
    );
    p.text(
        a + vec2(0., 20.),
        Align2::LEFT_TOP,
        if dest {
            tr("Restaurar una copia", "Restore a backup")
        } else {
            tr("Crear una copia", "Create a backup")
        },
        heavy(if w < 310. { 20. } else { 23. }),
        INK,
    );
    let text = if dest {
        tr(
            "Abre tu copia y elige dónde guardar los proyectos en este equipo.",
            "Open your backup and choose where to put your projects on this PC.",
        )
    } else {
        tr(
            "Guarda tus chats, ajustes y proyectos en un archivo protegido con contraseña.",
            "Save chats, settings and projects in a password-protected file.",
        )
    };
    let galley = p.layout(
        text.to_owned(),
        FontId::proportional(15.),
        MUTED,
        w - 2. * inset,
    );
    p.galley(a + vec2(0., 56.), galley, MUTED);
    let b = Rect::from_min_size(
        r.left_bottom() + vec2(inset, -60.),
        vec2(w - inset * 2., 41.),
    );
    p.rect_filled(
        b,
        9,
        if res.hovered() {
            color.gamma_multiply(0.9)
        } else {
            color
        },
    );
    p.text(
        b.center() - vec2(9., 0.),
        Align2::CENTER_CENTER,
        if dest {
            tr("Elegir una copia", "Choose a backup")
        } else {
            tr("Preparar mi copia", "Prepare my backup")
        },
        strong(15.),
        C::WHITE,
    );
    trace(
        p,
        b.right_center(),
        &[(-29., 0.), (-16., 0.), (-21., -5.)],
        C::WHITE,
        1.8,
    );
    line(
        p,
        b.right_center() - vec2(16., 0.),
        b.right_center() + vec2(-21., 5.),
        1.8,
        C::WHITE,
    );
    res.clicked()
}
pub fn landing(ui: &mut Ui) -> Option<usize> {
    head(
        ui,
        tr("ASISTENTE DE MIGRACIÓN", "MIGRATION ASSISTANT"),
        tr("¿En qué equipo estás?", "Which PC are you using?"),
        tr(
            "Elige el equipo que estás usando ahora. Te guiaremos paso a paso.",
            "Choose the computer you are using now. We will guide you through each step.",
        ),
    );
    let mut nav = None;
    ui.spacing_mut().item_spacing.x = 18.;
    ui.columns(2, |cols| {
        if option(&mut cols[0], false) {
            nav = Some(0)
        }
        if option(&mut cols[1], true) {
            nav = Some(2)
        }
    });
    ui.add_space(16.);
    boxframe().show(ui, |ui| {
        ui.set_width(ui.available_width());
        caption(ui, tr("Antes de empezar", "Before you start"));
        ui.add_space(4.);
        ui.columns(3, |cols| {
            for (i, (title, desc)) in [
                (
                    tr("Cierra Codex", "Close Codex"),
                    tr(
                        "Cierra también ChatGPT antes de copiar o restaurar.",
                        "Close ChatGPT too before you back up or restore.",
                    ),
                ),
                (
                    tr("Prepara un disco", "Prepare a drive"),
                    tr(
                        "Usa un disco externo con espacio para tus archivos.",
                        "Use an external drive with enough room for your files.",
                    ),
                ),
                (
                    tr("Guarda la clave", "Save the password"),
                    tr(
                        "La necesitarás para abrir la copia en el PC nuevo.",
                        "You will need it to open your backup on the new PC.",
                    ),
                ),
            ]
            .iter()
            .enumerate()
            {
                let u = &mut cols[i];
                let (r, _) = u.allocate_exact_size(vec2(u.available_width(), 25.), Sense::hover());
                icon(u.painter(), r.left_center() + vec2(10., 0.), 9 - i, BLUE);
                u.painter().text(
                    r.left_center() + vec2(30., 0.),
                    Align2::LEFT_CENTER,
                    *title,
                    strong(14.5),
                    INK,
                );
                small(u, *desc);
            }
        });
    });
    nav
}
pub fn steps(ui: &mut Ui, idx: usize, names: &[&str]) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
    let p = ui.painter();
    let span = r.width() / names.len() as f32;
    for (i, t) in names.iter().enumerate() {
        let a = r.left_center() + vec2(i as f32 * span + 14., 0.);
        p.circle_filled(
            a,
            13.,
            if i == idx {
                BLUE
            } else if i < idx {
                GREEN
            } else {
                C::from_rgb(223, 230, 243)
            },
        );
        if i < idx {
            trace(p, a, &[(-5., 0.), (-1., 4.), (6., -4.)], C::WHITE, 2.);
        } else {
            p.text(
                a,
                Align2::CENTER_CENTER,
                (i + 1).to_string(),
                strong(14.),
                if i == idx { C::WHITE } else { MUTED },
            );
        }
        let b = p.text(
            a + vec2(21., 0.),
            Align2::LEFT_CENTER,
            *t,
            strong(14.),
            if i == idx { BLUE } else { MUTED },
        );
        if i + 1 < names.len() && b.right() + 18. < a.x + span - 25. {
            line(
                p,
                b.right_center() + vec2(10., 0.),
                a + vec2(span - 22., 0.),
                1.3,
                LINE,
            );
        }
    }
    ui.add_space(5.);
}
