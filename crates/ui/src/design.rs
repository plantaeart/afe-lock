//! The design as data: palettes, contrast, layout widths and tones. Nothing is drawn here.

use std::time::Duration;

use afe_lock_core::tr;
use gpui_kit::assets::IconName;

/// One side of a palette, as `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub background: u32,
    pub surface: u32,
    /// Hovered surfaces.
    pub raised: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub on_accent: u32,
    pub accent_soft: u32,
    pub danger: u32,
    pub success: u32,
    pub warning: u32,
    pub info: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub key: &'static str,
    pub name: &'static str,
    pub light: Colors,
    pub dark: Colors,
}

/// The nine colors a palette sets, in the order of [`Colors`]; the state colors are the same in all.
const fn light(c: [u32; 9]) -> Colors {
    side(c, [0x00b3_261e, 0x002a_7561, 0x008f_5f0a, 0x001d_5c9e])
}

const fn dark(c: [u32; 9]) -> Colors {
    side(c, [0x00ff_8a80, 0x006f_d3b4, 0x00e8_b04a, 0x008c_b8ff])
}

/// `state`: danger, success, warning, info.
const fn side(c: [u32; 9], state: [u32; 4]) -> Colors {
    Colors {
        background: c[0],
        surface: c[1],
        raised: c[2],
        border: c[3],
        text: c[4],
        muted: c[5],
        accent: c[6],
        on_accent: c[7],
        accent_soft: c[8],
        danger: state[0],
        success: state[1],
        warning: state[2],
        info: state[3],
    }
}

