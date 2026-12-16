// A release build on Windows is a GUI program: no console window beside it (a debug build keeps stderr).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> Result<(), parallax::Error> {
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    parallax::run(|cx| {
        {{crate}}::launch(cx);
        {{crate}}::open_window(cx);
    })
}
