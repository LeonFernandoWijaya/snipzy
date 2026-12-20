//! Log ke file dan pesan saat aplikasi berhenti mendadak.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::Context;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::prelude::*;

const MAX_LOG_FILES: usize = 7;

static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Memasang log dan panic hook. Aplikasi tetap berjalan walau log tidak bisa ditulis.
///
/// Simpan nilai kembaliannya sampai aplikasi selesai agar log sempat ditulis.
pub fn init(dir: &Path) -> Option<WorkerGuard> {
    let guard = start_logging(dir).ok();
    if guard.is_some() {
        _ = LOG_DIR.set(dir.to_path_buf());
    }
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(panic = %info, %backtrace, "aplikasi mengalami panic");
        // Proses berhenti setelah hook ini, jadi laporan ditulis langsung ke file terpisah
        // alih-alih bergantung pada antrean log di background.
        if let Some(dir) = LOG_DIR.get() {
            _ = std::fs::write(dir.join("crash.txt"), format!("{info}\n\n{backtrace}"));
        }
        show_fatal_message();
        default_hook(info);
    }));
    guard
}

fn start_logging(dir: &Path) -> anyhow::Result<WorkerGuard> {
    std::fs::create_dir_all(dir).context("folder log gagal dibuat")?;
    let file = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("snipzy")
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(dir)
        .context("file log gagal dibuka")?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    // `Targets` memahami format RUST_LOG dasar ("info", "snipzy_ui=debug") tanpa regex.
    let filter = std::env::var("RUST_LOG")
        .ok()
        .and_then(|value| value.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(LevelFilter::INFO));
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(writer)
                .with_ansi(false),
        )
        .with(filter)
        .try_init()
        .context("log sudah terpasang")?;
    Ok(guard)
}

/// Pesan untuk user. Detailnya hanya ada di log.
pub fn show_fatal_message() {
    let indonesian = snipzy_win32::system::is_indonesian();
    let text = if indonesian {
        "Snipzy harus ditutup karena ada masalah. Buka lagi untuk melanjutkan.\n\n\
         Jika terulang, kirimkan isi folder %LOCALAPPDATA%\\Snipzy\\data\\logs."
    } else {
        "Snipzy ran into a problem and has to close. Open it again to continue.\n\n\
         If this keeps happening, send the contents of %LOCALAPPDATA%\\Snipzy\\data\\logs."
    };
    snipzy_win32::dialog::show_fatal("Snipzy", text);
}
