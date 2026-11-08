//! In-memory AirDrop `/Ask` offer + compressed `odc` CPIO builder (`Gzip` / `DVZip`).

use flate2::Compression;
use owly_airdrop::proto::archive::compress::{Compressor, Encoder};
use owly_airdrop::proto::archive::cpio::{Entry, MODE_DIR, MODE_FILE, odc_header, odc_trailer};
use owly_airdrop::proto::messages::{AskFile, Offer};
use owly_airdrop::proto::sender::uti;

/// Builds an in-memory AirDrop [`Offer`] and compressed `odc` CPIO archive payload.
///
/// Each tuple is `(file_name, bytes)`. No temporary files or filesystem calls are performed.
pub fn build_in_memory_upload(
    files: &[(String, Vec<u8>)],
    compressor: Compressor,
) -> Result<(Offer, Vec<u8>), String> {
    if files.is_empty() {
        return Err("at least one file is required".into());
    }
    let mut items = Vec::with_capacity(files.len());
    let mut raw = odc_header(&Entry {
        name: ".".into(),
        mode: MODE_DIR | 0o755,
        size: 0,
        nlink: 1,
        ino: 1,
        uid: 501,
        gid: 20,
        mtime: 0,
    });

    for (idx, (name, data)) in files.iter().enumerate() {
        let base = name
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty() && *s != "." && *s != "..")
            .ok_or_else(|| format!("invalid file name {name:?}"))?;
        let ino = u32::try_from(idx + 2).unwrap_or(u32::MAX);
        raw.extend_from_slice(&odc_header(&Entry {
            name: base.into(),
            mode: MODE_FILE | 0o644,
            size: data.len() as u64,
            nlink: 1,
            ino,
            uid: 501,
            gid: 20,
            mtime: 0,
        }));
        raw.extend_from_slice(data);
        items.push(AskFile {
            name: base.into(),
            file_type: uti(base, false).into(),
            size: Some(data.len() as u64),
            bom_path: format!("./{base}"),
            is_directory: false,
        });
    }
    raw.extend_from_slice(&odc_trailer());

    let mut enc = Encoder::new(compressor, Compression::fast());
    let mut compressed = enc.write(&raw);
    compressed.extend_from_slice(&enc.finish());
    Ok((Offer::Files(items), compressed))
}
