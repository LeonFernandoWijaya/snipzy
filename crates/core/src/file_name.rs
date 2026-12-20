//! Nama file bawaan untuk hasil screenshot.

/// Waktu lokal, dibaca dari OS oleh pemanggil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    /// Tahun.
    pub year: u16,
    /// Bulan (1 sampai 12).
    pub month: u16,
    /// Hari.
    pub day: u16,
    /// Jam (0 sampai 23).
    pub hour: u16,
    /// Menit.
    pub minute: u16,
    /// Detik.
    pub second: u16,
}

/// Nama seperti `Snipzy 2026-12-17 211530.png`: terurut waktu dan sah di Windows.
#[must_use]
pub fn default_name(time: LocalTime) -> String {
    let LocalTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
    } = time;
    format!("Snipzy {year:04}-{month:02}-{day:02} {hour:02}{minute:02}{second:02}.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_is_padded_and_has_no_reserved_characters() {
        let time = LocalTime {
            year: 2026,
            month: 1,
            day: 2,
            hour: 3,
            minute: 4,
            second: 5,
        };
        let name = default_name(time);
        assert_eq!(name, "Snipzy 2026-01-02 030405.png");
        assert!(!name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*']));
    }
}
