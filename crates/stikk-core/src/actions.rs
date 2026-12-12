//! **One catalog of every action stikk offers** (design `TU-05`/`TU-06`/`TU-07`, `FR-125`; RFC 002's
//! rules 1–4, delivered by RFC 061 decision 1).
//!
//! # Why one list
//!
//! There used to be four, and they disagreed. `palette.rs` listed 13 commands where `keys.rs` bound
//! 37 actions, and named a key — *"Go to Orientation — `g o`"* — that nothing bound, so a reader who
//! followed the palette pressed `g` and got nothing (RFC 061 F2). `TU-05` said `b` was background
//! operations, where the code had it open the ref picker, and listed a find, a copy and a pane cycle
//! that do not exist (F3). Each copy drifted because there was no single source.
//!
//! **This is the source.** The palette, the action lists ([`Where::Row`]), the key line, the
//! Glossary's *Keys* and `keys.rs`'s own key map all read it, and none keeps a list of its own. The
//! guide's key reference is prose, so it cannot be generated — a test reads it and asserts it names
//! exactly the keys bound here.
//!
//! # One letter, one action
//!
//! A letter is matched **without regard to case** outside a text prompt (RFC 061 decision 2), so
//! nine letters that used to mean one thing in lower case and another in upper — `q`/`Q`, `s`/`S`,
//! `u`/`U`, `a`/`A`, `i`/`I`, `m`/`M`, `v`/`V`, `r`/`R`, `t`/`T` — mean one thing each. Caps Lock on
//! is no longer a different keyboard. The fourteen actions that gave up their letter are found by
//! name, in the list of the row or screen they apply to and in the palette.
//!
//! `TU-06`'s *"mutating actions are uppercase"* is withdrawn: the confirmation card is what makes a
//! write deliberate (`FR-121`), and Caps Lock made the case meaningless.

use stikk_model::{Readiness, RequestCategory, StikkError, Tier};

use crate::confirm::capability_gate;

/// The id of the action that picks a ref — the one the reason below sends a reader to.
const REF_PICK: &str = "ref.pick";

/// The reason every action that needs a focused ref gives when none is focused (RFC 029 Handoff B §2):
/// the banner a key sets and a disabled entry's reason are these same words.
///
/// **It names the action, not its key** (RFC 061 review v1 C1–C3's rule): it said *"Press b to pick
/// one"*, and `b` is a key like any other — a sentence that spelled it would have outlived it, as
/// seven other sentences of stikk's own did. The name comes from `ref.pick`'s own entry, so there
/// is nothing here to drift.
///
/// **This is the one place RFC 061's trap 3 is broken on purpose** (review v1 C3): the words changed
/// because naming a key in a sentence is the thing the catalog exists to stop.
#[must_use]
pub fn no_focused_ref_reason() -> String {
    // An id the catalog does not hold cannot happen -- `the_reason_names_the_catalogs_own_name`
    // asserts it -- and an empty name would still read as a sentence rather than as a key.
    let name = by_id(REF_PICK).map_or("", |action| action.name);
    format!("No ref focused. Pick one in {name}.")
}

/// A key the catalog binds (RFC 061 decision 2).
///
/// **A letter is one action in either case.** The named keys are here too, because the key line and
/// the action lists name them beside the letters, and a key that exists only in a renderer is the
/// drift this catalog removes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A letter, matched without regard to case outside a text prompt.
    Letter(char),
    /// `Enter` — the actions for the selected row.
    Enter,
    /// `→` — the selected row's first action, at once.
    Right,
    /// `←`, `Esc` or `q` — back, and at the root, quit.
    Back,
    /// `↑` `↓`, or `k` `j`.
    Move,
    /// **`Page Up` `Page Down`** — a page of text at a time (RFC 082 Handoff B §2).
    ///
    /// One entry for two keys, as [`Self::Move`] is: they are one idea met together, and a reader
    /// taught one would look for the other.
    Page,
    /// **`Home` `End`** — to the start of the text, and to its end (RFC 082 Handoff B §2).
    ///
    /// **Named for both ends rather than for either**, because an entry that said *End* alone
    /// would teach half a key: the pair is how a reader uses it.
    Ends,
    /// `?`.
    Help,
    /// `:`.
    Palette,
    /// The space bar.
    Space,
    /// **A zoom key, which only a window has** (RFC 069 rule 5; RFC 070 Handoff B §2): `Ctrl` and
    /// one of three keys. Bound by [`desktops_own`]'s entries and by nothing a terminal offers.
    Zoom(ZoomKey),
    /// **The desktop's own key for moving between a window's areas** — `F6`, with `Shift F6` going
    /// back (RFC 070 Handoff D §2). Snora handles it, and the app never routes it: this entry
    /// exists so the shortcuts sheet can teach a key the window answers to (rule 7).
    Zone,
}