/// The 20 themes of AFE, copied from AFE. The first is the default.
#[rustfmt::skip]
pub const PALETTES: [Palette; 20] = [
    Palette {
        key: "afe", name: "AFE",
        light: light([0xf5efe3, 0xfbf8f0, 0xe9dfca, 0xcfc2a5, 0x181512, 0x5b5346, 0xd9391f, 0xffffff, 0xf9d9cf]),
        dark: dark([0x1a1714, 0x24201b, 0x322c25, 0x6b604f, 0xd9cfbd, 0xa89d88, 0xff7058, 0x1a1714, 0x3d2620]),
    },
    Palette {
        key: "paper", name: "Paper",
        light: light([0xf5efe3, 0xfbf8f0, 0xe9dfca, 0xcfc2a5, 0x181512, 0x5b5346, 0xd9391f, 0xffffff, 0xf9d9cf]),
        dark: dark([0x1a1714, 0x24201b, 0x322c25, 0x4b4237, 0xf1e9d8, 0xb3a893, 0xff7058, 0x1a1714, 0x3d2620]),
    },
    Palette {
        key: "rosewood", name: "Rosewood",
        light: light([0xf9f0ed, 0xfcf8f6, 0xf3e3dd, 0xe0c4ba, 0x1a1423, 0x6e4a5a, 0x9c4452, 0xffffff, 0xf3dcd8]),
        dark: dark([0x1a1423, 0x241a30, 0x372549, 0x4a3560, 0xeacdc2, 0xb79fa0, 0xc9707c, 0x1a1423, 0x3a2237]),
    },
    Palette {
        key: "spark", name: "Spark",
        light: light([0xfff7c2, 0xfffbe0, 0xf6ea8a, 0xdcc94a, 0x1a1325, 0x5e5430, 0xc4128f, 0xffffff, 0xfbd3ee]),
        dark: dark([0x1b1526, 0x261d34, 0x352a47, 0x4c3e66, 0xfff3b0, 0xc7bd8a, 0xffd93d, 0x1b1526, 0x40361c]),
    },
    Palette {
        key: "tangerine", name: "Tangerine",
        light: light([0xfff6ee, 0xfffbf7, 0xfde6d2, 0xf2c6a0, 0x2a1508, 0x7a4a2a, 0xb4470b, 0xffffff, 0xfde0c8]),
        dark: dark([0x1c120b, 0x261810, 0x3a2416, 0x5a3a24, 0xfbe3d0, 0xd0a888, 0xff9a4d, 0x1c120b, 0x3d2212]),
    },
    Palette {
        key: "carnival", name: "Carnival",
        light: light([0xf7f1e8, 0xfffaf3, 0xece3d4, 0xd4c5ae, 0x1c2438, 0x54607a, 0xc8283a, 0xffffff, 0xf7d9d5]),
        dark: dark([0x1b2338, 0x232d47, 0x2f3b5c, 0x435075, 0xf3ead9, 0xa9b3cc, 0xff5a66, 0x1b2338, 0x3d2a3f]),
    },
    Palette {
        key: "plum", name: "Plum",
        light: light([0xf6eef7, 0xfcf7fd, 0xeadcee, 0xd3bbd9, 0x2a0f33, 0x6b4a75, 0x7b2fc9, 0xffffff, 0xe6d3f7]),
        dark: dark([0x2a0a33, 0x36103f, 0x4a1a57, 0x66307a, 0xf4e4f7, 0xc3a2cf, 0xb982ff, 0x2a0a33, 0x4b2468]),
    },
    Palette {
        key: "neo", name: "Neo Violet",
        light: light([0xf6f5fb, 0xffffff, 0xe8e6f5, 0xcdc9e6, 0x12102a, 0x55527a, 0x6d3ff0, 0xffffff, 0xe4dcfd]),
        dark: dark([0x09090f, 0x12121c, 0x1c1c2c, 0x2e2e47, 0xececf8, 0x9a9ab8, 0x9b7bff, 0x09090f, 0x20193d]),
    },
    Palette {
        key: "electric", name: "Electric",
        light: light([0xeef8f6, 0xf9fffd, 0xd6ede8, 0xaed4cc, 0x06242a, 0x3f6670, 0x007a73, 0xffffff, 0xc9f0ea]),
        dark: dark([0x06151f, 0x0b2230, 0x113246, 0x1d4d66, 0xdff8f1, 0x86b3b8, 0x4af2c8, 0x06151f, 0x0f3a3f]),
    },
    Palette {
        key: "arcade", name: "Arcade",
        light: light([0xf6f3ff, 0xfbf9ff, 0xe9e2ff, 0xcbbdf5, 0x1a1033, 0x54487a, 0x6b2bd9, 0xffffff, 0xe4d9ff]),
        dark: dark([0x0e0a1f, 0x16102e, 0x221a45, 0x3d2f75, 0xece6ff, 0xa99be0, 0xb48cff, 0x0e0a1f, 0x2a1f55]),
    },
    Palette {
        key: "mono", name: "Mono",
        light: light([0xfafafa, 0xffffff, 0xececec, 0xcfcfcf, 0x0a0a0a, 0x555555, 0xe02020, 0xffffff, 0xfbdcdc]),
        dark: dark([0x0a0a0a, 0x151515, 0x222222, 0x3a3a3a, 0xf5f5f5, 0xa3a3a3, 0xff4d4d, 0x0a0a0a, 0x3a1a1a]),
    },
    Palette {
        key: "graphite", name: "Graphite",
        light: light([0xf2f2f3, 0xfafafa, 0xe4e5e7, 0xc8cacd, 0x17181a, 0x55585e, 0x33363b, 0xffffff, 0xe2e3e5]),
        dark: dark([0x141516, 0x1c1d1f, 0x28292c, 0x3f4145, 0xe4e5e7, 0xa0a3a8, 0xd4d7dc, 0x141516, 0x2c2e31]),
    },
    Palette {
        key: "admiral", name: "Admiral",
        light: light([0xf3f5f9, 0xfbfcfe, 0xe4e9f2, 0xc3cddd, 0x0e1a2e, 0x46536b, 0x1f3a68, 0xffffff, 0xdde4f1]),
        dark: dark([0x0b1220, 0x111a2c, 0x1a2640, 0x2e3d5c, 0xdfe6f2, 0x9aa8c0, 0x86a8e6, 0x0b1220, 0x1a2a4a]),
    },
    Palette {
        key: "ink", name: "Ink",
        light: light([0xffffff, 0xffffff, 0xebebeb, 0x595959, 0x000000, 0x333333, 0x0033cc, 0xffffff, 0xdde5ff]),
        dark: dark([0x000000, 0x0a0a0a, 0x1f1f1f, 0xa6a6a6, 0xffffff, 0xd9d9d9, 0x66d9ff, 0x000000, 0x002b3d]),
    },
    Palette {
        key: "cobalt", name: "Cobalt",
        light: light([0xf4f6fb, 0xffffff, 0xe3e8f4, 0xc1cbe3, 0x0e1530, 0x4c5878, 0x1f4de0, 0xffffff, 0xdbe3fb]),
        dark: dark([0x0d1226, 0x141b36, 0x1f2a52, 0x34437a, 0xe8ecfa, 0x9aa6cc, 0x7d9bff, 0x0d1226, 0x232f5e]),
    },
    Palette {
        key: "lagoon", name: "Lagoon",
        light: light([0xeef5f9, 0xf7fbfd, 0xdcebf3, 0xb5d0de, 0x0f2230, 0x3f5f73, 0x1d6fa5, 0xffffff, 0xd6e8f4]),
        dark: dark([0x0d1a24, 0x13242f, 0x1b3342, 0x2f4d60, 0xd4e6f0, 0x93b0c2, 0x5aa9dc, 0x0d1a24, 0x16344a]),
    },
    Palette {
        key: "fern", name: "Fern",
        light: light([0xf0f4ee, 0xf8faf6, 0xe1eadc, 0xbccdb5, 0x14221a, 0x4a6150, 0x2f6b3a, 0xffffff, 0xdcebd9]),
        dark: dark([0x121a14, 0x1a251d, 0x25362a, 0x3a5441, 0xd8e8d6, 0x9bb59f, 0x6fbf7d, 0x121a14, 0x1f3a26]),
    },
    Palette {
        key: "forest", name: "Deep Forest",
        light: light([0xf1f3ea, 0xfafbf5, 0xe0e5d2, 0xbcc6a4, 0x14241a, 0x4d6050, 0x1f6b3a, 0xffffff, 0xd3e8d4]),
        dark: dark([0x0f1f17, 0x173023, 0x214232, 0x35604a, 0xeaf1dc, 0x9fb59f, 0xf5b83d, 0x0f1f17, 0x3a3216]),
    },
    Palette {
        key: "candy", name: "Candy",
        light: light([0xfff3f9, 0xfffafd, 0xfde0ee, 0xf2b8d4, 0x2b0a1c, 0x7a3a5c, 0xb0127a, 0xffffff, 0xfcd9eb]),
        dark: dark([0x1c0a14, 0x26101c, 0x3a1a2c, 0x5c2a46, 0xfde3f0, 0xd79bbb, 0xff85cf, 0x1c0a14, 0x3f1530]),
    },
    Palette {
        key: "candysoft", name: "Candy Soft",
        light: light([0xfdf1f6, 0xfff9fb, 0xf8dde9, 0xeab9d0, 0x3a1730, 0x7a4a68, 0xd6247f, 0xffffff, 0xfbd2e6]),
        dark: dark([0x2a1428, 0x371b35, 0x4a2848, 0x6a3d68, 0xffe9f3, 0xd7a9c6, 0xff8ac4, 0x2a1428, 0x522a4c]),
    },
];

