//! Whether a newer release of afe-lock exists (S-UI-005).

/// Where the releases are published.
pub const RELEASES: &str = "https://github.com/plantaeart/afe-lock/releases";

/// The version that a release page's address names, when it is newer than `current`.
pub fn newer(address: &str, current: &str) -> Option<String> {
    let number = |version: &str| {
        let parts = version.split('.').map(str::parse);
        let parts: Vec<u32> = parts.collect::<Result<_, _>>().ok()?;
        <[u32; 3]>::try_from(parts).ok()
    };
    let found = address.trim().rsplit_once("/releases/tag/v")?.1;
    (number(found)? > number(current)?).then(|| found.to_owned())
}