/// **Which zoom key** (§2): one variant of [`Key`] rather than three, because they are one
/// kind of key and a reader meets them together.
///
/// There is no `Ctrl+=` here. It is a second key for [`ZoomKey::In`] — on a keyboard where `+`
/// needs Shift, `Ctrl+=` is what a hand actually reaches for — and a second key for one action is
/// what [`Key::tokens`] is for, not a second action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomKey {
    /// Larger text: `Ctrl +`, or `Ctrl =`.
    In,
    /// Smaller text: `Ctrl −`.
    Out,
    /// Back to the usual size: `Ctrl 0`.
    Reset,
}

impl Key {
    /// What a reader sees: the letter itself, or the named key's own symbol.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Letter(c) => c.to_string(),
            Self::Enter => "Enter".to_string(),
            Self::Right => "\u{2192}".to_string(),
            // **The one a reader is most likely to reach for**, of the three that go back.
            Self::Back => "q".to_string(),
            Self::Move => "\u{2191}\u{2193}".to_string(),
            // **One of the two, as `Back` shows one of its three**: the one a reader reaches for.
            // Reading goes forward, and it is the end of a card that rule 8 asks a reader to
            // reach. **Not an abbreviation**: `a_keys_tokens_are_the_words_it_is_named_by` holds
            // the label to the tokens, so a reader shown `PgDn` could not look the key up by the
            // name the catalog, the sheets and the guide all give it.
            Self::Page => "Page Down".to_string(),
            Self::Ends => "End".to_string(),
            Self::Help => "?".to_string(),
            Self::Palette => ":".to_string(),
            Self::Space => "Space".to_string(),
            // `Ctrl` and the key, with a space between: one token a reader can read aloud. The
            // minus is U+2212, which is the character that matches the plus beside it — a hyphen
            // beside a `+` reads as a dash.
            Self::Zoom(ZoomKey::In) => "Ctrl +".to_string(),
            Self::Zoom(ZoomKey::Out) => "Ctrl \u{2212}".to_string(),
            Self::Zoom(ZoomKey::Reset) => "Ctrl 0".to_string(),
            Self::Zone => "F6".to_string(),
        }
    }

    /// **Every key that runs this action**, for a reader being taught them (the Glossary). The key
    /// line has room for one, which is [`Self::label`].
    #[must_use]
    pub fn every(self) -> String {
        match self {
            Self::Back => "\u{2190}, Esc or q".to_string(),
            Self::Move => "\u{2191} \u{2193} or k j".to_string(),
            // **As the handoff writes them** (RFC 082 Handoff B §2), spelled out: this is the
            // Glossary's row and the shortcuts sheet's, where there is room for the words and a
            // reader is meeting the key for the first time.
            Self::Page => "Page Up, Page Down".to_string(),
            Self::Ends => "Home, End".to_string(),
            // `Ctrl+=` is the same action: on a keyboard where `+` needs Shift it is what a hand
            // reaches for, and a reader being taught the key should be told both.
            Self::Zoom(ZoomKey::In) => "Ctrl + or Ctrl =".to_string(),
            // **Both directions**, because a reader taught only `F6` would not know how to go
            // back through the window's areas.
            Self::Zone => "F6, Shift F6 to go back".to_string(),
            other => other.label(),
        }
    }

    /// **Every key that runs this action, one token each** — what a document's key reference must
    /// name, and nothing else (RFC 061 decision 6, which a test over the guide enforces).
    #[must_use]
    pub fn tokens(self) -> Vec<String> {
        match self {
            Self::Letter(c) => vec![c.to_string()],
            Self::Enter => vec!["Enter".to_string()],
            Self::Right => vec!["\u{2192}".to_string()],
            Self::Back => ["\u{2190}", "Esc", "q"]
                .iter()
                .map(ToString::to_string)
                .collect(),
            Self::Move => ["\u{2191}", "\u{2193}", "k", "j"]
                .iter()
                .map(ToString::to_string)
                .collect(),
            Self::Page => vec!["Page Up".to_string(), "Page Down".to_string()],
            Self::Ends => vec!["Home".to_string(), "End".to_string()],
            Self::Help => vec!["?".to_string()],
            Self::Palette => vec![":".to_string()],
            Self::Space => vec!["Space".to_string()],
            Self::Zoom(ZoomKey::In) => vec!["Ctrl +".to_string(), "Ctrl =".to_string()],
            Self::Zoom(ZoomKey::Out) => vec!["Ctrl \u{2212}".to_string()],
            Self::Zoom(ZoomKey::Reset) => vec!["Ctrl 0".to_string()],
            // Both directions, because a reader taught only `F6` would not know how to go back.
            Self::Zone => vec!["F6".to_string(), "Shift F6".to_string()],
        }
    }

    /// The letter this key is, if it is one — what `keys.rs` matches, folded to lower case.
    #[must_use]
    pub fn letter(self) -> Option<char> {
        match self {
            Self::Letter(c) => Some(c),
            _ => None,
        }
    }
}

