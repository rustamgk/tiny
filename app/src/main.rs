#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod controller;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod store;
#[cfg(windows)]
mod strip;
#[cfg(windows)]
mod win;
#[cfg(windows)]
mod zones;

#[cfg(windows)]
fn main() {
    controller::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Tiny runs on Windows only.");
}
