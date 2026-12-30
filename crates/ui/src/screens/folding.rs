//! What has just left a list stays on screen for the time it takes to fold away.

use std::time::{Duration, Instant};

use afe_lock_core::Id;
use gpui_kit::SharedString;

use crate::complex::AppFace;

/// A profile as a card or a row shows it, apart from what can be done with it.
#[derive(Clone, Default)]
pub(super) struct Shown {
    pub profile: Id,
    pub name: SharedString,
    pub icon: SharedString,
    pub about: SharedString,
    /// Its state while it runs, and whether it is open.
    pub state: Option<(&'static str, bool)>,
    /// What is left, in words, and from 1 down to 0.
    pub left: Option<(SharedString, f32)>,
    pub apps: Vec<AppFace>,
    /// The one profile running: its ring.
    pub ring: bool,
}

/// One entry to draw.
pub(super) struct Item {
    pub key: String,
    pub shown: Shown,
    /// Just come.
    pub coming: bool,
    /// No longer in the list, and folding away.
    pub leaving: bool,
}

/// A list as it was last drawn, to tell what came and what left.
#[derive(Default)]
pub(super) struct Folding {
    drawn: bool,
    seen: Vec<(String, Shown)>,
    gone: Vec<(String, usize, Shown, Instant)>,
}

impl Folding {
    /// `now`, with what left less than `keep` ago at the place it had. Nothing comes the
    /// first time a list is drawn.
    pub fn merge(&mut self, now: Vec<(String, Shown)>, keep: Duration) -> Vec<Item> {
        let at = Instant::now();
        let listed = |key: &String| now.iter().any(|(k, _)| k == key);
        for (index, (key, shown)) in self.seen.iter().enumerate() {
            if !listed(key) {
                self.gone.push((key.clone(), index, shown.clone(), at));
            }
        }
        self.gone
            .retain(|(key, _, _, since)| at.duration_since(*since) < keep && !listed(key));
        let drawn = std::mem::replace(&mut self.drawn, true);
        let mut items: Vec<Item> = now
            .iter()
            .map(|(key, shown)| Item {
                key: key.clone(),
                shown: shown.clone(),
                coming: drawn && !self.seen.iter().any(|(k, _)| k == key),
                leaving: false,
            })
            .collect();
        for (key, index, shown, _) in &self.gone {
            let index = (*index).min(items.len());
            items.insert(
                index,
                Item {
                    key: key.clone(),
                    shown: shown.clone(),
                    coming: false,
                    leaving: true,
                },
            );
        }
        self.seen = now;
        items
    }
}