/// A screen stikk can show — what an action means by *"here"*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenKind {
    /// The Orientation root.
    Orientation,
    /// A ref's lineage.
    History,
    /// One block's files.
    BlockDetail,
    /// The worktree against the baseline.
    Changes,
    /// The patches waiting to be sealed.
    Queue,
    /// One patch.
    PatchDetail,
    /// Two points, compared.
    Compare,
    /// prikk's verdict.
    Verify,
    /// The keys this repository trusts.
    Trust,
    /// prikk's merge plan.
    MergePlan,
    /// An opened bundle.
    Bundle,
}

/// A kind of selected row — what Enter's list is *about* (RFC 061 decision 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// A branch or tag, in the picker.
    Ref,
    /// A block, in History.
    Block,
    /// A file, in Block detail's file list.
    File,
    /// A patch, in Block detail's patch list - the rows above the files.
    BlockPatch,
    /// A queued patch, in the Queue.
    QueuedPatch,
    /// An adopted key, in Trust.
    TrustKey,
}

/// Where an action applies. An entry may name several.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    /// Every screen: the navigation keys and the two operations that act on the focused ref.
    Everywhere,
    /// One screen, whatever is selected on it.
    Screen(ScreenKind),
    /// One kind of selected row — the first part of Enter's list.
    Row(RowKind),
    /// Inside a card that offers it, and nowhere else: the card names its own key, so this never
    /// reaches the key line or an action list.
    Card,
}

/// One action a user can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Action {
    /// A stable, kebab-case id (RFC 002 rule 1): `ref.switch`, `block.undo`. Tests and the key map
    /// name actions by this, never by their words.
    pub id: &'static str,
    /// What a reader reads, in the palette and in an action list.
    pub name: &'static str,
    /// The two or three words the key line has room for, or `None` for an action the key line never
    /// shows (one with no key, or a card's own).
    pub hint: Option<&'static str>,
    /// Its key, or `None` for an action found by name.
    pub key: Option<Key>,
    /// Everywhere it applies.
    pub applies: &'static [Where],
    /// stikk's own short name for [`capability_gate`]'s message (`"commit"`, `"seal"`) — **not**
    /// [`Self::name`]: the gate's reason already reads *"`<operation>` needs …"*, and the full display
    /// name there produced an overlong disabled line.
    pub operation: &'static str,
    /// The request category, or `None` for an action that makes no prikk request of its own. **The
    /// category, not the tier** (RFC 045 §2b): the tier and the signing gate are both read off it, so
    /// an entry cannot disagree with the `Intent` the operation itself carries.
    pub category: Option<RequestCategory>,
    /// Whether it acts on the focused ref (RFC 029 Handoff B §2). With none focused it stays visible
    /// and disabled, with [`no_focused_ref_reason`].
    pub needs_focused_ref: bool,
    /// **Whether a reader can choose it by name** — in the palette, and in an action list
    /// (RFC 082 Handoff B §2).
    ///
    /// **True for everything stikk can actually do.** It is false for the **four** entries that
    /// are *keys* rather than operations:
    ///
    /// - `app.move`, `app.page` and `app.ends` -- one entry for two keys each, where what happens
    ///   depends on **which way**, a direction a name does not carry. `stikk_app`'s `run_action`
    ///   has nothing to do for one and does nothing. (Named rather than linked: `stikk-app` is the
    ///   crate above this one.)
    /// - `window.zones` (review v1 §2.2) -- **Snora answers `F6` before stikk's key handling is
    ///   asked**, and nothing in this app routes a key event to this entry. Chosen by name it
    ///   would do nothing, which is the same promise broken; the window had been leaving it out of
    ///   its own palette by a separate rule, and the catalog says it now.
    ///
    /// **The palette is a promise.** Every row it offers is something a reader can choose and see
    /// happen; a row that did nothing would be the confusion this project exists to prevent. These
    /// four are still in the catalog, because that is where both shortcuts sheets and the guide
    /// learn the keys (RFC 061 decision 6, RFC 069 rule 7) -- they are taught, and not offered.
    ///
    /// **Measured, rather than argued**: adding `app.page` and `app.ends` to the palette pushed
    /// *Quit* off the bottom of a 90 × 50 terminal's palette panel
    /// (`stikk_tui::overlay::tests::palette_lists_every_tier_one_command_enabled_for_a_viewer`),
    /// which is what two rows nobody can use cost the rows that matter.
    pub by_name: bool,
    /// Its place in the key line (RFC 061 decision 5): the line drops **whole entries, lowest rank
    /// first**. `255` never drops; `0` never appears.
    ///
    /// **What belongs to this screen or this row outranks what every screen has.** `u` on Changes is
    /// why a reader is on Changes; `b` is on every line, and a reader who loses it there still finds
    /// branches by name. The ranks only decide what goes when the line is short — the order a reader
    /// reads is the catalog's.
    pub rank: u8,
}

impl Action {
    /// The confirmation tier this action requires (RFC 013 decision 4), from its category —
    /// [`Tier::One`] for an action that makes no prikk request at all.
    #[must_use]
    pub fn tier(&self) -> Tier {
        self.category.map_or(Tier::One, RequestCategory::tier)
    }

