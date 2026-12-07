//! Offline VPIC preparation, independent of any desktop toolkit.
//! Call on an owned I/O worker, with trusted resource and app-data paths.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use xz2::{read::XzDecoder, stream::Stream};

const EXPECTED_BYTES: u64 = 1_453_146_112;
const XZ_DECODER_MEMORY_LIMIT_BYTES: u64 = 128 * 1024 * 1024;
const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";
const MAX_QUARANTINE_NAMES: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpicPreparation {
    AlreadyPresent,
    Installed,
}

/// Never overwrite or delete an existing file. An invalid existing database
/// (for example one truncated by the legacy non-atomic installer) and a
/// staging file left by an interrupted installation are moved aside to a
/// unique `.invalid-N` name and preserved, then installation is retried once.
/// Size and signature checks are not a full integrity audit.
pub fn prepare_vpic_database(archive: &Path, destination: &Path) -> io::Result<VpicPreparation> {
    prepare_database(archive, destination, EXPECTED_BYTES)
}

fn validate(file: &mut File, expected: u64) -> io::Result<()> {
    if file.metadata()?.len() != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unexpected VPIC database size",
        ));
    }
    let mut header = [0; 16];
    file.read_exact(&mut header)?;
    if &header != SQLITE_HEADER {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid SQLite file signature",
        ));
    }
    Ok(())
}

// The staging filename is reserved with create_new, never truncated. The
// destination directory must be controlled by the application/user.
struct StagingFile(PathBuf);

