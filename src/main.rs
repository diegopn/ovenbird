#![cfg_attr(windows, windows_subsystem = "windows")]

pub use ovenbird_core::*;

mod app;

fn main() -> gtk::glib::ExitCode {
    ovenbird_core::desktop_runtime::initialize();
    ovenbird_core::i18n::initialize();
    app::run()
}