    /// Whether a session with `readiness` may run this — the same check
    /// [`crate::confirm::confirm`] enforces (RFC 014 §6), so nothing offered is refused there.
    #[must_use]
    pub fn available_to(&self, readiness: Readiness) -> bool {
        self.category
            .is_none_or(|category| capability_gate(self.operation, category, readiness).is_ok())
    }

    /// The reason this is unavailable for `readiness`, for the disabled label (`FR-104`), or `None`.
    /// The entry stays **visible** either way (`TU-07`).
    #[must_use]
    pub fn unmet_reason(&self, readiness: Readiness) -> Option<String> {
        let category = self.category?;
        match capability_gate(self.operation, category, readiness) {
            Ok(()) => None,
            Err(StikkError::NotReady { detail }) => Some(detail),
            // `capability_gate` only ever returns `NotReady`; kept exhaustive (not `_`) so a change
            // to that contract fails here loudly rather than swallowing a new error shape.
            Err(other) => Some(other.to_string()),
        }
    }

    /// Whether this may run now: [`Self::available_to`], and a focused ref where it needs one.
    #[must_use]
    pub fn available(&self, readiness: Readiness, ref_focused: bool) -> bool {
        self.unavailable_reason(readiness, ref_focused).is_none()
    }

    /// Why this cannot run now, or `None` when it can.
    ///
    /// **Capability first.** A session that cannot commit at all is told that, rather than to choose
    /// a ref it still could not commit to.
    #[must_use]
    pub fn unavailable_reason(&self, readiness: Readiness, ref_focused: bool) -> Option<String> {
        self.unmet_reason(readiness)
            .or_else(|| (self.needs_focused_ref && !ref_focused).then(no_focused_ref_reason))
    }

    /// Whether this is a way of *moving*, rather than something to do with what is on screen: the
    /// ids under `row.` and `app.`.
    ///
    /// **[`here`] leaves these out.** A list of what can be done with the selected row that offered
    /// *Back*, *Move the selection* and *What can be done here* would be a list of itself.
    #[must_use]
    pub fn is_navigation(&self) -> bool {
        self.id.starts_with("row.") || self.id.starts_with("app.")
    }

    /// Whether it applies in one place.
    #[must_use]
    pub fn applies_to(&self, place: Where) -> bool {
        self.applies.contains(&place)
    }
}

/// Everywhere.
const ANY: &[Where] = &[Where::Everywhere];

