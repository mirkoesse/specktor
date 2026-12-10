// Su Windows, niente finestra di console in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    specktor_app_lib::run()
}
