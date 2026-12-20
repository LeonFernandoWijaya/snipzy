//! Titik masuk Snipzy: merakit layanan lalu menyerahkan kendali ke `snipzy-ui`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod diagnostics;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(
                error = format!("{error:#}"),
                "aplikasi berhenti karena error"
            );
            diagnostics::show_fatal_message();
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn run() -> anyhow::Result<()> {
    use std::sync::Arc;

    use anyhow::Context;
    use snipzy_storage::{PngStore, SettingsFile};
    use snipzy_ui::{AUTOSTART_ARGUMENT, Launch, Services};
    use snipzy_win32::system::{Runtime, SingleInstance};
    use snipzy_win32::window::{RemoteCommand, notify_existing};

    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let has = |flag: &str| arguments.iter().any(|argument| argument == flag);
    let launch = if has("--snip") {
        Launch::Snip
    } else if has(AUTOSTART_ARGUMENT) {
        Launch::Tray
    } else {
        Launch::Window
    };
    let Some(_instance) = SingleInstance::acquire("Snipzy")? else {
        let command = match launch {
            // Sudah berjalan di tray: tidak ada yang perlu dilakukan.
            Launch::Tray => return Ok(()),
            Launch::Snip => RemoteCommand::Snip,
            Launch::Window => RemoteCommand::Show,
        };
        anyhow::ensure!(
            notify_existing(command),
            "instance yang berjalan tidak merespons"
        );
        return Ok(());
    };

    let dirs = directories::ProjectDirs::from("", "", "Snipzy")
        .context("folder profil user tidak ditemukan")?;
    let _log = diagnostics::init(&dirs.data_local_dir().join("logs"));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "mulai");

    let _runtime = Runtime::start()?;
    let services = Services {
        settings: Arc::new(SettingsFile::new(dirs.config_dir())),
        images: Arc::new(PngStore),
    };
    snipzy_ui::run(services, launch)?;
    tracing::info!("selesai");
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    // Lihat ADR-0001: target aplikasi ini hanya Windows.
}