/// **Every action stikk offers.** The order is the order a reader meets them: the keys that move
/// around first, then the views, then the operations, then what belongs to one row or one screen.
static ACTIONS: &[Action] = &[
    // ----- moving around (RFC 061 decision 2's table) -----
    Action {
        id: "row.actions",
        name: "What can be done here",
        hint: Some("actions"),
        key: Some(Key::Enter),
        applies: ANY,
        operation: "actions",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        // Dropped only after every other entry but help and back (decision 5).
        rank: 254,
    },
    Action {
        id: "row.open",
        name: "Open the selected row",
        // Never in the key line: `Enter actions` is how a reader finds it, and the list's first
        // entry says the arrow beside itself.
        hint: None,
        key: Some(Key::Right),
        applies: ANY,
        operation: "open",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "app.move",
        name: "Move the selection",
        hint: Some("move"),
        key: Some(Key::Move),
        applies: ANY,
        operation: "move",
        category: None,
        needs_focused_ref: false,
        by_name: false,
        rank: 200,
    },
    // **Two keys for reaching the end of a long text** (RFC 082 Handoff B §2). Handoff A measured
    // the end of a ten-thousand-row commit card at 9,994 presses of `↓`: three minutes in the
    // terminal, and rule 8 will not let a reader confirm a card they have not reached the end of.
    //
    // **No hint, so neither reaches the key line** (`rank: 0`'s own meaning, as `row.open` uses
    // it). The line is already full at 60 columns, and these are keys a reader looks up once --
    // both shortcuts sheets name them, from here, as they name every bound key.
    Action {
        id: "app.page",
        name: "Move a page at a time",
        hint: None,
        key: Some(Key::Page),
        applies: ANY,
        operation: "page",
        category: None,
        needs_focused_ref: false,
        by_name: false,
        rank: 0,
    },
    Action {
        id: "app.ends",
        name: "Go to the start, or to the end",
        hint: None,
        key: Some(Key::Ends),
        applies: ANY,
        operation: "ends",
        category: None,
        needs_focused_ref: false,
        by_name: false,
        rank: 0,
    },
    // ----- the views -----
    Action {
        id: "ref.pick",
        name: "Branches and tags",
        hint: Some("branches"),
        key: Some(Key::Letter('b')),
        applies: ANY,
        operation: "ref-pick",
        category: Some(RequestCategory::ReadHistory),
        needs_focused_ref: false,
        by_name: true,
        rank: 180,
    },
    Action {
        id: "view.changes",
        name: "Changes in the worktree",
        hint: Some("changes"),
        key: Some(Key::Letter('w')),
        applies: ANY,
        operation: "changes",
        category: Some(RequestCategory::WorktreeAnalysis),
        needs_focused_ref: true,
        by_name: true,
        rank: 170,
    },
    Action {
        id: "op.commit",
        name: "Commit worktree changes",
        hint: Some("commit"),
        key: Some(Key::Letter('c')),
        // **One of Changes' own actions as well** (RFC 061 decision 3): Changes has no selectable
        // row at all, so Enter there answers with what the screen offers.
        applies: &[Where::Everywhere, Where::Screen(ScreenKind::Changes)],
        operation: "commit",
        category: Some(RequestCategory::QueueMutation),
        needs_focused_ref: true,
        by_name: true,
        rank: 160,
    },
    Action {
        id: "op.seal",
        name: "Seal the active WAL",
        hint: Some("seal"),
        key: Some(Key::Letter('s')),
        applies: ANY,
        operation: "seal",
        category: Some(RequestCategory::Publication),
        needs_focused_ref: true,
        by_name: true,
        rank: 150,
    },
    Action {
        id: "view.queue",
        name: "Patches waiting to be sealed",
        hint: Some("patches"),
        key: Some(Key::Letter('p')),
        applies: ANY,
        operation: "queue",
        category: Some(RequestCategory::ReadHistory),
        // The queue is repository-wide, so it needs no focused ref (RFC 028 Handoff A §6).
        needs_focused_ref: false,
        by_name: true,
        rank: 140,
    },
    Action {
        id: "view.verify",
        name: "Verify the repository",
        hint: Some("verify"),
        key: Some(Key::Letter('v')),
        applies: ANY,
        operation: "verify",
        // **`Integrity`, which is Tier One: it reads and changes nothing** (RFC 040 decision 4). A
        // repository too damaged to commit in is exactly where a reader most needs to run it.
        category: Some(RequestCategory::Integrity),
        needs_focused_ref: false,
        by_name: true,
        rank: 130,
    },
    Action {
        id: "view.trust",
        name: "Keys this repository trusts",
        hint: Some("trust"),
        key: Some(Key::Letter('t')),
        applies: ANY,
        operation: "trust",
        // The read, which is Tier One; adopting and removing carry `Trust`'s own category below.
        category: Some(RequestCategory::ReadState),
        needs_focused_ref: false,
        by_name: true,
        rank: 120,
    },
    Action {
        id: "bundle.open",
        name: "Open a bundle file",
        hint: Some("bundle"),
        key: Some(Key::Letter('o')),
        applies: ANY,
        operation: "bundle-open",
        // **Reads only**: nothing is imported and nothing is written (RFC 050 decision 3).
        category: Some(RequestCategory::ReadState),
        needs_focused_ref: false,
        by_name: true,
        rank: 110,
    },
    Action {
        id: "view.refresh",
        name: "Refresh (re-read from prikk)",
        hint: Some("refresh"),
        key: Some(Key::Letter('r')),
        applies: ANY,
        operation: "refresh",
        category: Some(RequestCategory::ReadHistory),
        needs_focused_ref: false,
        by_name: true,
        rank: 100,
    },
    Action {
        id: "view.palette",
        name: "Every action, by name",
        hint: Some("all actions"),
        key: Some(Key::Palette),
        applies: ANY,
        operation: "palette",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 70,
    },
    Action {
        id: "view.glossary",
        name: "Glossary & Help",
        hint: Some("help"),
        key: Some(Key::Help),
        applies: ANY,
        operation: "glossary",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        // **Never dropped** (RFC 061 decision 5): the one key that explains the others.
        rank: 255,
    },
    Action {
        id: "app.back",
        name: "Back",
        hint: Some("back"),
        key: Some(Key::Back),
        applies: ANY,
        operation: "back",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        // **Never dropped**: the way out.
        rank: 255,
    },
    // ----- a ref, in the picker (RFC 061 decision 3) -----
    Action {
        id: "ref.open-history",
        name: "Open its history",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::Ref)],
        operation: "history",
        category: Some(RequestCategory::ReadHistory),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "ref.switch",
        name: "Switch to this branch",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::Ref)],
        operation: "switch",
        category: Some(RequestCategory::Materialization),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "ref.merge-plan",
        name: "Merge plan: the marked branch into this one",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::Ref)],
        operation: "merge-plan",
        category: Some(RequestCategory::ReadState),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "ref.branch",
        name: "New branch at its tip",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::Ref)],
        operation: "create-branch",
        category: Some(RequestCategory::Publication),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "ref.tag",
        name: "New tag at its tip",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::Ref)],
        operation: "create-tag",
        category: Some(RequestCategory::Publication),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "ref.close",
        name: "Close this branch",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::Ref)],
        operation: "close-branch",
        category: Some(RequestCategory::Publication),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "ref.export",
        name: "Export it to a bundle file",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::Ref)],
        operation: "export",
        category: Some(RequestCategory::Exchange),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    // ----- a block, in History -----
    Action {
        id: "block.open",
        name: "Open this block",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::Block)],
        operation: "block-detail",
        category: Some(RequestCategory::ReadState),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "block.mark",
        name: "Mark it, to compare",
        hint: Some("mark"),
        key: Some(Key::Letter('m')),
        // **The picker's `m` marks a ref, and History's marks a block** (RFC 041 decision 1): one
        // key, one meaning — *mark this row* — and the two marks are stored apart.
        applies: &[Where::Row(RowKind::Block), Where::Row(RowKind::Ref)],
        operation: "mark",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 194,
    },
    Action {
        id: "op.compare",
        name: "Compare",
        hint: Some("compare"),
        key: Some(Key::Letter('d')),
        // What is compared depends on where you are (`FR-033`; RFC 038 decision 3): the marked block
        // against the selected one, or the worktree against what `commit` would author against.
        applies: &[
            Where::Row(RowKind::Block),
            Where::Screen(ScreenKind::Changes),
        ],
        operation: "compare",
        category: Some(RequestCategory::ReadState),
        needs_focused_ref: false,
        by_name: true,
        rank: 195,
    },
    Action {
        id: "block.undo",
        name: "Undo this block",
        hint: None,
        key: None,
        applies: &[
            Where::Row(RowKind::Block),
            Where::Screen(ScreenKind::BlockDetail),
        ],
        operation: crate::undo::UNDO_OPERATION,
        // **Commit's category, because commit's is the gate this operation takes** (RFC 058 §3.2):
        // the undo ends in a `commit` and needs AUTHOR signing readiness, which is what this entry
        // must say when it greys out. The operation's own category is `Materialization`, carried by
        // the `Intent` inside `undo_preview`.
        category: Some(RequestCategory::QueueMutation),
        needs_focused_ref: true,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "block.tag",
        name: "New tag at this block",
        hint: None,
        key: None,
        applies: &[
            Where::Row(RowKind::Block),
            Where::Screen(ScreenKind::BlockDetail),
        ],
        operation: "create-tag",
        category: Some(RequestCategory::Publication),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    // ----- a file, in Block detail -----
    Action {
        id: "file.save",
        name: "Save this file, as it was here",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::File)],
        operation: "save-file",
        category: Some(RequestCategory::ReadState),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "file.save-all",
        name: "Save every file at this block",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::File)],
        operation: "save-all",
        category: Some(RequestCategory::ReadState),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    // ----- a patch, in the Queue or in Block detail -----
    Action {
        id: "patch.open",
        name: "Open this patch",
        hint: None,
        key: None,
        // **One entry, two lists**: the Queue reads the patch, and Block detail opens it from the
        // report it already read (RFC 035 4.1/4.2). What a reader does is the same, so what they are
        // offered is one entry; which read it takes is the screen's business.
        applies: &[
            Where::Row(RowKind::QueuedPatch),
            Where::Row(RowKind::BlockPatch),
        ],
        operation: "patch-detail",
        category: Some(RequestCategory::ReadState),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    // ----- Changes -----
    Action {
        id: "changes.untracked",
        name: "Show untracked files",
        hint: Some("untracked"),
        key: Some(Key::Letter('u')),
        applies: &[Where::Screen(ScreenKind::Changes)],
        operation: "untracked",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 192,
    },
    // ----- Trust -----
    Action {
        id: "trust.remove",
        name: "Remove this key",
        hint: None,
        key: None,
        applies: &[Where::Row(RowKind::TrustKey)],
        operation: "remove-key",
        category: Some(RequestCategory::Trust),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "trust.adopt",
        name: "Adopt a key",
        hint: None,
        key: None,
        applies: &[Where::Screen(ScreenKind::Trust)],
        operation: "adopt-key",
        category: Some(RequestCategory::Trust),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    // ----- the merge plan -----
    Action {
        id: "merge.run",
        name: "Merge, as this plan says",
        hint: None,
        key: None,
        // **Offered only from a plan prikk judged confluent** (RFC 047 decision 6) - the screen
        // itself refuses from any other verdict, in its own words.
        applies: &[Where::Screen(ScreenKind::MergePlan)],
        operation: "merge",
        category: Some(RequestCategory::Publication),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    // ----- the Bundle view -----
    Action {
        id: "bundle.import",
        name: "Import this bundle",
        hint: None,
        key: None,
        applies: &[Where::Screen(ScreenKind::Bundle)],
        operation: "import",
        category: Some(RequestCategory::Exchange),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    // ----- prikk's own fields, where a view has them -----
    Action {
        id: "view.raw",
        name: "prikk's own fields",
        hint: Some("fields"),
        key: Some(Key::Letter('f')),
        applies: &[
            Where::Screen(ScreenKind::PatchDetail),
            Where::Screen(ScreenKind::Compare),
            Where::Screen(ScreenKind::Verify),
        ],
        operation: "raw",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 193,
    },
    // ----- found by name -----
    Action {
        id: "view.orientation",
        name: "Go to Orientation",
        hint: None,
        key: None,
        applies: ANY,
        operation: "orientation",
        category: Some(RequestCategory::ReadHistory),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "view.history",
        name: "Open History",
        hint: None,
        key: None,
        // **Orientation's own first action** (RFC 061 decision 3): `Enter` on the root opened the
        // focused ref's history before this RFC, and it is what Enter, Enter does now.
        applies: &[Where::Everywhere, Where::Screen(ScreenKind::Orientation)],
        operation: "history",
        category: Some(RequestCategory::ReadHistory),
        needs_focused_ref: true,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "view.operations",
        name: "Background operations",
        hint: None,
        key: None,
        applies: ANY,
        operation: "operations",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "session.refusals",
        name: "Recent refusals",
        hint: None,
        key: None,
        applies: ANY,
        operation: "refusals",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    Action {
        id: "app.quit",
        name: "Quit",
        hint: None,
        key: None,
        applies: ANY,
        operation: "quit",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
    // ----- a card's own key -----
    Action {
        id: "seal.consent",
        name: "Acknowledge, so the seal may run with no audit",
        hint: None,
        key: Some(Key::Space),
        // **Only inside the card that offers it** (RFC 016 §8): the card names the key itself, so
        // this never reaches the key line or an action list.
        applies: &[Where::Card],
        operation: "seal-consent",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    },
];

/// **The desktop app's own entries** (RFC 070 Handoff B §2, rule 7's *one catalog*).
///
/// **The marking is the list.** §2 asks for three catalog entries "marked as the desktop's own",
/// and a second named table in this same module is the strongest marking there is: every surface
/// the terminal draws — its key line, its action lists, its palette, its Glossary's *Keys*, and the
/// guide's key reference, all of which read [`all`] or one of the functions below it — **cannot**
/// show these, because they are not in the list those functions read. A boolean on [`Action`] would
/// have put a filter in five places and left each one able to forget it.
///
/// They are found by key ([`by_key`]) and by id ([`by_id`]) like any other entry, because that is
/// how the window dispatches them, and `no_desktop_entry_collides_with_a_shared_one` holds the two
/// tables apart.
///
/// **Why the window and not the program.** A zoom changes the size of the text in a window; there
/// is nothing for `stikk_app::App` to do about it and nothing for prikk to be asked. So these carry
/// no [`Action::category`] and the program runs none of them — which is also why they are not in
/// `ACTIONS`, where every entry is one `App::run_action` answers.
static DESKTOPS_OWN: &[Action] = &[
    Action {
        id: "window.zoom-in",
        name: "Larger text",
        hint: Some("larger"),
        key: Some(Key::Zoom(ZoomKey::In)),
        applies: ANY,
        operation: "zoom-in",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        // **Low, so they are the first entries the key line drops** (§2): what a reader came to the
        // screen for outranks the size of its text.
        rank: 12,
    },
    Action {
        id: "window.zoom-out",
        name: "Smaller text",
        hint: Some("smaller"),
        key: Some(Key::Zoom(ZoomKey::Out)),
        applies: ANY,
        operation: "zoom-out",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 11,
    },
    Action {
        id: "window.zoom-reset",
        name: "Usual text size",
        hint: Some("usual size"),
        key: Some(Key::Zoom(ZoomKey::Reset)),
        applies: ANY,
        operation: "zoom-reset",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 10,
    },
    // **The theme's chooser** (RFC 070 Handoff D §2), four entries with **no key and no hint**:
    // no key, because four letters is more than a theme is worth; no hint, because the key line
    // is for keys, and an entry there with no key beside it would be a row a reader cannot act
    // on. They are found by name.
    //
    // Each writes `theme` through the configuration writer, whose set of keys is closed and
    // already holds it — so a preset chosen in the window is the one the terminal reads next
    // time, and no new configuration key exists.
    Action {
        id: "window.theme-system",
        name: "Follow the desktop's light or dark setting",
        hint: None,
        key: None,
        applies: ANY,
        operation: "theme-system",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 9,
    },
    Action {
        id: "window.theme-light",
        name: "Use the light theme",
        hint: None,
        key: None,
        applies: ANY,
        operation: "theme-light",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 8,
    },
    Action {
        id: "window.theme-dark",
        name: "Use the dark theme",
        hint: None,
        key: None,
        applies: ANY,
        operation: "theme-dark",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 7,
    },
    Action {
        id: "window.theme-high-contrast",
        name: "Use high contrast",
        hint: None,
        key: None,
        applies: ANY,
        operation: "theme-high-contrast",
        category: None,
        needs_focused_ref: false,
        by_name: true,
        rank: 6,
    },
    // **Snora's own zone key**, listed so the shortcuts sheet teaches it (rule 7). **The entry
    // describes the key; it does not route it** — `snora::keyboard::traverse` answers `F6` before
    // stikk's own key handling is asked, and nothing in this app maps a key event to this entry.
    Action {
        id: "window.zones",
        name: "Move between the window's areas (Shift F6 goes back)",
        hint: None,
        key: Some(Key::Zone),
        applies: ANY,
        operation: "zones",
        category: None,
        needs_focused_ref: false,
        // **Taught, not offered** (review v1 §2.2): Snora answers this key, so choosing the row
        // by name would do nothing. The window already left it out of its palette by a rule of its
        // own; this is the catalog saying it, for every front end at once.
        by_name: false,
        rank: 5,
    },
];

/// Every action **both front ends offer**, in the order a reader meets them.
///
/// The desktop app's own three are [`desktops_own`], and deliberately not here: see that function
/// for why the marking is the list it is in.
#[must_use]
pub fn all() -> &'static [Action] {
    ACTIONS
}

/// **The entries that belong to the window alone** — the zoom keys (§2).
///
/// A window draws [`all`] and then these; a terminal draws [`all`] and knows nothing about them.
#[must_use]
pub fn desktops_own() -> &'static [Action] {
    DESKTOPS_OWN
}

/// The action a letter runs, **ignoring case** (RFC 061 decision 2) — `keys.rs`'s whole key map for
/// letters.
#[must_use]
pub fn by_letter(letter: char) -> Option<&'static Action> {
    let folded = letter.to_ascii_lowercase();
    ACTIONS
        .iter()
        .find(|action| action.key.and_then(Key::letter) == Some(folded))
}

/// The action a named key runs.
#[must_use]
pub fn by_key(key: Key) -> Option<&'static Action> {
    ACTIONS
        .iter()
        .chain(DESKTOPS_OWN)
        .find(|action| action.key == Some(key))
}

/// The one action with this id.
#[must_use]
pub fn by_id(id: &str) -> Option<&'static Action> {
    ACTIONS
        .iter()
        .chain(DESKTOPS_OWN)
        .find(|action| action.id == id)
}

