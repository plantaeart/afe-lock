//! Whether a newer release of afe-lock exists, and what shows about it (S-UI-005).

/// Where the releases are published.
pub const RELEASES: &str = "https://github.com/plantaeart/afe-lock/releases";

/// What is known about a newer release, and how far installing it has got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    /// Being asked.
    Checking,
    /// Nothing newer is out.
    Latest,
    /// This version is out.
    Out(String),
    /// This version is being downloaded and installed.
    Busy(String),
    /// This version is installed: the app has to start again.
    Done(String),
    /// What went wrong, in a sentence.
    Failed(String),
}

impl Update {
    /// The newer version that is not in use yet.
    pub fn version(&self) -> Option<&str> {
        match self {
            Update::Out(version) | Update::Busy(version) | Update::Done(version) => Some(version),
            _ => None,
        }
    }

    /// What the header offers to do about it.
    pub fn action(&self) -> Option<&'static str> {
        match self {
            Update::Out(_) => Some(crate::tr!("view.update")),
            Update::Busy(_) => Some(crate::tr!("view.updating")),
            Update::Done(_) => Some(crate::tr!("view.restart")),
            _ => None,
        }
    }

    /// Whether asking again makes sense now.
    pub fn may_check(now: Option<&Update>) -> bool {
        !matches!(
            now,
            Some(Update::Checking | Update::Busy(_) | Update::Done(_))
        )
    }

    /// What shows while it is asked: a release already found stays.
    pub fn checking(before: Option<Update>) -> Option<Update> {
        before
            .filter(|update| update.version().is_some())
            .or(Some(Update::Checking))
    }

    /// What shows once the answer is in: a later check never hides what was found.
    pub fn checked(before: Option<Update>, found: Result<Option<String>, String>) -> Update {
        match (before, found) {
            (Some(kept @ (Update::Busy(_) | Update::Done(_))), _) => kept,
            (_, Ok(Some(version))) => Update::Out(version),
            (Some(kept @ Update::Out(_)), _) => kept,
            (_, Ok(None)) => Update::Latest,
            (_, Err(why)) => Update::Failed(crate::tr!("error.check_failed", why = why)),
        }
    }
}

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
