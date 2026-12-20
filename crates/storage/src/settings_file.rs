use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use snipzy_core::ports::{LoadedSettings, SettingsStore, StoreError};
use snipzy_core::settings::Settings;

use crate::atomic::write_atomic;

/// File pengaturan yang wajar jauh di bawah 1 KB.
const MAX_LEN: u64 = 64 * 1024;

/// Pengaturan dalam file JSON.
#[derive(Debug, Clone)]
pub struct SettingsFile {
    path: PathBuf,
}

impl SettingsFile {
    /// Memakai `settings.json` di dalam `dir`. Folder dibuat saat pertama kali menyimpan.
    #[must_use]
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join("settings.json"),
        }
    }

    fn read(&self) -> std::io::Result<Settings> {
        let mut text = String::new();
        let file = std::fs::File::open(&self.path)?;
        let len = file.take(MAX_LEN + 1).read_to_string(&mut text)?;
        if len as u64 > MAX_LEN {
            return Err(ErrorKind::FileTooLarge.into());
        }
        Ok(serde_json::from_str(&text)?)
    }
}

impl SettingsStore for SettingsFile {
    fn load(&self) -> LoadedSettings {
        match self.read() {
            Ok(settings) => LoadedSettings::Ready(settings.validated()),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                LoadedSettings::Ready(Settings::default())
            }
            Err(error) => {
                tracing::warn!(%error, "file pengaturan tidak terbaca, memakai nilai default");
                if let Err(error) =
                    std::fs::rename(&self.path, self.path.with_extension("corrupt.json"))
                {
                    tracing::warn!(%error, "salinan file pengaturan yang rusak gagal dibuat");
                }
                LoadedSettings::Recovered(Settings::default())
            }
        }
    }

    fn save(&self, settings: &Settings) -> Result<(), StoreError> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(StoreError::Other)?;
        }
        write_atomic(&self.path, |out| {
            Ok(serde_json::to_writer_pretty(out, settings)?)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipzy_core::editor::Tool;
    use snipzy_core::style::{ShapeKind, Swatch};

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsFile::new(&dir.path().join("belum-ada"));
        assert_eq!(store.load(), LoadedSettings::Ready(Settings::default()));
    }

    #[test]
    fn saved_settings_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsFile::new(&dir.path().join("baru"));
        let mut settings = Settings {
            tool: Tool::Shape,
            tray_notice_shown: true,
            ..Settings::default()
        };
        settings.styles.color = Swatch::Green.rgb();
        settings.styles.shape = ShapeKind::Star;
        store.save(&settings).unwrap();
        assert_eq!(store.load(), LoadedSettings::Ready(settings));
    }

    #[test]
    fn corrupt_file_is_kept_aside_and_replaced_by_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsFile::new(dir.path());
        std::fs::write(dir.path().join("settings.json"), "{ rusak").unwrap();
        assert_eq!(store.load(), LoadedSettings::Recovered(Settings::default()));
        let kept = std::fs::read_to_string(dir.path().join("settings.corrupt.json")).unwrap();
        assert_eq!(kept, "{ rusak");
        assert_eq!(store.load(), LoadedSettings::Ready(Settings::default()));
    }

    #[test]
    fn oversized_file_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsFile::new(dir.path());
        std::fs::write(dir.path().join("settings.json"), " ".repeat(70_000)).unwrap();
        assert!(matches!(store.load(), LoadedSettings::Recovered(_)));
    }
}