/// AFE's extra colours, for icons and states; readable on every theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hue {
    Blue,
    Cyan,
    Yellow,
    Orange,
    Red,
    Green,
    Purple,
    Pink,
    Teal,
    Lime,
    Amber,
    Indigo,
    Rose,
    Brown,
    Slate,
}

impl Hue {
    pub const ALL: [Hue; 15] = [
        Hue::Blue,
        Hue::Cyan,
        Hue::Yellow,
        Hue::Orange,
        Hue::Red,
        Hue::Green,
        Hue::Purple,
        Hue::Pink,
        Hue::Teal,
        Hue::Lime,
        Hue::Amber,
        Hue::Indigo,
        Hue::Rose,
        Hue::Brown,
        Hue::Slate,
    ];

    pub fn color(self, dark: bool) -> u32 {
        let (light, night) = match self {
            Hue::Blue => (0x1d5fa8, 0x6fb1f0),
            Hue::Cyan => (0x0b6f80, 0x5fd0e0),
            Hue::Yellow => (0x8a6a00, 0xe8c547),
            Hue::Orange => (0xb0480f, 0xf29a5f),
            Hue::Red => (0xb3261e, 0xff8a80),
            Hue::Green => (0x2a7561, 0x6fd3b4),
            Hue::Purple => (0x7a3fb0, 0xc4a0ee),
            Hue::Pink => (0xa8305c, 0xf08fb2),
            Hue::Teal => (0x0f766e, 0x5eead4),
            Hue::Lime => (0x4d7c0f, 0xbef264),
            Hue::Amber => (0x8a5a00, 0xfbbf24),
            Hue::Indigo => (0x4338ca, 0xa5b4fc),
            Hue::Rose => (0xbe123c, 0xfda4af),
            Hue::Brown => (0x7c4a1d, 0xd6a77a),
            Hue::Slate => (0x475569, 0xa8b3c4),
        };
        if dark { night } else { light }
    }
}

