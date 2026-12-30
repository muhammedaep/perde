#[cfg(target_os = "macos")]
mod app;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod geometry;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod link;
#[cfg(target_os = "macos")]
mod update;

#[cfg(target_os = "macos")]
fn main() {
    app::run();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Perde yalnız macOS'ta çalışır.");
}
