//! S-UI-002: what can be checked about the design without looking at it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use afe_lock_ui::base::{button_looks, hex};
use afe_lock_ui::catalogue::{Kind, State};
use afe_lock_ui::design::*;

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn test_t_gui_001_only_base_uses_the_component_library() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    let library = [
        "gpui_kit::component",
        "gpui_kit::base",
        "gpui_component",
        "component::",
    ];
    let uses = |path: &PathBuf| {
        let text = fs::read_to_string(path).unwrap();
        library.iter().any(|name| text.contains(name))
    };
    let (base, others): (Vec<_>, Vec<_>) = files
        .into_iter()
        .partition(|p| p.starts_with(src.join("base")));
    assert!(base.iter().any(uses), "the base layer wraps the library");
    for path in others {
        assert!(
            !uses(&path),
            "{} imports the component library",
            path.display()
        );
    }
}

#[test]
fn test_t_gui_002_every_component_and_state_is_listed() {
    let names = |base: bool| {
        Kind::ALL
            .iter()
            .filter(|k| k.is_base() == base)
            .map(|k| k.name())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(true),
        [
            "Button",
            "IconButton",
            "Switch",
            "Checkbox",
            "Segmented",
            "Input",
            "Dropdown",
            "Dialog",
            "Tooltip",
            "Toast",
            "ProgressRing",
            "Tile",
            "TitleBar"
        ]
    );
    assert_eq!(
        names(false),
        [
            "SideBar",
            "BottomBar",
            "PageHeader",
            "Section",
            "Card",
            "Row",
            "EmptyState",
            "PaletteSwatch",
            "Steps",
            "ActionBox",
            "AppPicker",
            "IntervalEditor",
            "UnlockEditor",
            "FocusTimer",
            "BlockScreen",
            "LockWarning",
            "IconPicker",
            "RunningCard",
            "IdleRow",
            "TimeLine",
            "GroupRow",
            "ProfileRow",
            "RuleRow",
            "FocusCard",
            "Version",
            "SyncBar"
        ]
    );
    for kind in Kind::ALL {
        let states = kind.states();
        assert_eq!(states.first(), Some(&State::Rest), "{}", kind.name());
        assert!(
            states
                .iter()
                .enumerate()
                .all(|(i, s)| !states[..i].contains(s))
        );
    }
}

#[test]
fn test_t_gui_003_every_palette_has_its_light_and_dark() {
    let keys: std::collections::BTreeSet<_> = PALETTES.iter().map(|p| p.key).collect();
    assert_eq!(keys.len(), PALETTES.len(), "no theme twice");
    for palette in &PALETTES {
        for (mode, expected) in [(Mode::Light, palette.light), (Mode::Dark, palette.dark)] {
            let look = Look {
                palette: palette.key,
                mode,
            };
            assert_eq!(colors(look, false), expected);
            assert_eq!(colors(look, true), expected);
        }
    }
}

#[test]
fn test_t_gui_004_system_mode_follows_the_device() {
    let look = Look {
        palette: "lagoon",
        mode: Mode::System,
    };
    let lagoon = PALETTES.iter().find(|p| p.key == "lagoon").unwrap();
    assert_eq!(colors(look, true), lagoon.dark);
    assert_eq!(colors(look, false), lagoon.light);
}

#[test]
fn test_t_gui_005_text_and_marks_are_readable() {
    let mut weak = Vec::new();
    for palette in &PALETTES {
        for (side, c) in [("light", palette.light), ("dark", palette.dark)] {
            let text = [
                ("text/background", c.text, c.background),
                ("text/surface", c.text, c.surface),
                ("text/raised", c.text, c.raised),
                ("text/soft", c.text, c.accent_soft),
                ("muted/background", c.muted, c.background),
                ("muted/surface", c.muted, c.surface),
                ("on_accent/accent", c.on_accent, c.accent),
                ("danger/surface", c.danger, c.surface),
            ];
            let marks = [
                ("accent/background", c.accent, c.background),
                ("accent/surface", c.accent, c.surface),
                ("success/surface", c.success, c.surface),
                ("warning/surface", c.warning, c.surface),
            ];
            for (pairs, least) in [(&text[..], 4.5), (&marks[..], 3.0)] {
                for &(name, a, b) in pairs {
                    if contrast(a, b) < least {
                        weak.push(format!(
                            "{} {side} {name} {:.2}",
                            palette.key,
                            contrast(a, b)
                        ));
                    }
                }
            }
        }
    }
    assert!(weak.is_empty(), "{weak:#?}");
}

#[test]
fn test_t_gui_006_controls_take_focus_and_a_finger() {
    for kind in [
        Kind::Button,
        Kind::IconButton,
        Kind::Switch,
        Kind::Checkbox,
        Kind::Segmented,
        Kind::Input,
        Kind::Dropdown,
    ] {
        assert!(kind.states().contains(&State::Focus), "{}", kind.name());
    }
    assert!(control_height(true) >= 44.0);
    assert!(control_height(false) >= 32.0);
}

