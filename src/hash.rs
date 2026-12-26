//! FNV-1a 64-bit hashing, implemented from scratch (std only).
//!
//! Used for duplicate detection and backup-manifest checksums. Files are
//! hashed by streaming fixed-size chunks, so even a multi-gigabyte video
//! lecture is never loaded into memory at once.
//!
//! بصمة FNV-1a ‏64-بت مكتوبة من الصفر، تُستخدم لكشف التكرار
//! وللتحقق من النسخ الاحتياطية، مع قراءة الملفات على دفعات.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// FNV-1a 64-bit offset basis.
pub const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a 64-bit prime.
pub const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Streaming FNV-1a hasher: feed it chunks with [`Fnv1a::update`],
/// then read the result with [`Fnv1a::finish`] or [`Fnv1a::hex`].
#[derive(Debug, Clone)]
pub struct Fnv1a {
    state: u64,
    bytes_hashed: u64,
}

impl Default for Fnv1a {
    fn default() -> Self {
        Self::new()
    }
}

impl Fnv1a {
    /// Create a fresh hasher seeded with the FNV offset basis.
    pub fn new() -> Self {
        Fnv1a {
            state: FNV_OFFSET_BASIS,
            bytes_hashed: 0,
        }
    }

    /// Absorb one chunk of bytes. FNV-1a XORs each byte into the low
    /// bits of the state, then multiplies by the FNV prime.
    pub fn update(&mut self, data: &[u8]) {
        for &byte in data {
            self.state ^= byte as u64;
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
        self.bytes_hashed += data.len() as u64;
    }

    /// The current 64-bit hash value.
    pub fn finish(&self) -> u64 {
        self.state
    }

    /// The hash as a fixed-width 16-character lowercase hex string,
    /// which is how it is stored in manifests and duplicate reports.
    pub fn hex(&self) -> String {
        format!("{:016x}", self.state)
    }

    /// How many bytes have been fed into this hasher so far.
    pub fn bytes_hashed(&self) -> u64 {
        self.bytes_hashed
    }
}

/// Hash an in-memory byte slice in one call.
pub fn hash_bytes(data: &[u8]) -> u64 {
    let mut hasher = Fnv1a::new();
    hasher.update(data);
    hasher.finish()
}

/// Hash a byte slice and return the hex form.
pub fn hash_bytes_hex(data: &[u8]) -> String {
    let mut hasher = Fnv1a::new();
    hasher.update(data);
    hasher.hex()
}

/// Stream a whole file through a fresh hasher (64 KiB chunks).
fn hash_file_hasher(path: &Path) -> io::Result<Fnv1a> {
    let mut file = File::open(path)?;
    let expected_len = file.metadata().map(|m| m.len()).ok();
    let mut hasher = Fnv1a::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    // If the file changed size while we were reading it, the checksum
    // would describe a file that never existed; fail loudly instead.
    if let Some(expected) = expected_len {
        if hasher.bytes_hashed() != expected {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "file changed size while hashing: {} ({} -> {} bytes)",
                    path.display(),
                    expected,
                    hasher.bytes_hashed()
                ),
            ));
        }
    }
    Ok(hasher)
}

/// Hash a file by streaming it in 64 KiB chunks.
///
/// بصمة ملف كامل بقراءته على دفعات، دون تحميله كله في الذاكرة.
pub fn hash_file(path: &Path) -> io::Result<u64> {
    Ok(hash_file_hasher(path)?.finish())
}

/// Hash a file and return the hex form (see [`hash_file`]).
pub fn hash_file_hex(path: &Path) -> io::Result<String> {
    Ok(hash_file_hasher(path)?.hex())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn empty_input_is_offset_basis() {
        assert_eq!(hash_bytes(b""), FNV_OFFSET_BASIS);
        assert_eq!(hash_bytes_hex(b""), "cbf29ce484222325");
    }

    #[test]
    fn known_fnv1a_vectors() {
        // Published FNV-1a 64-bit test vectors.
        assert_eq!(hash_bytes_hex(b"a"), "af63dc4c8601ec8c");
        assert_eq!(hash_bytes_hex(b"foobar"), "85944171f73967e8");
    }

    #[test]
    fn streaming_matches_one_shot() {
        let data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        let mut hasher = Fnv1a::new();
        for chunk in data.chunks(777) {
            hasher.update(chunk);
        }
        assert_eq!(hasher.finish(), hash_bytes(&data));
        assert_eq!(hasher.bytes_hashed(), data.len() as u64);
    }

    #[test]
    fn different_content_different_hash() {
        assert_ne!(hash_bytes(b"lecture one"), hash_bytes(b"lecture two"));
        assert_ne!(hash_bytes("محاضرة".as_bytes()), hash_bytes("محاضره".as_bytes()));
        // A single flipped byte must change the checksum.
        let mut a = vec![7u8; 4096];
        let before = hash_bytes(&a);
        a[2048] = 8;
        assert_ne!(before, hash_bytes(&a));
    }

    #[test]
    fn hash_file_matches_hash_bytes() {
        let dir = std::env::temp_dir().join(format!(
            "lecture-organizer-hash-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample.bin");
        let payload: Vec<u8> = (0..200_000u32).map(|i| (i % 256) as u8).collect();
        {
            let mut f = File::create(&path).unwrap();
            f.write_all(&payload).unwrap();
        }
        assert_eq!(hash_file(&path).unwrap(), hash_bytes(&payload));
        assert_eq!(hash_file_hex(&path).unwrap(), hash_bytes_hex(&payload));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hex_is_always_sixteen_chars() {
        for sample in [&b""[..], b"x", b"hello world", "سلام".as_bytes()] {
            assert_eq!(hash_bytes_hex(sample).len(), 16);
        }
    }
}
