/// Kegagalan panggilan Win32 beserta apa yang sedang dikerjakan.
#[derive(Debug, thiserror::Error)]
#[error("{action} gagal")]
pub struct Error {
    action: &'static str,
    #[source]
    source: windows::core::Error,
}

impl Error {
    /// Error dari `GetLastError` untuk fungsi yang hanya mengembalikan nilai kosong.
    pub(crate) fn last(action: &'static str) -> Self {
        Self {
            action,
            source: windows::core::Error::from_thread(),
        }
    }
}

/// Hasil operasi Win32.
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) trait Context<T> {
    /// Menambahkan penjelasan operasi ke error Win32.
    fn doing(self, action: &'static str) -> Result<T>;
}

impl<T> Context<T> for windows::core::Result<T> {
    fn doing(self, action: &'static str) -> Result<T> {
        self.map_err(|source| Error { action, source })
    }
}
