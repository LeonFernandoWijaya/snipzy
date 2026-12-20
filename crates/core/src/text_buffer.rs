//! Buffer teks yang sedang diketik: kursor, seleksi, dan undo.
//!
//! Semua posisi adalah indeks byte yang selalu berada di batas grapheme, sehingga
//! emoji dan huruf berdiakritik dihapus dan dilewati sebagai satu karakter.

use std::ops::Range;

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// Batas panjang satu anotasi. Mencegah paste raksasa membekukan layout teks.
pub const MAX_BYTES: usize = 8 * 1024;
const MAX_HISTORY: usize = 200;

/// Arah gerak kursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Satu karakter ke kiri.
    Left,
    /// Satu karakter ke kanan.
    Right,
    /// Ke awal kata sebelumnya.
    WordLeft,
    /// Ke awal kata berikutnya.
    WordRight,
    /// Ke awal baris.
    LineStart,
    /// Ke akhir baris.
    LineEnd,
    /// Ke awal teks.
    Start,
    /// Ke akhir teks.
    End,
}

/// Apakah seleksi dipertahankan saat kursor bergerak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    /// Seleksi dilepas (tanpa Shift).
    Collapse,
    /// Seleksi diperpanjang (dengan Shift).
    Extend,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Snapshot {
    text: String,
    caret: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LastEdit {
    Typing,
    Other,
}

/// Teks yang sedang diedit.
#[derive(Debug, Clone)]
pub struct TextBuffer {
    text: String,
    caret: usize,
    anchor: usize,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    last_edit: LastEdit,
}

impl TextBuffer {
    /// Buffer berisi `text` dengan kursor di akhir.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let text = sanitize(text, MAX_BYTES);
        let end = text.len();
        Self {
            text,
            caret: end,
            anchor: end,
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: LastEdit::Other,
        }
    }

    /// Isi teks.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Posisi kursor (indeks byte).
    #[must_use]
    pub const fn caret(&self) -> usize {
        self.caret
    }

    /// Rentang teks yang diseleksi, bisa kosong.
    #[must_use]
    pub fn selection(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    /// Teks yang diseleksi, `None` jika tidak ada.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.text
            .get(self.selection())
            .filter(|text| !text.is_empty())
    }

    /// Menyisipkan teks dan mengganti seleksi. Karakter kontrol dibuang.
    pub fn insert(&mut self, input: &str) {
        let selection = self.selection();
        let room = MAX_BYTES.saturating_sub(self.text.len() - selection.len());
        let input = sanitize(input, room);
        if input.is_empty() {
            return;
        }
        // Mengetik beruntun menjadi satu langkah undo per kata.
        let typing = input.graphemes(true).nth(1).is_none() && !input.contains(char::is_whitespace);
        let merge = typing && self.last_edit == LastEdit::Typing && selection.is_empty();
        if !merge {
            self.remember();
        }
        self.last_edit = if typing {
            LastEdit::Typing
        } else {
            LastEdit::Other
        };
        let end = selection.start + input.len();
        self.text.replace_range(selection, &input);
        self.place(end, Selection::Collapse);
    }

    /// Menghapus seleksi, atau dari kursor ke arah `motion`.
    pub fn delete(&mut self, motion: Motion) {
        let mut range = self.selection();
        if range.is_empty() {
            let target = self.target(motion);
            range = self.caret.min(target)..self.caret.max(target);
        }
        if range.is_empty() {
            return;
        }
        self.remember();
        self.last_edit = LastEdit::Other;
        let start = range.start;
        self.text.replace_range(range, "");
        self.place(start, Selection::Collapse);
    }

    /// Menggerakkan kursor.
    pub fn move_caret(&mut self, motion: Motion, selection: Selection) {
        let range = self.selection();
        let target = match (motion, selection) {
            // Tanpa Shift, panah kiri/kanan pertama hanya melepas seleksi ke tepinya.
            (Motion::Left, Selection::Collapse) if !range.is_empty() => range.start,
            (Motion::Right, Selection::Collapse) if !range.is_empty() => range.end,
            _ => self.target(motion),
        };
        self.last_edit = LastEdit::Other;
        self.place(target, selection);
    }

    /// Menaruh kursor di indeks byte tertentu, misalnya hasil klik mouse.
    pub fn set_caret(&mut self, index: usize, selection: Selection) {
        self.last_edit = LastEdit::Other;
        self.place(index, selection);
    }

    /// Menyeleksi seluruh teks.
    pub fn select_all(&mut self) {
        self.last_edit = LastEdit::Other;
        self.anchor = 0;
        self.caret = self.text.len();
    }

    /// Menyeleksi kata di posisi tertentu (klik dua kali).
    pub fn select_word_at(&mut self, index: usize) {
        let index = self.snap(index);
        let word = self
            .text
            .split_word_bound_indices()
            .map(|(start, word)| start..start + word.len())
            .find(|word| word.contains(&index) || word.end == self.text.len());
        if let Some(word) = word {
            self.last_edit = LastEdit::Other;
            self.anchor = word.start;
            self.caret = word.end;
        }
    }

    /// Apakah ada ketikan yang bisa dibatalkan.
    #[must_use]
    pub const fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Apakah ada ketikan yang bisa diulang.
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Membatalkan perubahan terakhir.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        let current = self.restore(previous);
        self.redo.push(current);
        true
    }

    /// Mengulang perubahan yang dibatalkan.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = self.restore(next);
        self.undo.push(current);
        true
    }

    fn restore(&mut self, snapshot: Snapshot) -> Snapshot {
        let text = std::mem::replace(&mut self.text, snapshot.text);
        let current = Snapshot {
            text,
            caret: self.caret,
        };
        self.last_edit = LastEdit::Other;
        self.place(snapshot.caret, Selection::Collapse);
        current
    }

    fn remember(&mut self) {
        if self.undo.len() == MAX_HISTORY {
            self.undo.remove(0);
        }
        self.undo.push(Snapshot {
            text: self.text.clone(),
            caret: self.caret,
        });
        self.redo.clear();
    }

    fn place(&mut self, index: usize, selection: Selection) {
        self.caret = self.snap(index);
        if selection == Selection::Collapse {
            self.anchor = self.caret;
        }
    }

    /// Menggeser indeks mundur ke batas grapheme terdekat.
    fn snap(&self, index: usize) -> usize {
        if index >= self.text.len() {
            return self.text.len();
        }
        self.text
            .grapheme_indices(true)
            .map(|(start, _)| start)
            .take_while(|start| *start <= index)
            .last()
            .unwrap_or(0)
    }

    fn target(&self, motion: Motion) -> usize {
        let (text, caret) = (self.text.as_str(), self.caret);
        let mut cursor = GraphemeCursor::new(caret, text.len(), true);
        match motion {
            Motion::Left => cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0),
            Motion::Right => cursor
                .next_boundary(text, 0)
                .ok()
                .flatten()
                .unwrap_or(text.len()),
            Motion::WordLeft => text[..caret]
                .split_word_bound_indices()
                .rev()
                .find(|(_, word)| !word.trim().is_empty())
                .map_or(0, |(start, _)| start),
            Motion::WordRight => text[caret..]
                .split_word_bound_indices()
                .skip(1)
                .find(|(_, word)| !word.trim().is_empty())
                .map_or(text.len(), |(start, _)| caret + start),
            Motion::LineStart => text[..caret].rfind('\n').map_or(0, |i| i + 1),
            Motion::LineEnd => text[caret..].find('\n').map_or(text.len(), |i| caret + i),
            Motion::Start => 0,
            Motion::End => text.len(),
        }
    }
}