/// Every action that applies in one place, in catalog order.
#[must_use]
pub fn applying_to(place: Where) -> Vec<&'static Action> {
    ACTIONS
        .iter()
        .filter(|action| action.applies_to(place))
        .collect()
}

/// **What can be done here** (RFC 061 decision 3): the selected row's own actions, then the
/// screen's own.
///
/// Within the screen's, **the screen's alone come before the ones it shares with every screen**, so
/// that Changes — which has no selectable row, because `d` compares the whole worktree — reads
/// *compare, untracked, commit* and not *commit* first.
///
/// **Where no row is selected**, as on Orientation and Changes, the actions that apply everywhere
/// follow, less the ways of moving around ([`Action::is_navigation`]): with no row to be specific
/// about, what can be done here is whatever a key does on any screen. Where a row *is* selected they
/// are left out, so that a row's list stays about the row — its keys are on the key line, and all of
/// them are in the palette.
///
/// The list is never empty.
#[must_use]
pub fn here(row: Option<RowKind>, screen: Option<ScreenKind>) -> Vec<&'static Action> {
    let mut list: Vec<&'static Action> = Vec::new();
    let push = |action: &'static Action, list: &mut Vec<&'static Action>| {
        if !list.iter().any(|listed| listed.id == action.id) {
            list.push(action);
        }
    };
    if let Some(row) = row {
        for action in applying_to(Where::Row(row)) {
            push(action, &mut list);
        }
    }
    if let Some(screen) = screen {
        let own = applying_to(Where::Screen(screen));
        for also_everywhere in [false, true] {
            for action in &own {
                if action.applies_to(Where::Everywhere) == also_everywhere {
                    push(action, &mut list);
                }
            }
        }
    }
    if row.is_none() {
        for action in applying_to(Where::Everywhere) {
            if !action.is_navigation() {
                push(action, &mut list);
            }
        }
    }
    list
}

