use std::io::{BufWriter, ErrorKind, Write};
use std::path::Path;

use snipzy_core::ports::StoreError;

/// Menulis lewat file sementara di folder yang sama lalu rename, sehingga file
/// tujuan tidak pernah terlihat setengah jadi.
pub fn write_atomic(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> std::io::Result<()>,
) -> Result<(), StoreError> {
    let run = || {
        let dir = path
            .parent()
            .ok_or_else(|| std::io::Error::from(ErrorKind::InvalidInput))?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        let mut writer = BufWriter::new(&mut file);
        write(&mut writer)?;
        writer.flush()?;
        drop(writer);
        file.as_file().sync_all()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    };
    run().map_err(classify)
}

fn classify(error: std::io::Error) -> StoreError {
    match error.kind() {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            StoreError::PermissionDenied(error)
        }
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => StoreError::DiskFull(error),
        _ => StoreError::Other(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_write_keeps_the_old_file_and_leaves_no_debris() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, "lama").unwrap();
        let result = write_atomic(&path, |out| {
            out.write_all(b"baru")?;
            Err(ErrorKind::StorageFull.into())
        });
        assert!(matches!(result, Err(StoreError::DiskFull(_))));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "lama");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn missing_folder_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tidak-ada").join("a.txt");
        assert!(matches!(
            write_atomic(&path, |_| Ok(())),
            Err(StoreError::Other(_))
        ));
    }
}
