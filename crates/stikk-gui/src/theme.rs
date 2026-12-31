//! **Which preset draws, and who decided** (RFC 069 rule 3, RFC 070 decision 6).
//!
//! Three facts, in this order of authority:
//! 1. **what the user asked for in stikk's own configuration**, which is remembered because it is
//!    their file (`stikk_state::Config`'s `theme` key, the same key the terminal reads);
//! 2. **what the desktop says** — its light-or-dark scheme **and whether it asks for more
//!    contrast** — through Snora's own `system::appearance_changes()` (RFC 085 decision 2), which
//!    gives the desktop's answer once at the start and again on every change;
//! 3. **`light_aaa`**, when neither answers — *"for many older eyes"* (knotra).
//!
//! **A preset the user chose wins, and the desktop never overrides it** (rule 3). The desktop
//! decides **only what the configuration left open**, which is how all four presets are reachable
//! from a configuration file whose `theme` key has no high-contrast-dark value: `high-contrast`
//! chooses the contrast level, and the desktop's own light-or-dark setting chooses the mode within
//! it. A change of that setting is the user's own choice, made on their own desktop.
//!
//! **And a desktop that asks for more contrast is answered** (RFC 085 decision 2), in the one place
//! the configuration leaves open: a `theme` key that names no contrast level. It can only raise —
//! `high-contrast` in the configuration stays high however the desktop's contrast setting moves,
//! and `light` or `dark` keeps the AAA pair the user asked for. A reader who turned their whole
//! desktop to high contrast has said something about every window on it, and this is the window
//! answering; a reader who wrote a level into stikk's own file has said something about this
//! window, and that still wins.
//!
//! **The desktop is read once.** Snora's page is explicit that an application must not also read
//! `iced::system::theme` for the same purpose: two readers of one setting can disagree for a
//! moment, and the window would then be drawn by whichever spoke last. So the launch read and the
//! change subscription are both `snora::system::appearance_changes()`, and nothing here names
//! iced's own.
//!
//! **No new configuration key.** `theme = light | dark | high-contrast | system | plain` is the
//! key both front ends already read; adding a GUI-only value would be a change to `stikk-state`,
//! which this handoff does not sanction, and a key the terminal would then have to ignore.

use stikk_gui_design::Preset;
use stikk_state::config::Theme as Configured;

/// The preset choice, and where each half of it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// The contrast level the configuration asked for: `Some(true)` is high contrast, `Some(false)`
    /// is the AAA pair, `None` is "the configuration did not say", which means the AAA pair.
    high_contrast: Option<bool>,
    /// The mode the configuration asked for, if it named one.
    configured_dark: Option<bool>,
    /// The mode the desktop last reported, if it has reported one.
    desktop_dark: Option<bool>,
    /// **Whether the desktop last asked for more contrast** (RFC 085 decision 2). `false` until it
    /// has answered, and `false` again when it stops asking: a desktop with no contrast setting,
    /// or one that has it off, is asking for nothing.
    desktop_more_contrast: bool,
}

impl Choice {
    /// **The choice as the user's configuration leaves it**, before the desktop has said anything.
    ///
    /// - `system` — nothing chosen; the desktop decides the mode.
    /// - `light` / `dark` — the mode is chosen, and wins.
    /// - `high-contrast` — the contrast level is chosen and wins; the desktop decides the mode
    ///   within it, because the key has no way to say which high-contrast preset.
    /// - `plain` — the terminal's *"no colour of stikk's own"* (RFC 059 decision 7), which has no
    ///   meaning in a window that must paint a background. Treated as `system`, so a user who set
    ///   it for the terminal gets the desktop's own setting here rather than a surprise.
    #[must_use]
    pub fn from_config(configured: Configured) -> Self {
        let (high_contrast, configured_dark) = match configured {
            Configured::System | Configured::Plain => (None, None),
            Configured::Light => (Some(false), Some(false)),
            Configured::Dark => (Some(false), Some(true)),
            Configured::HighContrast => (Some(true), None),
        };
        Self {
            high_contrast,
            configured_dark,
            desktop_dark: None,
            desktop_more_contrast: false,
        }
    }

    /// **The preset to draw with.**
    ///
    /// Each half takes the configuration's answer where it gave one, and the desktop's where it
    /// did not: the mode from `theme = light | dark`, the level from `theme = high-contrast`.
    /// **The desktop's contrast request can only raise**, because it is read only where the
    /// configuration named no level at all.
    #[must_use]
    pub fn preset(self) -> Preset {
        let dark = self.configured_dark.or(self.desktop_dark).unwrap_or(false);
        let high_contrast = self.high_contrast.unwrap_or(self.desktop_more_contrast);
        Preset::of(high_contrast, dark)
    }

    /// **The reader chose a preset, from the window** (RFC 070 Handoff D §2).
    ///
    /// The configuration's half is replaced; **what the desktop last said is kept**, so *Follow
    /// the desktop's light or dark setting* takes effect at once rather than waiting for the
    /// desktop to say it again — and so a chosen preset still records what it is overriding.
    pub fn chose(&mut self, configured: Configured) {
        let desktop = self.desktop_dark;
        let more_contrast = self.desktop_more_contrast;
        *self = Self::from_config(configured);
        self.desktop_dark = desktop;
        self.desktop_more_contrast = more_contrast;
    }

    /// Whether the configuration chose the mode — the half the desktop must never override.
    #[must_use]
    pub fn mode_is_chosen(self) -> bool {
        self.configured_dark.is_some()
    }

