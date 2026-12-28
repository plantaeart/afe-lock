//! The design as data: palettes, contrast, layout widths and tones. Nothing is drawn here.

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
    side(c, 0x00b3_261e, 0x002a_7561, 0x008f_5f0a)
}

const fn dark(c: [u32; 9]) -> Colors {
    side(c, 0x00ff_8a80, 0x006f_d3b4, 0x00e8_b04a)
}

const fn side(c: [u32; 9], danger: u32, success: u32, warning: u32) -> Colors {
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
        danger,
        success,
        warning,
    }
}

/// The palettes of AFE help me, copied from AFE. The first is the default.
#[rustfmt::skip]
pub const PALETTES: [Palette; 6] = [
    Palette {
        key: "afe", name: "AFE",
        light: light([0xf5efe3, 0xfbf8f0, 0xe9dfca, 0xcfc2a5, 0x181512, 0x5b5346, 0xd9391f, 0xffffff, 0xf9d9cf]),
        dark: dark([0x1a1714, 0x24201b, 0x322c25, 0x6b604f, 0xd9cfbd, 0xa89d88, 0xff7058, 0x1a1714, 0x3d2620]),
    },
    Palette {
        key: "rosewood", name: "Rosewood",
        light: light([0xf9f0ed, 0xfcf8f6, 0xf3e3dd, 0xe0c4ba, 0x1a1423, 0x6e4a5a, 0x9c4452, 0xffffff, 0xf3dcd8]),
        dark: dark([0x1a1423, 0x241a30, 0x372549, 0x4a3560, 0xeacdc2, 0xb79fa0, 0xc9707c, 0x1a1423, 0x3a2237]),
    },
    Palette {
        key: "neo", name: "Neo Violet",
        light: light([0xf6f5fb, 0xffffff, 0xe8e6f5, 0xcdc9e6, 0x12102a, 0x55527a, 0x6d3ff0, 0xffffff, 0xe4dcfd]),
        dark: dark([0x09090f, 0x12121c, 0x1c1c2c, 0x2e2e47, 0xececf8, 0x9a9ab8, 0x9b7bff, 0x09090f, 0x20193d]),
    },
    Palette {
        key: "ink", name: "Ink",
        light: light([0xffffff, 0xffffff, 0xebebeb, 0x595959, 0x000000, 0x333333, 0x0033cc, 0xffffff, 0xdde5ff]),
        dark: dark([0x000000, 0x0a0a0a, 0x1f1f1f, 0xa6a6a6, 0xffffff, 0xd9d9d9, 0x66d9ff, 0x000000, 0x002b3d]),
    },
    Palette {
        key: "lagoon", name: "Lagoon",
        light: light([0xeef5f9, 0xf7fbfd, 0xdcebf3, 0xb5d0de, 0x0f2230, 0x3f5f73, 0x1d6fa5, 0xffffff, 0xd6e8f4]),
        dark: dark([0x0d1a24, 0x13242f, 0x1b3342, 0x2f4d60, 0xd4e6f0, 0x93b0c2, 0x5aa9dc, 0x0d1a24, 0x16344a]),
    },
    Palette {
        key: "forest", name: "Deep Forest",
        light: light([0xf1f3ea, 0xfafbf5, 0xe0e5d2, 0xbcc6a4, 0x14241a, 0x4d6050, 0x1f6b3a, 0xffffff, 0xd3e8d4]),
        dark: dark([0x0f1f17, 0x173023, 0x214232, 0x35604a, 0xeaf1dc, 0x9fb59f, 0xf5b83d, 0x0f1f17, 0x3a3216]),
    },
];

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
            Tone::Locked => "Locked",
            Tone::Open => "Open",
            Tone::Warning => "Warning",
            Tone::Error => "Error",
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

    pub fn color(self, c: Colors) -> u32 {
        match self {
            Tone::Locked => c.accent,
            Tone::Open => c.success,
            Tone::Warning => c.warning,
            Tone::Error => c.danger,
        }
    }
}