/// Moves `path` to the first free `<path>.invalid-N` without clobbering:
/// a hard link to a new name, then removal of the original name.
fn quarantine(path: &Path) -> io::Result<PathBuf> {
    for index in 1..=MAX_QUARANTINE_NAMES {
        let mut name = path.as_os_str().to_os_string();
        name.push(format!(".invalid-{index}"));
        let target = PathBuf::from(name);
        match fs::hard_link(path, &target) {
            Ok(()) => {
                fs::remove_file(path)?;
                return Ok(target);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Too many preserved invalid VPIC files; remove old ones to retry",
    ))
}

fn staging_path(destination: &Path) -> PathBuf {
    let mut name = destination.as_os_str().to_os_string();
    name.push(".installing");
    PathBuf::from(name)
}

impl Drop for StagingFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn prepare_database(
    archive: &Path,
    destination: &Path,
    expected: u64,
) -> io::Result<VpicPreparation> {
    prepare_database_with_memory_limit(
        archive,
        destination,
        expected,
        XZ_DECODER_MEMORY_LIMIT_BYTES,
    )
}

fn prepare_database_with_memory_limit(
    archive: &Path,
    destination: &Path,
    expected: u64,
    decoder_memory_limit: u64,
) -> io::Result<VpicPreparation> {
    match fs::symlink_metadata(destination) {
        Ok(metadata) if metadata.is_file() => {
            match validate(&mut File::open(destination)?, expected) {
                Ok(()) => return Ok(VpicPreparation::AlreadyPresent),
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
                    ) =>
                {
                    quarantine(destination)?;
                }
                Err(error) => return Err(error),
            }
        }
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "VPIC destination is not a regular file",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let limit = expected
        .checked_add(1)
        .ok_or_else(|| io::Error::other("Invalid VPIC size limit"))?;
    let input = File::open(archive)?;
    let staging_path = staging_path(destination);
    let open_staging = || {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging_path)
    };
    let mut output = match open_staging() {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            // Left by an interrupted installation: preserve it and retry once.
            // Installation runs on one owned worker per application instance.
            if !fs::symlink_metadata(&staging_path)?.is_file() {
                return Err(error);
            }
            quarantine(&staging_path)?;
            open_staging()?
        }
        result => result?,
    };
    let staging = StagingFile(staging_path);

    let stream = Stream::new_stream_decoder(decoder_memory_limit, 0).map_err(io::Error::other)?;
    let decoder = XzDecoder::new_stream(input, stream);
    let count = io::copy(&mut decoder.take(limit), &mut output)?;
    if count != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unexpected decompressed VPIC size",
        ));
    }
    output.flush()?;
    output.sync_all()?;
    drop(output);
    validate(&mut File::open(&staging.0)?, expected)?;

    // Same-directory hard link publishes the validated file without clobbering
    // a destination created by another process. Unsupported filesystems fail
    // safely; no rename-over-existing fallback.
    fs::hard_link(&staging.0, destination)?;
    Ok(VpicPreparation::Installed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use xz2::write::XzEncoder;

    static NEXT: AtomicU64 = AtomicU64::new(0);

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "obdium-vpic-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn archive(&self, bytes: &[u8]) -> PathBuf {
            let path = self.0.join("fixture.xz");
            let mut encoder = XzEncoder::new(File::create(&path).unwrap(), 1);
            encoder.write_all(bytes).unwrap();
            encoder.finish().unwrap();
            path
        }

        fn destination(&self) -> PathBuf {
            self.0.join("vpic.sqlite")
        }

        fn staging(&self) -> PathBuf {
            self.0.join("vpic.sqlite.installing")
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture_bytes() -> Vec<u8> {
        let mut bytes = SQLITE_HEADER.to_vec();
        bytes.extend([0; 16]);
        bytes
    }

    #[test]
    fn validated_fixture_is_published_once_and_reused_without_archive() {
        let fixture = Fixture::new();
        let bytes = fixture_bytes();
        let archive = fixture.archive(&bytes);
        let destination = fixture.destination();
        assert_eq!(
            prepare_database(&archive, &destination, 32).unwrap(),
            VpicPreparation::Installed
        );
        assert_eq!(fs::read(&destination).unwrap(), bytes);
        assert!(!fixture.staging().exists());
        fs::remove_file(&archive).unwrap();
        assert_eq!(
            prepare_database(&archive, &destination, 32).unwrap(),
            VpicPreparation::AlreadyPresent
        );
    }

    #[test]
    fn invalid_existing_database_is_preserved_aside_and_reinstalled() {
        let fixture = Fixture::new();
        let bytes = fixture_bytes();
        let archive = fixture.archive(&bytes);
        let destination = fixture.destination();
        // e.g. truncated by the legacy non-atomic installer
        fs::write(&destination, b"existing data").unwrap();
        assert_eq!(
            prepare_database(&archive, &destination, 32).unwrap(),
            VpicPreparation::Installed
        );
        assert_eq!(fs::read(&destination).unwrap(), bytes);
        assert_eq!(
            fs::read(fixture.0.join("vpic.sqlite.invalid-1")).unwrap(),
            b"existing data"
        );
        assert!(!fixture.staging().exists());
    }

    #[test]
    fn quarantine_never_overwrites_previous_preserved_files() {
        let fixture = Fixture::new();
        let bytes = fixture_bytes();
        let archive = fixture.archive(&bytes);
        let destination = fixture.destination();
        fs::write(fixture.0.join("vpic.sqlite.invalid-1"), b"older").unwrap();
        fs::write(&destination, b"newer").unwrap();
        assert!(prepare_database(&archive, &destination, 32).is_ok());
        assert_eq!(
            fs::read(fixture.0.join("vpic.sqlite.invalid-1")).unwrap(),
            b"older"
        );
        assert_eq!(
            fs::read(fixture.0.join("vpic.sqlite.invalid-2")).unwrap(),
            b"newer"
        );
        assert_eq!(fs::read(&destination).unwrap(), bytes);
    }

    #[test]
    fn invalid_archive_never_removes_existing_database_without_preserving_it() {
        let fixture = Fixture::new();
        let archive = fixture.0.join("broken.xz");
        fs::write(&archive, b"not an xz stream").unwrap();
        let destination = fixture.destination();
        fs::write(&destination, b"existing data").unwrap();
        assert!(prepare_database(&archive, &destination, 32).is_err());
        assert!(!destination.exists());
        assert_eq!(
            fs::read(fixture.0.join("vpic.sqlite.invalid-1")).unwrap(),
            b"existing data"
        );
        assert!(!fixture.staging().exists());
    }

    #[test]
    fn wrong_size_or_header_never_publishes() {
        for bytes in [vec![0; 32], fixture_bytes()[..20].to_vec(), vec![0; 64]] {
            let fixture = Fixture::new();
            let archive = fixture.archive(&bytes);
            assert!(prepare_database(&archive, &fixture.destination(), 32).is_err());
            assert!(!fixture.destination().exists());
            assert!(!fixture.staging().exists());
        }
    }

    #[test]
    fn invalid_archive_does_not_leave_partial_database() {
        let fixture = Fixture::new();
        let archive = fixture.0.join("broken.xz");
        fs::write(&archive, b"not an xz stream").unwrap();
        assert!(prepare_database(&archive, &fixture.destination(), 32).is_err());
        assert!(!fixture.destination().exists());
        assert!(!fixture.staging().exists());
    }

    #[test]
    fn decoder_memory_limit_rejects_archive_before_publication() {
        let fixture = Fixture::new();
        let archive = fixture.archive(&fixture_bytes());
        let destination = fixture.destination();

        assert!(prepare_database_with_memory_limit(&archive, &destination, 32, 1).is_err());
        assert!(!destination.exists());
        assert!(!fixture.staging().exists());
    }

    #[test]
    fn interrupted_staging_file_is_preserved_aside_and_installation_recovers() {
        let fixture = Fixture::new();
        let bytes = fixture_bytes();
        let archive = fixture.archive(&bytes);
        fs::write(fixture.staging(), b"interrupted").unwrap();
        assert_eq!(
            prepare_database(&archive, &fixture.destination(), 32).unwrap(),
            VpicPreparation::Installed
        );
        assert_eq!(fs::read(fixture.destination()).unwrap(), bytes);
        assert_eq!(
            fs::read(fixture.0.join("vpic.sqlite.installing.invalid-1")).unwrap(),
            b"interrupted"
        );
        assert!(!fixture.staging().exists());
    }

    #[test]
    fn non_file_staging_or_destination_is_refused() {
        let fixture = Fixture::new();
        let archive = fixture.archive(&fixture_bytes());
        fs::create_dir(fixture.staging()).unwrap();
        assert!(prepare_database(&archive, &fixture.destination(), 32).is_err());
        assert!(fixture.staging().is_dir());
        assert!(!fixture.destination().exists());
        fs::remove_dir(fixture.staging()).unwrap();
        fs::create_dir(fixture.destination()).unwrap();
        assert!(prepare_database(&archive, &fixture.destination(), 32).is_err());
        assert!(fixture.destination().is_dir());
    }
}
