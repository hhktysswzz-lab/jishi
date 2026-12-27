#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(any(windows, test))]
#[path = "gui/model.rs"]
mod model;
#[cfg(windows)]
#[path = "gui/windows.rs"]
mod windows;
#[cfg(windows)]
fn main() -> eframe::Result {
    windows::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("图形界面仅支持 Windows，请使用 jishi 命令行版。")
}
