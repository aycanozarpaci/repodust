// Keep a release build on Windows from opening an extra console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    repodust_app_lib::run();
}
