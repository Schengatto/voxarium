//! What the window needs only on macOS: the menu, without which copy and paste do not work, and a check on where the app is.
use muda::{Menu, PredefinedMenuItem as Item, Submenu};

/// The menu bar. It must live as long as the window.
pub fn menu() -> Option<Menu> {
    let line = Item::separator;
    let app = Submenu::new("Voxarium", true);
    app.append_items(&[&Item::about(None, None), &line(), &Item::hide(None), &Item::hide_others(None), &Item::show_all(None), &line(), &Item::quit(None)]).ok()?;
    let edit = Submenu::new(crate::tr!("Modifica", "Edit"), true);
    edit.append_items(&[&Item::undo(None), &Item::redo(None), &line(), &Item::cut(None), &Item::copy(None), &Item::paste(None), &Item::select_all(None)]).ok()?;
    let window = Submenu::new(crate::tr!("Finestra", "Window"), true);
    window.append_items(&[&Item::minimize(None), &Item::fullscreen(None), &line(), &Item::close_window(None)]).ok()?;
    let bar = Menu::new();
    bar.append_items(&[&app, &edit, &window]).ok()?;
    bar.init_for_nsapp();
    Some(bar)
}

/// Opened from where it was downloaded, macOS runs a hidden copy of the app in a folder that changes every time: agents and the start with the
/// computer would point to a program that is no longer there.
pub fn out_of_place() -> bool {
    std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains("/AppTranslocation/") || p.starts_with("/Volumes/"))
}
pub fn ask_to_move() {
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Info).set_title("Voxarium")
        .set_description(crate::tr!("Trascina Voxarium nella cartella Applicazioni, poi aprilo da lì.", "Drag Voxarium into the Applications folder, then open it from there.")).show();
}