    /// **What the desktop said**, at launch or while the app is open.
    ///
    /// *"No preference"* about the scheme leaves the fallback in place rather than forcing light:
    /// a desktop that stops reporting has not asked for anything.
    ///
    /// Returns whether the preset changed, so the caller can record it.
    pub fn desktop_says(&mut self, desktop: Desktop) -> bool {
        let before = self.preset();
        // **Both answers are recorded whether or not they are used** (rule 3): the desktop's own
        // answer belongs in the record either way, and a version that let a recorded answer
        // through against a chosen one is this rule's failing run.
        self.desktop_dark = desktop.dark;
        self.desktop_more_contrast = desktop.more_contrast;
        before != self.preset()
    }

    /// What the desktop last reported, for the record and for the test that shows what a version
    /// without rule 3's precedence would have drawn.
    #[must_use]
    pub fn desktop_reported_dark(self) -> Option<bool> {
        self.desktop_dark
    }

    /// **Whether the desktop last asked for more contrast**, for the same two reasons.
    #[must_use]
    pub fn desktop_asked_for_more_contrast(self) -> bool {
        self.desktop_more_contrast
    }

    /// **Who decided the preset that is drawing**, for Orientation's own row and for the records.
    #[must_use]
    pub fn source(self) -> Source {
        match (self.high_contrast, self.configured_dark) {
            // **A desktop that answered nothing decided nothing** (RFC 092 decision 4). This
            // answered `Desktop` for every configuration that names no level -- whether the
            // desktop asked for dark, asked for light, said it has no preference, or has not
            // answered at all -- and Orientation's row then credited the desktop with a choice it
            // had not made (RFC 087 A v5 §6.4: *light_aaa, following this desktop's own setting*,
            // on a desktop that was never reached).
            //
            // **The contrast request is still an answer.** A desktop that asks for more contrast
            // and names no scheme has asked for something, and the row names that; only a desktop
            // that asked for neither gets the fourth answer.
            (None, _) if self.desktop_dark.is_none() && !self.desktop_more_contrast => {
                Source::DesktopAskedForNeither
            }
            (None, _) => Source::Desktop {
                more_contrast: self.desktop_more_contrast,
            },
            (Some(_), Some(_)) => Source::Configured,
            (Some(_), None) => Source::ConfiguredLevelOnly,
        }
    }
}

/// **What the desktop says about how it wants things drawn** (RFC 085 decision 2): its colour
/// scheme, and whether it asks for more contrast.
///
/// **stikk's own type, converted from Snora's in one place** ([`Desktop::of`]), so that nothing
/// else in the app reads a preference the desktop reports and no second place has to be changed
/// when Snora reports one more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Desktop {
    /// `Some(true)` for dark, `Some(false)` for light, `None` when the desktop has no preference,
    /// cannot say, or has not answered.
    dark: Option<bool>,
    /// Whether the person asked their desktop for more contrast.
    more_contrast: bool,
}

impl Desktop {
    /// **Snora's answer, in stikk's own terms** — the one place the two are converted.
    #[must_use]
    pub fn of(said: snora::system::SystemAppearance) -> Self {
        let dark = match said.scheme {
            // `Scheme` has two values and is not `#[non_exhaustive]`: no `_` arm, so a third would
            // be a compile error here rather than a silent *"no preference"*.
            Some(snora::design::Scheme::Dark) => Some(true),
            Some(snora::design::Scheme::Light) => Some(false),
            None => None,
        };
        let more_contrast = match said.contrast {
            snora::system::SystemContrast::More => true,
            snora::system::SystemContrast::NoPreference => false,
            // **`SystemContrast` is `#[non_exhaustive]`**: Snora says a value may follow if a
            // platform reports one that is neither of these two. A value this app has never seen
            // is **no preference**, which changes nothing a reader did not ask for — never a
            // guess at what it might mean, and never a reason to raise the contrast of a window
            // whose reader asked for nothing.
            _ => false,
        };
        Self {
            dark,
            more_contrast,
        }
    }

    /// A desktop that says dark and nothing about contrast.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            dark: Some(true),
            more_contrast: false,
        }
    }

    /// A desktop that says light and nothing about contrast.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            dark: Some(false),
            more_contrast: false,
        }
    }

    /// A desktop that says nothing at all — no session bus, no portal, no answer yet.
    #[must_use]
    pub const fn no_preference() -> Self {
        Self {
            dark: None,
            more_contrast: false,
        }
    }

    /// The same desktop, asking for more contrast.
    #[must_use]
    pub const fn with_more_contrast(mut self) -> Self {
        self.more_contrast = true;
        self
    }

    /// Whether it asks for more contrast — for the record.
    #[must_use]
    pub const fn more_contrast(self) -> bool {
        self.more_contrast
    }

    /// What it says about light or dark, in the words a record uses.
    #[must_use]
    pub const fn scheme(self) -> &'static str {
        match self.dark {
            Some(true) => "dark",
            Some(false) => "light",
            None => "no preference",
        }
    }
}

/// Who decided the preset that is drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The configuration said nothing, so the desktop's own settings decide — and
    /// `more_contrast` is whether the desktop's own contrast request is one of them.
    Desktop {
        /// Whether the desktop asked for more contrast, which is what chose the level.
        more_contrast: bool,
    },
    /// The configuration named a preset, and it wins whole.
    Configured,
    /// The configuration named the contrast level only; the desktop decides the mode within it.
    ConfiguredLevelOnly,
    /// **The configuration said nothing and the desktop asked for neither light nor dark** --
    /// because it has no preference, cannot say, or was never reached. The three cannot be told
    /// apart: `mundy`'s `ColorScheme::NoPreference` is all of them by its own doc, and the
    /// freedesktop portal asks for exactly that (*unknown values should be treated as `0`*), so
    /// nothing upstream carries the difference and no type here can either.
    DesktopAskedForNeither,
}

#[cfg(test)]
mod tests;
