//! Every word the app says, in each language: `crates/core/locales/<code>.yml` (S-UI-006).
//! A new language is its file, its line in [`LANGUAGES`] and its flag in Settings.

use std::borrow::Cow;
use std::fmt::Display;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Which language is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    /// The device's, when the app has it; else English.
    #[default]
    System,
    English,
    French,
}

/// Each language: its code, which names its file, and its name in itself.
pub const LANGUAGES: [(Language, &str, &str); 2] = [
    (Language::English, "en", "English"),
    (Language::French, "fr", "Français"),
];

impl Language {
    /// The one saved under this code; an unknown one follows the device.
    pub fn from_code(code: &str) -> Language {
        LANGUAGES
            .iter()
            .find(|l| l.1 == code)
            .map_or(Language::System, |l| l.0)
    }

    /// The code to speak on a device whose language is `device`, such as `fr-FR`.
    pub fn code(self, device: Option<&str>) -> &'static str {
        let chosen = LANGUAGES.iter().find(|l| l.0 == self).or_else(|| {
            let spoken = device?.split(['-', '_', '.']).next()?;
            LANGUAGES.iter().find(|l| spoken.eq_ignore_ascii_case(l.1))
        });
        chosen.map_or("en", |l| l.1)
    }
}

static DEVICE: OnceLock<String> = OnceLock::new();

/// Told once, by the program, what language the device is in.
pub fn set_device(language: String) {
    // Already told: a device does not change under a running program.
    let _ = DEVICE.set(language);
}

/// Speaks the chosen language from here on, in every window of this program.
pub fn speak(chosen: Language) {
    rust_i18n::set_locale(chosen.code(DEVICE.get().map(String::as_str)));
}

/// The words built into the program, in the language spoken, else in English.
fn said(key: &str) -> Option<Cow<'static, str>> {
    // What `rust_i18n::t!` calls, which would tie the words to the key's lifetime.
    crate::_rust_i18n_try_translate(&rust_i18n::locale(), key)
}

/// The words of a key, or the key itself when there are none. Call it through [`crate::tr!`].
pub fn tr(key: &'static str) -> &'static str {
    match said(key) {
        Some(Cow::Borrowed(words)) => words,
        _ => key,
    }
}

/// The words of a key with its `%{name}` gaps filled.
pub fn fill(key: &str, gaps: &[(&str, &dyn Display)]) -> String {
    let mut said = said(key).map_or_else(|| key.to_owned(), Cow::into_owned);
    for (name, value) in gaps {
        said = said.replace(&format!("%{{{name}}}"), &value.to_string());
    }
    said
}

/// The short name of a day: `Mon`, `lun.`.
pub fn day(day: chrono::Weekday) -> &'static str {
    const KEYS: [&str; 7] = [
        "day.mon", "day.tue", "day.wed", "day.thu", "day.fri", "day.sat", "day.sun",
    ];
    tr(KEYS[day.num_days_from_monday() as usize])
}

/// The letter of each day, Monday first.
pub fn day_letters() -> [&'static str; 7] {
    [
        "day_letter.mon",
        "day_letter.tue",
        "day_letter.wed",
        "day_letter.thu",
        "day_letter.fri",
        "day_letter.sat",
        "day_letter.sun",
    ]
    .map(tr)
}

/// `<key>.one` or `<key>.other`, with `%{n}` filled. French says none as it says one.
pub fn plural(key: &str, n: u64) -> String {
    let one = n == 1 || (n == 0 && &*rust_i18n::locale() == "fr");
    let form = if one { "one" } else { "other" };
    fill(&format!("{key}.{form}"), &[("n", &n)])
}

/// `tr!("common.save")`, or with gaps: `tr!(key, name = profile.name)`.
#[macro_export]
macro_rules! tr {
    ($key:expr) => {
        $crate::words::tr($key)
    };
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::words::fill($key, &[$((stringify!($name), &$value as &dyn ::std::fmt::Display)),+])
    };
}