#[test]
fn test_t_gui_007_width_picks_the_navigation() {
    for (width, expected) in [
        (1200.0, Tier::Desktop),
        (1000.0, Tier::Desktop),
        (999.0, Tier::Tablet),
        (560.0, Tier::Tablet),
        (559.0, Tier::Mobile),
    ] {
        assert_eq!(tier(width), expected, "{width}");
    }
}

#[test]
fn test_t_gui_008_every_tone_has_a_word_beside_its_colour() {
    assert!(Tone::ALL.len() >= 3);
    for (i, tone) in Tone::ALL.iter().enumerate() {
        assert!(!tone.word().is_empty());
        assert!(
            Tone::ALL[..i]
                .iter()
                .all(|other| other.word() != tone.word())
        );
        let _ = tone.icon();
    }
}

#[test]
fn test_t_gui_032_all_20_themes_keep_the_extra_colours_readable() {
    assert_eq!(PALETTES.len(), 20);
    let mut weak = Vec::new();
    for palette in &PALETTES {
        for (dark, c) in [(false, palette.light), (true, palette.dark)] {
            for hue in Hue::ALL {
                let ratio = contrast(hue.color(dark), c.surface);
                if ratio < 3.0 {
                    weak.push(format!("{} dark={dark} {hue:?} {ratio:.2}", palette.key));
                }
            }
        }
    }
    assert!(weak.is_empty(), "{weak:#?}");
}

#[test]
fn test_t_gui_039_back_and_cancel_are_filled() {
    for palette in &PALETTES {
        for c in [palette.light, palette.dark] {
            let rest = button_looks(WAY_BACK, c).rest;
            assert!(rest.bg.a == 1., "{}", palette.key);
        }
    }
}

#[test]
fn test_t_gui_044_each_item_button_has_its_own_readable_colour() {
    let kinds = [ButtonKind::Edit, ButtonKind::Go, ButtonKind::Danger];
    for palette in &PALETTES {
        for c in [palette.light, palette.dark] {
            for (kind, colour) in kinds.into_iter().zip([c.info, c.success, c.danger]) {
                let case = format!("{} {kind:?}", palette.key);
                assert!(button_looks(kind, c).rest.text == hex(colour), "{case}");
                assert!(contrast(colour, c.surface) >= 4.5, "{case}");
            }
            assert!(c.info != c.success && c.info != c.danger && c.success != c.danger);
        }
    }
}

#[test]
fn test_t_gui_040_motion_is_short_and_stops_when_asked() {
    for motion in Motion::ALL {
        assert_eq!(motion.time(true), Duration::ZERO, "{motion:?}");
        let time = motion.time(false);
        assert!(!time.is_zero(), "{motion:?}");
        assert!(time <= Duration::from_millis(250), "{motion:?}");
    }
}

#[test]
fn test_t_gui_041_a_ring_moves_between_two_seconds() {
    let second = Duration::from_secs(1);
    let at = |millis| glide(0.5, 0.4, Duration::from_millis(millis), second);
    assert!((at(0) - 0.5).abs() < 1e-6);
    assert!((at(500) - 0.45).abs() < 1e-6);
    assert!((at(1000) - 0.4).abs() < 1e-6);
    assert!((at(5000) - 0.4).abs() < 1e-6);
}

#[test]
fn test_t_gui_103_a_wait_fills_its_button_between_two_seconds() {
    // 150 of 300 seconds were told; half a second later, half a second is gone.
    let part = countdown(0.5, 150, Duration::from_millis(149_500));
    assert!((part - 0.5 * 149.5 / 150.).abs() < 1e-6, "{part}");
    assert!(countdown(0.5, 150, Duration::ZERO) == 0.);
    assert!((countdown(0.5, 150, Duration::from_secs(150)) - 0.5).abs() < 1e-6);
}

#[test]
fn test_t_gui_033_hover_stands_out_and_disabled_is_grey() {
    for palette in &PALETTES {
        for c in [palette.light, palette.dark] {
            for kind in ButtonKind::ALL {
                let looks = button_looks(kind, c);
                let case = format!("{} {kind:?}", palette.key);
                // Never fainter than at rest, and the accent only gets brighter.
                assert!(looks.hover.bg.a >= looks.rest.bg.a, "{case}");
                if kind == ButtonKind::Primary {
                    assert!(looks.hover.bg.l >= looks.rest.bg.l, "{case}");
                    assert!(looks.glow.is_some(), "{case} lifts");
                }
                assert!(looks.hover.bg != looks.rest.bg, "{case}");
                if kind == ButtonKind::Quiet {
                    assert!(looks.disabled.bg.a == 0., "{case}");
                } else {
                    assert!(looks.disabled.bg == hex(c.raised), "{case}");
                    assert!(looks.disabled.text == hex(c.muted), "{case}");
                }
            }
        }
    }
}
