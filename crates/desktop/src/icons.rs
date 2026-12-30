//! App icons that paired devices give each other: each sent once, and known by the digest
//! of its bytes (S-SYNC-002). What arrives is checked here, and its name is never the
//! sender's to choose.

use std::fs;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// Larger files are neither sent nor taken: an icon is far smaller.
const LARGEST: u64 = 256 << 10;
/// Icons are added to a message until they reach this: small, so the count of those
/// arrived moves often, and a slow relay carries the reply before the call is given up.
pub(crate) const PER_MESSAGE: usize = 64 << 10;

/// One icon on its way.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Icon {
    pub digest: String,
    /// Its bytes, in base64.
    data: String,
}

/// The kinds of picture the screens draw.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    let text = bytes.iter().find(|b| !b.is_ascii_whitespace());
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else {
        (text == Some(&b'<')).then_some("svg")
    }
}

fn digest_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The bytes of a file that may be sent as an icon.
fn read(path: &Path) -> Option<Vec<u8>> {
    let small = fs::metadata(path).ok()?.len() <= LARGEST;
    let bytes = small.then(|| fs::read(path).ok())??;
    kind(&bytes).map(|_| bytes)
}

/// The digest of the icon at `path`; `None` when it is not one to send.
pub(crate) fn digest(path: &Path) -> Option<String> {
    read(path).map(|bytes| digest_of(&bytes))
}

pub(crate) fn pack(digest: &str, path: &Path) -> Option<Icon> {
    Some(Icon {
        digest: digest.into(),
        data: STANDARD.encode(read(path)?),
    })
}

impl Icon {
    pub fn size(&self) -> usize {
        self.data.len()
    }
}

/// Where the icon of this digest is kept in `folder`, if it is.
pub(crate) fn kept(folder: &Path, digest: &str) -> Option<PathBuf> {
    // A digest from elsewhere is never made into a path unless it is one.
    let plain = digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit());
    plain.then_some(())?;
    ["png", "svg"]
        .into_iter()
        .map(|kind| folder.join(format!("{digest}.{kind}")))
        .find(|path| path.exists())
}

/// Keeps an icon that is what it says it is.
pub(crate) fn keep(folder: &Path, icon: &Icon) {
    if icon.data.len() as u64 > LARGEST * 4 / 3 + 4 {
        return;
    }
    let Ok(bytes) = STANDARD.decode(&icon.data) else {
        return;
    };
    let Some(kind) = kind(&bytes) else { return };
    if bytes.len() as u64 > LARGEST || digest_of(&bytes) != icon.digest {
        return;
    }
    // One that cannot be written is asked for again.
    let _ = fs::create_dir_all(folder);
    let _ = fs::write(folder.join(format!("{}.{kind}", icon.digest)), bytes);
}
