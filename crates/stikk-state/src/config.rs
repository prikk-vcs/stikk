//! The user-authored configuration file (design `stikk-04` MOD-03, external design CF-02).
//!
//! One human-editable, line-oriented file: `key = value`, `#` comments, blank lines. The parser is
//! deliberately forgiving (data model LC-1): an unknown key is preserved and reported, never dropped
//! (INV-4), so a user's newer key survives an older stikk; an unparsable line is warned about and
//! skipped, never a launch blocker. Honesty controls are **not** configurable (external design
//! CF-02/HO-5): this type exposes no field that could turn off derived-marking, the loss boundary,
//! `Unverifiable`, or the fidelity of a refusal — those are not settings.

pub mod remember;

use std::collections::BTreeMap;

pub use remember::{Setting, remember, remember_in};

/// The UI theme (external design GU-07; **RFC 059 decision 1**). `System` asks the terminal which way
/// round it is; the explicit choices win, and send no query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Ask the terminal whether its background is light or dark, and use `Plain` when it does not
    /// answer. Also where `NO_COLOR` applies (RFC 059 decision 9).
    #[default]
    System,
    /// Force the light palette.
    Light,
    /// Force the dark palette.
    Dark,
    /// stikk paints its own pair: black on white, or white on black, over the whole frame — 21 : 1
    /// whatever the terminal's own scheme is (RFC 059 decision 8).
    HighContrast,
    /// No colour of stikk's own: every role is the terminal's own text colour, and no background is
    /// painted (RFC 059 decision 7).
    Plain,
}

/// The UI locale (requirement NFR-I01). prikk's own diagnostics stay English regardless (NFR-I03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    /// English.
    #[default]
    En,
    /// Japanese.
    Ja,
    /// Norwegian Bokmål.
    Nb,
}

/// **The desktop app's zoom** (RFC 069 rule 5; RFC 070 Handoff B §2 and §3).
///
/// Four steps, and 200 % is deliberately not one of them: rule 5 asks for text that grows without
/// the layout breaking, and the matrix measures 100 % and 150 % as its two ends.
///
/// **Both front ends know this key**, which is why it is here and not in the desktop app: a key
/// only one of them knew would raise *"unknown key, preserved"* in the other, and a warning on a
/// terminal launch about a window's setting is a warning nobody can act on. **The terminal ignores
/// the value**; it has no zoom, and a font size is its emulator's business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Zoom {
    /// No magnification: the window's own logical pixels.
    #[default]
    Hundred,
    /// 115 %.
    OneFifteen,
    /// 130 %.
    OneThirty,
    /// 150 %, the largest step and the top of the H matrix.
    OneFifty,
}

impl Zoom {
    /// Every step, smallest first — the order the zoom keys walk.
    pub const EVERY: &'static [Self] = &[
        Self::Hundred,
        Self::OneFifteen,
        Self::OneThirty,
        Self::OneFifty,
    ];

    /// This step as a percentage, which is how the file spells it.
    #[must_use]
    pub fn percent(self) -> u16 {
        match self {
            Self::Hundred => 100,
            Self::OneFifteen => 115,
            Self::OneThirty => 130,
            Self::OneFifty => 150,
        }
    }

    /// The step a percentage names, or `None` for a number that is not one of the four.
    #[must_use]
    pub fn from_percent(percent: u16) -> Option<Self> {
        Self::EVERY
            .iter()
            .copied()
            .find(|step| step.percent() == percent)
    }

    /// The next step up, or `None` at the top — so a caller can say *"that is as large as it
    /// goes"* rather than silently doing nothing (rule 9).
    #[must_use]
    pub fn larger(self) -> Option<Self> {
        let at = Self::EVERY.iter().position(|step| *step == self)?;
        Self::EVERY.get(at + 1).copied()
    }

    /// The next step down, or `None` at the bottom.
    #[must_use]
    pub fn smaller(self) -> Option<Self> {
        let at = Self::EVERY.iter().position(|step| *step == self)?;
        Self::EVERY.get(at.checked_sub(1)?).copied()
    }
}

