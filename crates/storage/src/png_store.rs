use std::io::Write;
use std::path::Path;

use snipzy_core::bitmap::Bitmap;
use snipzy_core::ports::{ImageStore, StoreError};

use crate::atomic::write_atomic;

/// Menyimpan gambar sebagai PNG.
#[derive(Debug, Clone, Copy, Default)]
pub struct PngStore;

impl ImageStore for PngStore {
    fn save_png(&self, path: &Path, image: &Bitmap) -> Result<(), StoreError> {
        write_atomic(path, |out| encode(out, image))
    }
}

fn encode(out: &mut dyn Write, image: &Bitmap) -> std::io::Result<()> {
    let size = image.size();
    let mut encoder = png::Encoder::new(out, size.width, size.height);
    // Screenshot selalu opaque, jadi kanal alpha tidak perlu disimpan.
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    let mut stream = writer.stream_writer()?;
    let mut line = Vec::with_capacity(size.width as usize * 3);
    for row in image.rows() {
        line.clear();
        line.extend(
            row.as_chunks::<4>()
                .0
                .iter()
                .flat_map(|bgra| [bgra[2], bgra[1], bgra[0]]),
        );
        stream.write_all(&line)?;
    }
    stream.finish()?;
    writer.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipzy_core::geometry::Size;

    #[test]
    fn saved_file_decodes_to_the_same_pixels() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hasil ✓.png");
        let image = Bitmap::new(
            Size::new(2, 2),
            (0..16).map(|i| i * 10).collect::<Vec<u8>>(),
        )
        .unwrap();
        PngStore.save_png(&path, &image).unwrap();

        let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
        let mut reader = png::Decoder::new(file).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (2, 2));
        assert_eq!(pixels, [20, 10, 0, 60, 50, 40, 100, 90, 80, 140, 130, 120]);
    }

    #[test]
    fn saving_over_an_existing_file_replaces_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.png");
        std::fs::write(&path, "bukan png").unwrap();
        let image = Bitmap::new(Size::new(1, 1), vec![1, 2, 3, 255]).unwrap();
        PngStore.save_png(&path, &image).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(b"\x89PNG"));
    }
}
