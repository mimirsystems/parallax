//! Desktop and iOS entry point. Android starts from lib.rs.

fn main() -> Result<(), parallax::Error> {
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    parallax::run_with_window_when_shown(services_demo::launch, services_demo::open_window)
}