/// Confirmation strictness (external design CF-03). May only *tighten* over the requirement's tiers
/// (FR-121), never loosen below them — so there is no "off" value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Confirmation {
    /// The requirement's default tiering.
    #[default]
    Default,
    /// Every mutating operation uses the strictest (typed) confirmation.
    Strict,
}

/// The parsed configuration plus any warnings raised while reading it.
#[derive(Debug, Clone, Default)]
pub struct Config {
    /// The chosen theme.
    pub theme: Theme,
    /// The chosen locale.
    pub locale: Locale,
    /// **The desktop app's zoom** (§3). The terminal reads it and ignores it, so that neither front
    /// end warns about the other's setting.
    pub zoom: Zoom,
    /// Whether advanced view depth is on by default (external design TU-12/GU-09, NFR-U03).
    pub advanced_mode: bool,
    /// Confirmation strictness.
    pub confirmation: Confirmation,
    /// Keys stikk did not recognize, preserved verbatim so a rewrite keeps them (INV-4).
    pub unknown: BTreeMap<String, String>,
    /// Human-readable warnings raised while parsing (unknown keys, unparsable lines). Shown as a
    /// non-blocking notice on launch (external design OP-01).
    pub warnings: Vec<String>,
}

impl Config {
    /// Parse configuration text. Never fails: an unreadable line becomes a warning and is skipped,
    /// and the result always at least equals [`Config::default`] with the recognized keys applied.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut config = Self::default();
        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                config.warnings.push(format!(
                    "line {}: ignored, expected `key = value`: {line:?}",
                    index + 1
                ));
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            config.apply(key, value, index + 1);
        }
        config
    }

    fn apply(&mut self, key: &str, value: &str, line: usize) {
        match key {
            "theme" => match value {
                "system" => self.theme = Theme::System,
                "light" => self.theme = Theme::Light,
                "dark" => self.theme = Theme::Dark,
                // RFC 059 decision 1. Hyphenated, as the accessibility flag `high-contrast` already
                // is in CF-03 -- not `high_contrast`, which no other value in this file uses.
                "high-contrast" => self.theme = Theme::HighContrast,
                "plain" => self.theme = Theme::Plain,
                other => self.warnings.push(format!(
                    "line {line}: unknown theme {other:?}, keeping default"
                )),
            },
            "zoom" => match value.parse::<u16>().ok().and_then(Zoom::from_percent) {
                Some(zoom) => self.zoom = zoom,
                None => self.warnings.push(format!(
                    "line {line}: zoom expects one of {}, got {value:?}",
                    Zoom::EVERY
                        .iter()
                        .map(|z| z.percent().to_string())
                        .collect::<Vec<_>>()
                        .join("/")
                )),
            },
            "locale" => match value {
                "en" => self.locale = Locale::En,
                "ja" => self.locale = Locale::Ja,
                "nb" => self.locale = Locale::Nb,
                other => self.warnings.push(format!(
                    "line {line}: unknown locale {other:?}, keeping default"
                )),
            },
            "advanced_mode" => match parse_bool(value) {
                Some(b) => self.advanced_mode = b,
                None => self.warnings.push(format!(
                    "line {line}: advanced_mode expects true/false, got {value:?}"
                )),
            },
            "confirmation" => match value {
                "default" => self.confirmation = Confirmation::Default,
                "strict" => self.confirmation = Confirmation::Strict,
                other => self.warnings.push(format!(
                    "line {line}: confirmation expects default/strict, got {other:?}"
                )),
            },
            other => {
                // Unknown key: preserve it verbatim and note it. A future stikk may know it, and an
                // older stikk must not silently delete a user's newer setting (INV-4).
                self.unknown.insert(other.to_string(), value.to_string());
                self.warnings
                    .push(format!("line {line}: unknown key {other:?}, preserved"));
            }
        }
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" | "yes" | "1" | "on" => Some(true),
        "false" | "no" | "0" | "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
