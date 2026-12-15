use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
pub fn tr<'a>(es: &'a str, en: &'a str) -> &'a str {
    if english() {
        en
    } else {
        es
    }
}
pub fn init() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: Windows returns a LANGID by value, without arguments or pointers.
    let primary = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
    ENGLISH.store(select(primary, std::env::args()), Ordering::Relaxed);
}
pub fn picker(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        for (en, name) in [(false, "Español"), (true, "English")] {
            let active = english() == en;
            let button = egui::Button::new(
                egui::RichText::new(name)
                    .size(14.)
                    .color(egui::Color32::WHITE),
            )
            .fill(if active {
                egui::Color32::from_rgb(52, 82, 219)
            } else {
                egui::Color32::from_rgb(42, 56, 92)
            })
            .min_size(egui::vec2(87., 30.));
            if ui.add(button).clicked() {
                ENGLISH.store(en, Ordering::Relaxed);
                ui.ctx().request_repaint();
            }
        }
    });
}
// Archive labels and selection keys are stable across languages.
pub fn label(s: &str) -> &str {
    if !english() {
        return s;
    }
    match s {
        "Destino encontrado" => "Destination found",
        "Externa a la copia" => "Outside backup",
        "Sin correspondencia" => "No matching path",
        "No existe el destino" => "Destination missing",
        "Revisar expresión" => "Check expression",
        "Elegido manualmente" => "Selected manually",
        "Proyecto" => "Project",
        "Catálogo" => "Catalog",
        "Resultados / espacio" => "Output / workspace",
        _ => s,
    }
}

fn select(primary: u16, args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter()
        .find_map(|arg| match arg.as_str() {
            "--lang=en" => Some(true),
            "--lang=es" => Some(false),
            _ => None,
        })
        .unwrap_or(primary == 9)
}
#[test]
fn language_follows_windows_or_explicit_choice() {
    assert!(select(9, []));
    assert!(!select(10, []));
    assert!(select(10, ["--lang=en".into()]));
    assert!(!select(9, ["--lang=es".into()]));
}