/// **The keys a reader has here, in reading order** (RFC 061 decision 5): the catalog's entries that
/// apply here *and* have a key line label.
///
/// The order is the catalog's, which is the order a reader meets them; [`Action::rank`] decides what
/// goes when the line does not fit, not where an entry sits.
#[must_use]
pub fn keys_here(row: Option<RowKind>, screen: Option<ScreenKind>) -> Vec<&'static Action> {
    ACTIONS
        .iter()
        .filter(|action| action.hint.is_some())
        .filter(|action| {
            action.applies_to(Where::Everywhere)
                || screen.is_some_and(|screen| action.applies_to(Where::Screen(screen)))
                || row.is_some_and(|row| action.applies_to(Where::Row(row)))
        })
        .collect()
}

/// Actions whose name matches `filter` (case-insensitive substring; empty matches all) — the
/// palette's filter. Order is preserved so the list is stable; **disabled entries are included**
/// (the caller styles them, `FR-104`), and a card's own key is left out, since it belongs to a card
/// and not to a screen.
#[must_use]
pub fn matching(filter: &str) -> Vec<&'static Action> {
    let needle = filter.to_ascii_lowercase();
    ACTIONS
        .iter()
        .filter(|action| !action.applies_to(Where::Card))
        // **Only what a reader can choose** ([`Action::by_name`]): the three key-only entries are
        // taught by the sheets and not offered here, because a name cannot say which way.
        .filter(|action| action.by_name)
        .filter(|action| needle.is_empty() || action.name.to_ascii_lowercase().contains(&needle))
        .collect()
}

#[cfg(test)]
mod tests;
