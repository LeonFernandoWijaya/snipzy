//! Teks antarmuka dari file terjemahan di `locales/`.

use snipzy_core::settings::Language;

const INDONESIAN: &str = include_str!("../locales/id.txt");
const ENGLISH: &str = include_str!("../locales/en.txt");

/// Kumpulan teks dalam satu bahasa.
#[derive(Debug, Clone, Copy)]
pub struct Strings {
    source: &'static str,
}

impl Strings {
    pub fn new(language: Language) -> Self {
        let indonesian = match language {
            Language::System => snipzy_win32::system::is_indonesian(),
            Language::Indonesian => true,
            Language::English => false,
        };
        Self {
            source: if indonesian { INDONESIAN } else { ENGLISH },
        }
    }

    /// Teks untuk `key`. Kunci yang tidak ada ditampilkan apa adanya agar mudah ditemukan;
    /// test memastikan hal itu tidak terjadi di kode yang dirilis.
    pub fn get(self, key: &'static str) -> &'static str {
        entries(self.source)
            .find(|(name, _)| *name == key)
            .map_or(key, |(_, text)| text)
    }

    /// Teks untuk `key` dengan `{name}` diganti `value`.
    pub fn with(self, key: &'static str, values: &[(&str, &str)]) -> String {
        values
            .iter()
            .fold(self.get(key).to_owned(), |text, (name, value)| {
                text.replace(&format!("{{{name}}}"), value)
            })
    }
}

fn entries(source: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    source
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(" = "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn keys(source: &'static str) -> BTreeSet<&'static str> {
        entries(source).map(|(key, _)| key).collect()
    }

    #[test]
    fn both_languages_have_the_same_messages_and_placeholders() {
        assert_eq!(keys(INDONESIAN), keys(ENGLISH));
        let placeholders = |text: &str| -> BTreeSet<String> {
            text.split('{')
                .skip(1)
                .filter_map(|p| p.split_once('}'))
                .map(|p| p.0.into())
                .collect()
        };
        for ((key, id), (_, en)) in entries(INDONESIAN).zip(entries(ENGLISH)) {
            assert_eq!(placeholders(id), placeholders(en), "{key}");
        }
    }

    #[test]
    fn every_key_used_in_code_exists_and_none_are_left_over() {
        let code = [
            include_str!("main_window.rs"),
            include_str!("overlay.rs"),
            include_str!("preview.rs"),
            include_str!("toolbar.rs"),
        ]
        .concat();
        let used: BTreeSet<&str> = code
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|text| {
                let mut parts = text.split('.');
                let word = |part: Option<&str>| {
                    part.is_some_and(|part| {
                        !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                    })
                };
                word(parts.next()) && word(parts.next()) && parts.next().is_none()
            })
            .collect();
        assert_eq!(used, keys(INDONESIAN));
    }

    #[test]
    fn placeholders_are_filled() {
        let strings = Strings::new(Language::English);
        assert_eq!(
            strings.with("overlay.size", &[("width", "640"), ("height", "480")]),
            "640 × 480"
        );
    }
}
