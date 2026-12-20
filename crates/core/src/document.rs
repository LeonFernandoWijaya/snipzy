//! Hasil screenshot beserta anotasinya, dengan undo/redo.

use std::sync::Arc;

use crate::bitmap::Bitmap;
use crate::geometry::{to_f32, to_i32};
use crate::mark::Mark;
use crate::ports::TextBlock;
use crate::style::FontSize;

const MAX_HISTORY: usize = 200;

/// Identitas anotasi, unik di dalam satu dokumen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnnotationId(u32);

/// Satu anotasi di dalam dokumen.
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    /// Identitas.
    pub id: AnnotationId,
    /// Isinya.
    pub mark: Mark,
}

/// Daftar anotasi. Tiap anotasi dibagi pakai antar langkah undo, sehingga satu langkah
/// hanya menyalin pointer, bukan seluruh coretan.
pub type Annotations = Vec<Arc<Annotation>>;

/// Dokumen yang sedang dibuka di preview.
#[derive(Debug, Clone)]
pub struct Document {
    image: Arc<Bitmap>,
    annotations: Annotations,
    clean: Annotations,
    undo: Vec<Annotations>,
    redo: Vec<Annotations>,
    next_id: u32,
}

impl Document {
    /// Dokumen baru tanpa anotasi.
    #[must_use]
    pub fn new(image: Arc<Bitmap>) -> Self {
        Self {
            image,
            annotations: Vec::new(),
            clean: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            next_id: 0,
        }
    }

    /// Screenshot asli.
    #[must_use]
    pub const fn image(&self) -> &Arc<Bitmap> {
        &self.image
    }

    /// Anotasi dari yang paling belakang.
    #[must_use]
    pub fn annotations(&self) -> &[Arc<Annotation>] {
        &self.annotations
    }

    /// Mencari anotasi.
    #[must_use]
    pub fn get(&self, id: AnnotationId) -> Option<&Mark> {
        self.annotations
            .iter()
            .find(|a| a.id == id)
            .map(|a| &a.mark)
    }

    /// Lebar lipat teks: selebar gambar, sehingga teks tidak pernah terpotong di samping.
    #[must_use]
    pub fn max_text_width(&self) -> f32 {
        to_f32(to_i32(self.image.size().width))
    }

    /// Blok teks siap diukur untuk dokumen ini.
    #[must_use]
    pub fn block<'a>(&self, text: &'a str, size: FontSize) -> TextBlock<'a> {
        TextBlock {
            text,
            size,
            max_width: self.max_text_width(),
        }
    }

    /// Nomor untuk penanda langkah berikutnya: satu lebih besar dari yang terbesar.
    #[must_use]
    pub fn next_step_number(&self) -> u32 {
        self.annotations
            .iter()
            .filter_map(|a| match &a.mark {
                Mark::Step(step) => Some(step.number),
                _ => None,
            })
            .max()
            .map_or(1, |n| n.saturating_add(1))
    }

    /// Menambah anotasi di lapisan paling depan.
    pub fn add(&mut self, mark: Mark) -> AnnotationId {
        self.remember();
        let id = AnnotationId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        self.annotations.push(Arc::new(Annotation { id, mark }));
        id
    }

    /// Mengubah anotasi. Tidak membuat langkah undo jika hasilnya sama.
    pub fn update(&mut self, id: AnnotationId, change: impl FnOnce(&mut Mark)) {
        let Some(index) = self.annotations.iter().position(|a| a.id == id) else {
            return;
        };
        let mut changed = self.annotations[index].mark.clone();
        change(&mut changed);
        if changed != self.annotations[index].mark {
            self.remember();
            self.annotations[index] = Arc::new(Annotation { id, mark: changed });
        }
    }

    /// Menghapus anotasi.
    pub fn remove(&mut self, id: AnnotationId) {
        self.remove_all(&[id]);
    }

    /// Menghapus beberapa anotasi sekaligus sebagai satu langkah undo.
    pub fn remove_all(&mut self, ids: &[AnnotationId]) {
        if self.annotations.iter().any(|a| ids.contains(&a.id)) {
            self.remember();
            self.annotations.retain(|a| !ids.contains(&a.id));
        }
    }

    /// Membatalkan perubahan terakhir.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo
            .push(std::mem::replace(&mut self.annotations, previous));
        true
    }

    /// Mengulang perubahan yang dibatalkan.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo
            .push(std::mem::replace(&mut self.annotations, next));
        true
    }

    /// Apakah ada yang bisa dibatalkan.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Apakah ada yang bisa diulang.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Apakah ada perubahan yang belum disimpan atau disalin.
    #[must_use]
    pub fn is_modified(&self) -> bool {
        !same(&self.annotations, &self.clean)
    }

    /// Menandai isi tertentu sebagai sudah tersimpan.
    ///
    /// Isinya diberikan pemanggil karena penyimpanan berjalan di background dan
    /// user bisa saja sudah mengubah dokumen sebelum selesai.
    pub fn mark_saved(&mut self, saved: &[Arc<Annotation>]) {
        self.clean = saved.to_vec();
    }

    fn remember(&mut self) {
        if self.undo.len() == MAX_HISTORY {
            self.undo.remove(0);
        }
        self.undo.push(self.annotations.clone());
        self.redo.clear();
    }
}