/// The glyph and colour of a group or profile icon; `icon` is one of the core's icons.
pub fn glyph(icon: &str) -> (IconName, Hue) {
    match icon {
        "gamepad-2" => (IconName::Gamepad2, Hue::Purple),
        "message-circle" => (IconName::MessageCircle, Hue::Blue),
        "play" => (IconName::Play, Hue::Red),
        "music" => (IconName::Music, Hue::Pink),
        "users" => (IconName::Users, Hue::Cyan),
        "shopping-bag" => (IconName::ShoppingBag, Hue::Orange),
        "newspaper" => (IconName::Newspaper, Hue::Slate),
        "mail" => (IconName::Mail, Hue::Teal),
        "tv" => (IconName::Tv, Hue::Indigo),
        "camera" => (IconName::Camera, Hue::Rose),
        "globe" => (IconName::Globe, Hue::Green),
        "book-open" => (IconName::BookOpen, Hue::Brown),
        "briefcase" => (IconName::Briefcase, Hue::Amber),
        "code" => (IconName::Code, Hue::Lime),
        "dumbbell" => (IconName::Dumbbell, Hue::Orange),
        "moon" => (IconName::Moon, Hue::Indigo),
        "heart" => (IconName::Heart, Hue::Rose),
        "dices" => (IconName::Dices, Hue::Yellow),
        "wallet" => (IconName::Wallet, Hue::Green),
        "headphones" => (IconName::Headphones, Hue::Purple),
        // Drawn ones: the glyph is not shown, the colour tints their card.
        "smartphone" | "plane" => (IconName::Folder, Hue::Blue),
        "film" | "graduation-cap" => (IconName::Folder, Hue::Slate),
        "trophy" | "coffee" => (IconName::Folder, Hue::Amber),
        "football" | "leaf" | "chart" => (IconName::Folder, Hue::Green),
        "rocket" => (IconName::Folder, Hue::Cyan),
        "brain" => (IconName::Folder, Hue::Pink),
        "pizza" | "flame" => (IconName::Folder, Hue::Orange),
        "car" => (IconName::Folder, Hue::Teal),
        "bed" | "palette" => (IconName::Folder, Hue::Purple),
        "sun" | "bell" | "star" => (IconName::Folder, Hue::Yellow),
        "paw" => (IconName::Folder, Hue::Brown),
        "pomodoro-work" => (IconName::Briefcase, Hue::Red),
        "pomodoro-study" => (IconName::BookOpen, Hue::Amber),
        "wind-down" => (IconName::Moon, Hue::Indigo),
        _ => (IconName::Folder, Hue::Slate),
    }
}

/// The kinds of button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonKind {
    #[default]
    Default,
    Primary,
    Secondary,
    Quiet,
    /// Changes an item.
    Edit,
    /// Locks or starts.
    Go,
    Danger,
}

impl ButtonKind {
    pub const ALL: [ButtonKind; 7] = [
        ButtonKind::Default,
        ButtonKind::Primary,
        ButtonKind::Secondary,
        ButtonKind::Quiet,
        ButtonKind::Danger,
        ButtonKind::Edit,
        ButtonKind::Go,
    ];
}

