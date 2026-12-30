//! The ready-made Focus and the kinds of apps they lock (S-UI-005).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::{App, Devices, Group, Id, Mode, OnOpen, Session};

/// What an app is mostly used for, when a ready-made Focus locks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AppKind {
    Social,
    Games,
    Video,
    Shopping,
    Messaging,
    News,
}

impl AppKind {
    /// The name of the group made for it, and its icon.
    fn group(self) -> (&'static str, &'static str) {
        match self {
            AppKind::Social => ("Social", "users"),
            AppKind::Games => ("Games", "gamepad-2"),
            AppKind::Video => ("Video", "tv"),
            AppKind::Shopping => ("Shopping", "shopping-bag"),
            AppKind::Messaging => ("Messaging", "message-circle"),
            AppKind::News => ("News", "newspaper"),
        }
    }

    /// The id of that group: the same on every device, so it is made once.
    pub fn group_id(self) -> Id {
        format!("ready-{}", self.group().0.to_lowercase())
    }
}

/// Well-known apps, by a part of their id or a word of their name.
const KNOWN: [(AppKind, &str); 6] = [
    // Messaging first: Messenger's id also says Facebook.
    (
        AppKind::Messaging,
        "whatsapp telegram signal securesms messenger orca viber wechat slack",
    ),
    (
        AppKind::Social,
        "facebook instagram snapchat tiktok musically twitter reddit discord discordapp threads \
         bluesky blueskyweb mastodon pinterest tumblr linkedin bereal",
    ),
    (
        AppKind::Video,
        "youtube netflix twitch avod primevideo disney disneyplus hulu crunchyroll vimeo \
         freetube dailymotion mycanal molotov stremio",
    ),
    (
        AppKind::Games,
        "steam heroic heroicgameslauncher lutris minecraft roblox epicgames retroarch \
         prismlauncher",
    ),
    (
        AppKind::Shopping,
        "mshop shopping ebay vinted aliexpress aliexpresshd temu einnovation shein zzkko \
         leboncoin etsy zalando cdiscount",
    ),
    (
        AppKind::News,
        "news magazines flipboard lemonde inoreader feedly",
    ),
];

/// The kind of a well-known app; `None` for the others.
pub fn kind_of(id: &str, name: &str) -> Option<AppKind> {
    let (id, name) = (id.to_lowercase(), name.to_lowercase());
    let parts = || id.split(['.', '-', '_']).chain(name.split_whitespace());
    let kind = KNOWN.iter().find_map(|(kind, known)| {
        let known = |part| known.split_whitespace().any(|k| k == part);
        parts().any(known).then_some(*kind)
    });
    // Music players are not video, whoever makes them.
    kind.filter(|&k| k != AppKind::Video || !parts().any(|part| part == "music"))
}

/// A Focus offered before anything is set up.
pub struct Ready {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub mode: Mode,
    pub kinds: &'static [AppKind],
}

const fn pomodoro(work: u32, short_break: u32, long_break: u32) -> Mode {
    Mode::Pomodoro {
        work,
        short_break,
        long_break,
        rounds: 4,
    }
}

pub const READY: [Ready; 3] = [
    Ready {
        id: "ready-work",
        name: "Pomodoro Work",
        icon: "pomodoro-work",
        mode: pomodoro(25, 5, 15),
        kinds: &[
            AppKind::Social,
            AppKind::Games,
            AppKind::Video,
            AppKind::Shopping,
        ],
    },
    Ready {
        id: "ready-study",
        name: "Pomodoro Study",
        icon: "pomodoro-study",
        mode: pomodoro(50, 10, 20),
        kinds: &[
            AppKind::Social,
            AppKind::Games,
            AppKind::Video,
            AppKind::Messaging,
        ],
    },
    Ready {
        id: "ready-wind-down",
        name: "Wind down",
        icon: "wind-down",
        mode: Mode::Stopwatch,
        kinds: &[
            AppKind::Social,
            AppKind::Games,
            AppKind::Video,
            AppKind::News,
        ],
    },
];

impl Ready {
    /// A group for each of its kinds that `apps` has some of.
    pub fn groups(&self, apps: &[(App, AppKind)]) -> Vec<Group> {
        let group = |&kind: &AppKind| {
            let (name, icon) = kind.group();
            let of_kind = apps.iter().filter(|(_, k)| *k == kind);
            let apps: BTreeSet<App> = of_kind.map(|(app, _)| app.clone()).collect();
            (!apps.is_empty()).then(|| Group {
                id: kind.group_id(),
                name: name.into(),
                icon: icon.into(),
                apps,
            })
        };
        self.kinds.iter().filter_map(group).collect()
    }

    /// Itself as a saved Focus locking `groups`, stopped freely.
    pub fn session(&self, groups: BTreeSet<Id>, devices: Devices) -> Session {
        Session {
            id: self.id.into(),
            name: self.name.into(),
            icon: self.icon.into(),
            mode: self.mode,
            groups,
            stop: None,
            devices,
            on_open: OnOpen::Close,
        }
    }
}