/// Isi kedua daftar sama. Anotasi yang tidak berubah adalah pointer yang sama, sehingga
/// coretan panjang tidak perlu dibandingkan titik demi titik.
fn same(a: &[Arc<Annotation>], b: &[Arc<Annotation>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| Arc::ptr_eq(x, y) || x == y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{PointF, Size};
    use crate::mark::{Step, Text};
    use crate::style::Rgb;

    fn document() -> Document {
        let image = Bitmap::new(Size::new(10, 10), vec![0; 400]).unwrap();
        Document::new(Arc::new(image))
    }

    fn text(content: &str) -> Mark {
        Mark::Text(Text {
            origin: PointF::default(),
            text: content.into(),
            color: Rgb::hex(0),
            size: FontSize::default(),
        })
    }

    fn content(doc: &Document, id: AnnotationId) -> Option<String> {
        match doc.get(id)? {
            Mark::Text(t) => Some(t.text.clone()),
            _ => None,
        }
    }

    fn set_text(value: &'static str) -> impl FnOnce(&mut Mark) {
        move |mark| {
            if let Mark::Text(t) = mark {
                t.text = value.into();
            }
        }
    }

    #[test]
    fn undo_and_redo_walk_through_every_change() {
        let mut doc = document();
        let id = doc.add(text("a"));
        doc.update(id, set_text("b"));
        doc.remove(id);
        assert_eq!(doc.annotations(), []);
        assert!(doc.undo());
        assert_eq!(content(&doc, id).as_deref(), Some("b"));
        assert!(doc.undo());
        assert_eq!(content(&doc, id).as_deref(), Some("a"));
        assert!(doc.undo() && !doc.undo());
        while doc.redo() {}
        assert_eq!(doc.annotations(), []);
    }

    #[test]
    fn unchanged_update_adds_no_history() {
        let mut doc = document();
        let id = doc.add(text("a"));
        doc.undo();
        doc.redo();
        doc.update(id, |_| {});
        assert!(doc.undo());
        assert!(!doc.can_undo());
    }

    #[test]
    fn modified_flag_follows_undo_back_to_saved_state() {
        let mut doc = document();
        assert!(!doc.is_modified());
        doc.add(text("a"));
        assert!(doc.is_modified());
        let saved = doc.annotations().to_vec();
        doc.mark_saved(&saved);
        assert!(!doc.is_modified());
        doc.undo();
        assert!(doc.is_modified());
        doc.redo();
        assert!(!doc.is_modified());
    }

    #[test]
    fn edits_made_while_saving_stay_modified() {
        let mut doc = document();
        let id = doc.add(text("a"));
        let being_saved = doc.annotations().to_vec();
        doc.update(id, set_text("b"));
        doc.mark_saved(&being_saved);
        assert!(doc.is_modified());
    }

    #[test]
    fn ids_are_not_reused_after_undo() {
        let mut doc = document();
        let first = doc.add(text("a"));
        doc.undo();
        let second = doc.add(text("b"));
        assert_ne!(first, second);
    }

    #[test]
    fn removing_several_is_one_undo_step() {
        let mut doc = document();
        let a = doc.add(text("a"));
        let b = doc.add(text("b"));
        let c = doc.add(text("c"));
        doc.remove_all(&[a, c]);
        assert_eq!(doc.annotations().len(), 1);
        assert!(doc.get(b).is_some());
        doc.undo();
        assert_eq!(doc.annotations().len(), 3);
        // Menghapus yang tidak ada tidak membuat langkah undo.
        let before = doc.can_redo();
        doc.remove_all(&[]);
        assert_eq!(doc.can_redo(), before);
    }

    #[test]
    fn step_numbers_continue_after_the_largest() {
        let mut doc = document();
        assert_eq!(doc.next_step_number(), 1);
        let step = |number| {
            Mark::Step(Step {
                center: PointF::default(),
                number,
                color: Rgb::hex(0),
                size: FontSize::default(),
            })
        };
        doc.add(step(1));
        let second = doc.add(step(2));
        doc.add(step(3));
        doc.remove(second);
        assert_eq!(doc.next_step_number(), 4);
        doc.add(step(u32::MAX));
        assert_eq!(doc.next_step_number(), u32::MAX);
    }
}