/// The kind of the buttons that go back or cancel: filled, never bare words.
pub const WAY_BACK: ButtonKind = ButtonKind::Secondary;

/// What moves on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// A page or a setup step.
    Page,
    /// A dialog or a message.
    Popup,
    /// A switch, a choice or a picked app.
    Control,
    /// A card or a button rising under the pointer.
    Lift,
}

impl Motion {
    pub const ALL: [Motion; 4] = [Motion::Page, Motion::Popup, Motion::Control, Motion::Lift];

    /// How long it moves; no time at all when the system asks for reduced motion.
    pub fn time(self, reduced: bool) -> Duration {
        if reduced {
            return Duration::ZERO;
        }
        Duration::from_millis(match self {
            Motion::Page => 220,
            Motion::Popup => 180,
            Motion::Control => 160,
            Motion::Lift => 130,
        })
    }
}

/// Where a value going steadily from `from` to `to` in `over` is, `passed` after it left.
pub fn glide(from: f32, to: f32, passed: Duration, over: Duration) -> f32 {
    if passed >= over {
        to
    } else {
        from + (to - from) * (passed.as_secs_f32() / over.as_secs_f32())
    }
}

/// What is left of a wait at this very moment: `part` of it was `left` seconds, and
/// `remaining` of those are still to come.
pub fn countdown(part: f32, left: u64, remaining: Duration) -> f32 {
    (part / left.max(1) as f32 * remaining.as_secs_f32()).clamp(0., 1.)
}

/// Minutes in a few characters, as they can be typed: `45m`, `2h`, `2h45`.
pub fn time_words(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h{m:02}"),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}

/// The palette and mode the user chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub palette: &'static str,
    pub mode: Mode,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            palette: PALETTES[0].key,
            mode: Mode::System,
        }
    }
}

pub fn palette(key: &str) -> &'static Palette {
    PALETTES
        .iter()
        .find(|p| p.key == key)
        .unwrap_or(&PALETTES[0])
}

pub fn is_dark(mode: Mode, system_dark: bool) -> bool {
    match mode {
        Mode::System => system_dark,
        Mode::Light => false,
        Mode::Dark => true,
    }
}

pub fn colors(look: Look, system_dark: bool) -> Colors {
    let palette = palette(look.palette);
    if is_dark(look.mode, system_dark) {
        palette.dark
    } else {
        palette.light
    }
}

/// The WCAG contrast ratio of two colors.
pub fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn luminance(color: u32) -> f32 {
    let [_, r, g, b] = color.to_be_bytes();
    let linear = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// The three layouts: full side bar, icons only, bottom bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Desktop,
    Tablet,
    Mobile,
}

pub fn tier(width: f32) -> Tier {
    match width {
        w if w >= 1000.0 => Tier::Desktop,
        w if w >= 560.0 => Tier::Tablet,
        _ => Tier::Mobile,
    }
}

/// How high a control is, in pixels: at least 44 under a finger.
pub fn control_height(touch: bool) -> f32 {
    if touch { 44.0 } else { 36.0 }
}

/// What a state colour means. Each comes with a word and an icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Locked,
    Open,
    Warning,
    Error,
}

impl Tone {
    pub const ALL: [Tone; 4] = [Tone::Locked, Tone::Open, Tone::Warning, Tone::Error];

    pub fn word(self) -> &'static str {
        match self {
            Tone::Locked => tr!("base.tone_locked"),
            Tone::Open => tr!("base.tone_open"),
            Tone::Warning => tr!("base.tone_warning"),
            Tone::Error => tr!("base.tone_error"),
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Tone::Locked => IconName::Lock,
            Tone::Open => IconName::LockOpen,
            Tone::Warning => IconName::TriangleAlert,
            Tone::Error => IconName::CircleAlert,
        }
    }

    /// The sign of a message of this kind.
    pub fn sign(self) -> IconName {
        match self {
            Tone::Open => IconName::CircleCheck,
            _ => self.icon(),
        }
    }

    pub fn color(self, c: Colors) -> u32 {
        match self {
            Tone::Locked => c.accent,
            Tone::Open => c.success,
            Tone::Warning => c.warning,
            Tone::Error => c.danger,
        }
    }
}
