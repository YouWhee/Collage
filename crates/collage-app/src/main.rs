//! Einstiegspunkt der Collagen-Anwendung.

mod app;
mod config;
mod export;
mod folder;
mod fonts;
mod import;
mod layout_state;
mod passport;
mod project;
mod proxy;
mod ui;
mod view;

use eframe::egui;

fn main() -> eframe::Result {
    disable_xim_workaround();
    // Optional: Projektdatei als erstes Argument (z. B. Doppelklick im Dateimanager).
    let initial = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Collage")
            .with_app_id("collage")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Collage",
        options,
        Box::new(move |_cc| Ok(Box::new(app::CollageApp::new(initial)))),
    )
}

/// Unter X11 mit ibus (Standard bei Linux Mint Cinnamon) kommen Umlaute über die XIM-Schnittstelle als
/// Ime-Commit an, die das egui-Textfeld ohne Vorschau-Text verwirft. Ohne XIM liefert die Tastatur
/// (xkb) die Zeichen direkt, auch ä, ö, ü, ß und Tottasten. Gesetzt wird das vor dem Fensterstart.
/// Mit `COLLAGE_KEEP_IM=1` bleibt die Eingabemethode des Systems unverändert.
fn disable_xim_workaround() {
    if std::env::var_os("COLLAGE_KEEP_IM").is_none() {
        std::env::set_var("XMODIFIERS", "@im=none");
    }
}