/// Menyeragamkan baris baru, membuang karakter kontrol, dan memotong di `max_bytes`.
fn sanitize(input: &str, max_bytes: usize) -> String {
    let mut out = String::new();
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        let c = match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                '\n'
            }
            '\t' => ' ',
            '\n' => '\n',
            c if c.is_control() => continue,
            c => c,
        };
        if out.len() + c.len_utf8() > max_bytes {
            break;
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> TextBuffer {
        let mut buffer = TextBuffer::new("");
        for c in text.chars() {
            buffer.insert(&c.to_string());
        }
        buffer
    }

    #[test]
    fn emoji_and_combining_marks_are_one_character() {
        let mut buffer = TextBuffer::new("a👨‍👩‍👧e\u{301}");
        buffer.delete(Motion::Left);
        assert_eq!(buffer.text(), "a👨‍👩‍👧");
        buffer.delete(Motion::Left);
        assert_eq!(buffer.text(), "a");
    }

    #[test]
    fn caret_never_lands_inside_a_character() {
        let mut buffer = TextBuffer::new("é👍x");
        for index in 0..20 {
            buffer.set_caret(index, Selection::Collapse);
            assert!(buffer.text().is_char_boundary(buffer.caret()));
        }
    }

    #[test]
    fn insert_replaces_selection() {
        let mut buffer = TextBuffer::new("halo dunia");
        buffer.move_caret(Motion::WordLeft, Selection::Extend);
        assert_eq!(buffer.selected_text(), Some("dunia"));
        buffer.insert("semua");
        assert_eq!(buffer.text(), "halo semua");
        assert_eq!(buffer.selected_text(), None);
    }

    #[test]
    fn arrow_collapses_selection_to_its_edge() {
        let mut buffer = TextBuffer::new("abc");
        buffer.select_all();
        buffer.move_caret(Motion::Left, Selection::Collapse);
        assert_eq!(buffer.caret(), 0);
        buffer.select_all();
        buffer.move_caret(Motion::Right, Selection::Collapse);
        assert_eq!(buffer.caret(), 3);
    }

    #[test]
    fn word_motion_skips_spaces() {
        let mut buffer = TextBuffer::new("satu  dua");
        buffer.move_caret(Motion::WordLeft, Selection::Collapse);
        assert_eq!(buffer.caret(), 6);
        buffer.move_caret(Motion::WordLeft, Selection::Collapse);
        assert_eq!(buffer.caret(), 0);
        buffer.move_caret(Motion::WordRight, Selection::Collapse);
        assert_eq!(buffer.caret(), 6);
        buffer.move_caret(Motion::WordRight, Selection::Collapse);
        assert_eq!(buffer.caret(), 9);
    }

    #[test]
    fn home_and_end_stay_on_the_current_line() {
        let mut buffer = TextBuffer::new("satu\ndua\ntiga");
        buffer.set_caret(6, Selection::Collapse);
        buffer.move_caret(Motion::LineStart, Selection::Collapse);
        assert_eq!(buffer.caret(), 5);
        buffer.move_caret(Motion::LineEnd, Selection::Collapse);
        assert_eq!(buffer.caret(), 8);
    }

    #[test]
    fn pasted_text_is_cleaned_and_limited() {
        let mut buffer = TextBuffer::new("");
        buffer.insert("a\r\nb\rc\u{0}\u{7}\td");
        assert_eq!(buffer.text(), "a\nb\nc d");
        buffer.insert(&"é".repeat(MAX_BYTES));
        assert!(buffer.text().len() <= MAX_BYTES);
        let full = buffer.text().len();
        buffer.insert("éé");
        assert_eq!(buffer.text().len(), full);
    }

    #[test]
    fn typing_is_undone_word_by_word() {
        let mut buffer = typed("halo dunia");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "halo ");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "halo");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "");
        assert!(!buffer.undo());
        while buffer.redo() {}
        assert_eq!(buffer.text(), "halo dunia");
    }

    #[test]
    fn new_edit_clears_redo() {
        let mut buffer = typed("ab");
        buffer.undo();
        buffer.insert("z");
        assert!(!buffer.redo());
    }

    #[test]
    fn double_click_selects_the_word() {
        let mut buffer = TextBuffer::new("halo dunia");
        buffer.select_word_at(6);
        assert_eq!(buffer.selected_text(), Some("dunia"));
        buffer.select_word_at(0);
        assert_eq!(buffer.selected_text(), Some("halo"));
    }
}
