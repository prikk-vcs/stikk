//! **RFC 069's rules, held** — the tests whose subject is a rule and not one module.
//!
//! Every one names the rule it holds, and the ones RFC 069 says *"must fail"* have their failing
//! run beside them: the same tree, with that one override off.
//!
//! **The matrix** is RFC 070 decision 7's: four presets × 100 % and 150 % × 1280 × 720 and
//! 800 × 600, over the screens this handoff draws.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use iced::Rectangle;
use stikk_app::App;
use stikk_gui_design::Preset;

use crate::harness::{self, Screen, TextBox};

mod writing;

/// One scene the matrix measures: what it is called, the program it starts from, and the key that
/// opens its card, if it has one.
type Scene = (&'static str, fn() -> App, Option<stikk_core::Key>);

/// **Every scene the matrix measures**: the two screens Handoff A drew, the worst case of the
/// first, the one card, and the nine reading screens §4 adds — each at its own worst case.
///
/// A card is reached by the key the catalog binds to it, through the ordinary message path, so the
/// scene is one a user can be in.
fn scenes() -> Vec<Scene> {
    let mut scenes = vec![
        ("Orientation", harness::on_orientation as fn() -> App, None),
        ("History", harness::on_history, None),
        (
            "Orientation at its longest",
            harness::on_orientation_at_its_longest,
            None,
        ),
        (
            "the Glossary",
            harness::on_orientation,
            Some(stikk_core::Key::Help),
        ),
    ];
    scenes.extend(reading_screens());
    // **And Verify with what prikk noted** (RFC 089 §3.5), in both of its shapes: a sound verdict
    // with one note of each kind, and a failed verdict that carries one too. They are scenes of
    // the matrix rather than of `every_screen`, which is the list of screens *both* front ends
    // draw: Verify is already there once, and what these two add is a state of it, so every
    // theme-by-size rule draws two voices under one heading at every cell.
    scenes.push((
        "Verify with what prikk noted",
        harness::on_verify_with_notes,
        None,
    ));
    scenes.push((
        "Verify failed, with a note",
        harness::on_verify_failed_with_a_note,
        None,
    ));
    // **And every card** (Handoff D §3.4), each reached the way a reader reaches it.
    scenes.extend(cards());
    scenes
}

/// **Every screen both front ends draw** — the nine reading screens, and the two Handoff A drew
/// (Handoff C §4). Rule 11's list reaches all eleven now.
fn every_screen() -> Vec<Scene> {
    let mut screens = vec![
        ("Orientation", harness::on_orientation as fn() -> App, None),
        ("History", harness::on_history, None),
    ];
    screens.extend(reading_screens());
    screens
}

/// **The nine reading screens** (§4), each at the worst case its fixture is built for.
fn reading_screens() -> Vec<Scene> {
    vec![
        ("Changes", harness::on_changes as fn() -> App, None),
        ("Queue", harness::on_queue, None),
        ("Block detail", harness::on_block_detail, None),
        ("Patch detail", harness::on_patch_detail, None),
        ("Compare", harness::on_compare, None),
        ("Merge plan", harness::on_merge_plan, None),
        ("Bundle", harness::on_bundle, None),
        ("Trust", harness::on_trust, None),
        ("Verify", harness::on_verify, None),
    ]
}

/// **The second state of each screen** (§4): the empty list, the band's own sentence, the read that
/// failed. Each is a different drawing from the screen with something in it, and a screen that drew
/// nothing at all for one of them would be the silence rule 9 exists to prevent.
///
/// They are measured by the rules that do not need the whole matrix — the fact lists, the role
/// sizes and the label fit at one cell — rather than by every cell of it: they add nine more
/// scenes, and what they are about is the *shape* of an empty answer, which does not change with
/// the preset.
fn second_states() -> Vec<Scene> {
    vec![
        (
            "Changes with nothing in it",
            harness::on_changes_with_nothing as fn() -> App,
            None,
        ),
        (
            "the Queue with nothing in it",
            harness::on_queue_with_nothing,
            None,
        ),
        (
            "Block detail with neither list",
            harness::on_block_detail_unreported,
            None,
        ),
        (
            "Patch detail with no content reported",
            harness::on_patch_detail_unreported,
            None,
        ),
        (
            "Compare below the band",
            harness::on_compare_unreported,
            None,
        ),
        ("a Bundle prikk refused", harness::on_bundle_refused, None),
        (
            "Trust with no adopted key",
            harness::on_trust_with_nothing,
            None,
        ),
        ("Verify below the band", harness::on_verify_unreported, None),
    ]
}

/// Open one scene at one cell of the matrix.
///
/// **The window's own facts and the desktop's mode are given before the first draw** (§4): each of
/// them used to cost a layout of the whole tree, and the matrix grew from four scenes to thirteen.
/// Nothing is lost by it — rule 8 reports nothing while the viewport is unconfirmed, so the reports
/// the extra draws produced were discarded anyway, and the one draw that matters is the one after
/// the window has answered.
fn scene(
    fixture: fn() -> App,
    open: Option<stikk_core::Key>,
    preset: Preset,
    zoom: f32,
    window: iced::Size,
) -> Screen {
    let settings = harness::drawing(preset);
    let size = harness::logical(window, zoom);
    let mut screen = Screen::opened_knowing(
        fixture(),
        &settings,
        size,
        // The high-contrast pair needs the desktop's own mode as well as the configured level.
        harness::desktop_of(preset),
    );
    if let Some(key) = open {
        screen.press(key);
    }
    screen
}

// ---------------------------------------------------------------------------------------------
// One survey of each cell, shared by every rule that measures the tree (Handoff C §1)
// ---------------------------------------------------------------------------------------------

/// **Which cell of the matrix a finding is in**, so every message names it the way it always did.
struct Cell {
    name: &'static str,
    preset: Preset,
    zoom: f32,
    window: iced::Size,
}

impl std::fmt::Display for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} at {} {}x {}x{}",
            self.name,
            self.preset.name(),
            self.zoom,
            self.window.width,
            self.window.height
        )
    }
}

/// **A card reserves room for the way out it draws** — the check `card_chrome`'s own
/// documentation said existed, under the name `a_cards_chrome_is_what_the_card_says_it_is`, and
/// which was nowhere in the tree (2026-12-07).
///
/// **What it is for.** `card_chrome(tokens, has_a_way_out)` tells the card how much of its height
/// is not its text, and the card gives its scrolling area that much less than the room it has. If
/// the card draws a way out that the number did not reserve, the way out is laid out squeezed or
/// 0 px high — a reader at 800 × 600 at 150 % is shown half a Close, or none.
///
/// **This has now happened twice.** Once when `card_chrome` forgot the frame's own padding
/// (*"Close was laid out 10 high"*, recorded at `a_long_card_fills_the_room_it_has`), and once
/// when the trust conflict's entry became its text, so the drawing asked `draws_a_way_out` while
/// the arithmetic still asked `entry_of(..).is_some()` (*"Close was laid out 9.500025 high"*).
/// Both were caught by `the_tree_rules_over_one_survey_of_each_cell`, which takes about
/// seventeen minutes. **This one surveys the cell the findings were in rather than all 768**: the
/// tightest of them, where a card has least room to give. It takes **under two minutes**, which
/// the line above said was about a second until the scenes grew: measured 52.64 s and 90.72 s in
/// two runs of the same tree on the same machine (2026-12-30), so the figure is the machine's load
/// as much as the test's.
///
/// **From Snora 0.77 the same defect has a different symptom, and the first check alone would
/// miss it** (RFC 087 §4, measured 2026-12-30). With `card_chrome`'s way-out term taken out, the
/// Glossary at this cell is laid out 424 px tall inside the dialog's 368 px of room -- and
/// **nothing is squeezed**: `card-exit` is a full 44.0 px, its `Close` the whole 22.4 px of a
/// label. The dialog scrolls instead, so the control is drawn at y = 388 in a viewport that ends
/// at 384: **whole, and off the bottom of the window**. The scrolling is **Snora 0.76's RFC-159
/// R-1**: `snora::overlay::dialog` wraps the slot in `snora_interaction::scrolling_layer`
/// (`snora-0.77.0/src/overlay/dialog.rs:31-42`), which appears in that file from 0.76.0 and in no
/// release before it -- so this app met the change on the way to 0.77. So this test also asks whether the dialog has anything to scroll, and
/// a card that reserves the room it draws leaves it with none. The keys that card then takes are
/// §8's subject.
#[test]
fn a_card_reserves_room_for_the_way_out_it_draws() {
    // The cell both findings were in: the smallest window, the largest text.
    let window = iced::Size::new(800.0, 600.0);
    let zoom = 1.5;
    let mut findings: Vec<String> = Vec::new();
    let mut measured = 0;
    let mut ways_out = 0;
    for (name, fixture, open) in scenes() {
        for preset in [Preset::LightAaa, Preset::DarkAaa] {
            let at = Cell {
                name,
                preset,
                zoom,
                window,
            };
            let screen = scene(fixture, open, preset, zoom, window);
            let survey = screen.survey();
            // The way out is drawn as text, so a squeezed one is a text at no role's height.
            measured += role_sizes(&at, &survey, &mut findings, &app_tokens(preset));
            // **And the card fits the room the dialog gave it** (RFC 087 §4). From Snora 0.77
            // a card too tall for the dialog is not squeezed: the dialog scrolls it, and the way
            // out is laid out whole, below the window. The scroll area with no id is the
            // dialog's own (`harness::ScrollBox::id`), and a card that reserves its room leaves
            // it with nothing to scroll.
            if survey.card_frame.is_some() {
                for box_ in survey.scrollables.iter().filter(|box_| box_.id.is_none()) {
                    assert!(
                        !box_.scrolls(),
                        "{at}: the dialog scrolls the card -- {} px of card in {} px of room, so \
                         the card reserved less than it draws and the way out is below the window",
                        box_.content.height,
                        box_.bounds.height
                    );
                }
            }
            ways_out += survey
                .texts
                .iter()
                .filter(|text| {
                    // "Close" is a literal at its call site, not a `Say` -- noted in the
                    // request, left as it is.
                    text.content == "Close"
                        || text.content == crate::words::Say::ConfirmConfirm.template()
                })
                .count();
        }
    }
    assert!(
        findings.is_empty(),
        "{} text(s) laid out at no role's height, in the tightest cell:\n{}",
        findings.len(),
        findings.join("\n")
    );
    // **The test has to have seen a way out**, or it would pass on a tree that drew none.
    assert!(
        ways_out > 0,
        "no card in the tightest cell drew a way out, so nothing was measured"
    );
    assert!(measured > 50, "the tightest cell measured {measured} texts");
}

/// **Four rules, one survey per cell** (Handoff C §1).
///
/// Rule 2's sizes, rule 4's label fit, rule 5's targets and C2's key line all ask about **the
/// same rendered tree**. Each was its own test, and each laid the matrix's 208 cells out again:
/// four scenes built and four surveys taken where one of each would do. This builds each cell
/// once, surveys it once, and gives that survey to all four.
///
/// **Nothing measured changes.** Each rule keeps its own count, its own message and its own
/// record line, and the counts are the ones the four tests printed before
/// (`review-request-v1.md` §1): 8608 texts, 208 cells, 16 controls over 208 drawings, 3648 key
/// pairs.
///
/// **Every finding is collected rather than asserted where it is found.** One run now reports
/// every failing cell of every rule instead of stopping at the first, which is what made the
/// font-dependent findings of Handoff B's §6 tedious to chase: each needed its own round.
#[test]
fn the_tree_rules_over_one_survey_of_each_cell() {
    let mut texts = 0;
    let mut cells = 0;
    let mut controls = 0;
    let mut pairs = 0;
    let mut rule_2: Vec<String> = Vec::new();
    let mut rule_4: Vec<String> = Vec::new();
    let mut rule_5: Vec<String> = Vec::new();
    let mut c2: Vec<String> = Vec::new();
    for (name, fixture, open) in scenes() {
        for (preset, zoom, window) in harness::matrix() {
            let at = Cell {
                name,
                preset,
                zoom,
                window,
            };
            let screen = scene(fixture, open, preset, zoom, window);
            let survey = screen.survey();
            texts += role_sizes(&at, &survey, &mut rule_2, &app_tokens(preset));
            label_fit(&at, &screen, &survey, &mut rule_4);
            controls += targets(&at, &survey, &mut rule_5);
            pairs += key_pairs(&at, &survey, &screen, &mut c2);
            cells += 1;
        }
    }
    for (rule, found) in [
        ("rule 2", &rule_2),
        ("rule 4", &rule_4),
        ("rule 5", &rule_5),
        ("C2", &c2),
    ] {
        assert!(
            found.is_empty(),
            "{rule}: {} finding(s) over {cells} cells:\n{}",
            found.len(),
            found.join("\n")
        );
    }
    assert!(texts > 100, "the matrix measured {texts} texts");
    assert!(controls > 0, "the matrix found no control to measure");
    println!("rule 2: {texts} texts measured on the tree, every one at a role's size");
    println!("rule 4: {cells} cells of the matrix, every label whole and clear of the bar");
    println!(
        "rule 5: {controls} controls measured over {cells} drawings, every one at or above \
         {TARGET} px"
    );
    println!("C2: {pairs} key-and-action pairs measured, every one on one line");
}

// ---------------------------------------------------------------------------------------------
// Rule 1 — one design crate, and the views import only from it
// ---------------------------------------------------------------------------------------------

/// Every source file of this crate, with its path, for the source checks.
fn sources(crate_name: &str) -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates directory")
        .join(crate_name)
        .join("src");
    let mut files = Vec::new();
    let mut stack = vec![root];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && let Ok(text) = std::fs::read_to_string(&path)
            {
                files.push((path.display().to_string(), text));
            }
        }
    }
    assert!(!files.is_empty(), "the source check found no files to read");
    files
}

/// **Every source of the two GUI crates**, each labelled the way a reader would name it.
///
/// `src/...` is this crate's, `design/src/...` the design crate's, so a finding names a file
/// someone can open rather than an absolute path that differs on every machine. Built on
/// [`sources`], so both trees are read whole -- a rule that reads a hand-written list of files
/// stops holding the file added after it (RFC 092 decision 3's own lesson, one level up: a rule
/// that held the cards missed the control labels).
fn every_gui_source() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (crate_name, label) in [("stikk-gui", "src"), ("stikk-gui-design", "design/src")] {
        for (path, text) in sources(crate_name) {
            out.push((source_label(label, &path), text));
        }
    }
    out
}

/// **One source named the way a reader would write it**, from the absolute path the file system
/// gave: the crate tree's label, then the part of the path below `src/`.
///
/// **The separator is this function's whole reason to exist.** [`sources`] reports a
/// `Path::display` string, which is `\` on Windows and `/` everywhere else, so a split on
/// `/src/` finds nothing there and the label becomes
/// `design/src/D:\a\stikk\stikk\crates\stikk-gui-design\src\text.rs` -- a name no rule's
/// list can match. The rule above it then reported the two sites that set the design crate's
/// default as sites that break it, and `writing::no_text_asks_for_a_wrapping_but_the_sites_\
/// decision_3_names` failed on the Windows runner alone (`f8d7ed8`, 2026-12-31) while passing on
/// this machine and on two of CI's three. A rule whose subject is named by a path is a rule that
/// has to spell the path one way.
fn source_label(label: &str, path: &str) -> String {
    let path = path.replace('\\', "/");
    let tail = path
        .rsplit_once("/src/")
        .map(|(_, tail)| tail.to_string())
        .unwrap_or(path);
    format!("{label}/{tail}")
}

/// **The run that fails it**: the same two paths, as the two platforms' file systems write them.
///
/// The Windows one is the path the runner actually reported, and before [`source_label`] this
/// assertion is the one that fails -- a label with a drive letter in it, which no list of files
/// can match.
#[test]
fn a_source_is_named_the_same_way_whatever_wrote_its_path() {
    assert_eq!(
        source_label(
            "design/src",
            "/home/x/stikk/crates/stikk-gui-design/src/text.rs"
        ),
        "design/src/text.rs",
        "the path a unix file system writes"
    );
    assert_eq!(
        source_label(
            "src",
            r"D:\a\stikk\stikk\crates\stikk-gui\src\view\bundle.rs"
        ),
        "src/view/bundle.rs",
        "and the one the Windows runner writes, down to the drive letter"
    );
    assert_eq!(
        source_label("src", r"D:\a\stikk\stikk\crates\stikk-gui\src\card.rs"),
        "src/card.rs",
        "a file at the top of the tree, which has no directory to hide a separator in"
    );
}

/// **The views**: the files that draw, which are what rules 1 and 13 are about.
///
/// The measuring instruments are not views — [`crate::harness`] reads Snora's own contrast
/// utilities to measure pixels, and could not do its job without them — and neither are the
/// records. Naming the views rather than excluding the rest is the honest shape: a new drawing
/// file has to be added here, and a reviewer sees the list.
fn views() -> Vec<(String, String)> {
    const DRAWS: &[&str] = &[
        "shell.rs",
        "card.rs",
        "view.rs",
        "facts.rs",
        "orientation.rs",
        "history.rs",
        // The nine reading screens (§4).
        "changes.rs",
        "queue.rs",
        "block.rs",
        "patch.rs",
        "compare.rs",
        "merge.rs",
        "bundle.rs",
        "trust.rs",
        "verify.rs",
    ];
    let files: Vec<(String, String)> = sources("stikk-gui")
        .into_iter()
        .filter(|(path, _)| DRAWS.iter().any(|name| path.ends_with(name)))
        .collect();
    assert_eq!(
        files.len(),
        DRAWS.len(),
        "every view in the list was found: {:?}",
        files.iter().map(|(path, _)| path).collect::<Vec<_>>()
    );
    files
}

/// A line of code, with the comments and the string literals taken out.
///
/// **A source check that reads prose finds the rule's own documentation** and reports the file
/// that explains the rule as the file that breaks it — which is how a name scan earns its
/// reputation. Only code is checked.
fn code_lines(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("#!") {
            continue;
        }
        let code = match line.split_once("//") {
            Some((before, _)) => before,
            None => line,
        };
        // Drop every double-quoted literal, so a template's own words are not read as code.
        let mut kept = String::with_capacity(code.len());
        let mut inside = false;
        let mut escaped = false;
        for ch in code.chars() {
            match (inside, ch) {
                (true, '\\') if !escaped => escaped = true,
                (true, '"') if !escaped => inside = false,
                (true, _) => escaped = false,
                (false, '"') => inside = true,
                (false, _) => kept.push(ch),
            }
        }
        out.push((at + 1, kept));
    }
    out
}

/// **Rule 1's check:** the views name no `snora::design` path and no `iced::Color`.
///
/// It is a name scan, kept because it is cheap, and it does not prove the sizes — rule 2's H test
/// does that, on the rendered tree.
#[test]
fn no_view_names_snora_design_or_iced_colour() {
    let mut found = Vec::new();
    for (path, text) in views() {
        for (at, line) in code_lines(&text) {
            for banned in ["snora::design", "iced::Color"] {
                if line.contains(banned) {
                    found.push(format!("{path}:{at}: {banned}"));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a view reached past the design crate:\n{}",
        found.join("\n")
    );
}

/// **Decision 2's source check: the writing direction is named in one place.**
///
/// `snora::LayoutDirection::Ltr` and `Rtl` may be written in `stikk_gui_design::direction` and
/// nowhere else in either GUI crate. Snora wants the direction at `design::control`,
/// `snora::control`, `design::checkbox` and `AppLayout`, and until 0.77 the checkbox named its own
/// (`style.rs`): a second place to find when the right-to-left stage comes, which rule 13 asks to be
/// one.
///
/// **A name scan, over code and not comments**, like rule 1's: [`code_lines`] drops `//` lines and
/// double-quoted literals, so the doc that explains the function is not read as a call.
///
/// **The run that fails it** is `fails-without.sh`'s section 2 case: the variant written back at the
/// checkbox's call, where this scan finds two hits and names the second.
#[test]
fn rfc087_the_writing_direction_is_named_in_one_place() {
    const THE_ONE_PLACE: &str = "stikk-gui-design/src/style.rs";
    let mut found = Vec::new();
    for crate_name in ["stikk-gui", "stikk-gui-design"] {
        for (path, text) in sources(crate_name) {
            for (at, line) in code_lines(&text) {
                if line.contains("LayoutDirection::Ltr") || line.contains("LayoutDirection::Rtl") {
                    found.push((path.replace('\\', "/"), at, line.trim().to_string()));
                }
            }
        }
    }
    let named: Vec<String> = found
        .iter()
        .map(|(path, at, line)| format!("{path}:{at}: {line}"))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "the direction is named once, in {THE_ONE_PLACE}:\n{}",
        named.join("\n")
    );
    assert!(
        found[0].0.ends_with(THE_ONE_PLACE),
        "and that one place is {THE_ONE_PLACE}, not {}",
        found[0].0
    );
    // **And it is the function, not a call inside that file**: `direction()` answers the variant,
    // and a second use in the same file would pass the count above only by replacing the first.
    assert!(
        found[0].2.starts_with("snora::LayoutDirection::"),
        "the one hit is the function's own answer: {}",
        found[0].2
    );
    println!(
        "RFC 087 decision 2 RECORD -- the direction is named once: {}",
        named[0]
    );
}

/// **The run that fails rule 1's check**: the same scan over a file that does name one.
///
/// Without this, a scan that silently matched nothing would pass for ever.
#[test]
fn the_rule_1_check_catches_a_file_that_names_them() {
    let offending = "use snora::design::Tokens;\nlet c = iced::Color::WHITE;\n";
    let hits: Vec<_> = code_lines(offending)
        .into_iter()
        .filter(|(_, line)| line.contains("snora::design") || line.contains("iced::Color"))
        .collect();
    assert_eq!(hits.len(), 2, "both are found: {hits:?}");
    // And the comments and literals it must *not* read:
    let innocent = "// snora::design is the design crate's own\nlet s = \"iced::Color\";\n";
    let misses: Vec<_> = code_lines(innocent)
        .into_iter()
        .filter(|(_, line)| line.contains("snora::design") || line.contains("iced::Color"))
        .collect();
    assert!(
        misses.is_empty(),
        "a comment and a string literal are not code: {misses:?}"
    );
}

/// **Rule 2's name check:** the design crate exposes no Semibold weight.
///
/// Stated as a name check, as the rule does. Noto Sans CJK has no SemiBold, so Japanese would fall
/// back to a serif face (knotra paid a release for this).
#[test]
fn the_design_crate_names_no_semibold_weight() {
    let mut found = Vec::new();
    for (path, text) in sources("stikk-gui-design") {
        for (at, line) in code_lines(&text) {
            let flattened = line.replace(' ', "").to_lowercase();
            if flattened.contains("semibold") || flattened.contains("weight::medium") {
                found.push(format!("{path}:{at}"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "a weight between Regular and Bold is named:\n{}",
        found.join("\n")
    );
}

/// **Rule 10's name check:** the design crate exposes no animation or shadow token beyond the one
/// that marks a floating card, which is Snora's own and applied by its renderer.
#[test]
fn the_design_crate_names_no_animation_or_extra_shadow_token() {
    let mut found = Vec::new();
    for (path, text) in sources("stikk-gui-design") {
        for (at, line) in code_lines(&text) {
            let flattened = line.replace(' ', "").to_lowercase();
            for banned in ["animation", "transition", "easing", "duration"] {
                if flattened.contains(banned) {
                    found.push(format!("{path}:{at}: {banned}"));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "an animation token is named:\n{}",
        found.join("\n")
    );
}

/// **Rule 13's check:** no view formats a user-facing string except through a template.
///
/// `format!` in a view is what the check looks for. The template table's own `fill` is the one
/// place that formats a sentence, and the records and the state log are not user-facing.
#[test]
fn no_view_formats_a_user_facing_string_except_through_a_template() {
    let mut found = Vec::new();
    for (path, text) in views() {
        for (at, line) in code_lines(&text) {
            if line.contains("format!") {
                found.push(format!("{path}:{at}"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "a sentence is assembled outside the template table:\n{}",
        found.join("\n")
    );
}

// ---------------------------------------------------------------------------------------------
// Rule 2 — every text has a role size, measured on the rendered tree
// ---------------------------------------------------------------------------------------------

/// **The tokens this app draws with**, for a preset -- the shipped configuration, every override
/// on. What a rule measures the drawing against comes from here, so the rule and the window read
/// one table (RFC 087 F14).
fn app_tokens(preset: Preset) -> stikk_gui_design::Tokens {
    stikk_gui_design::tokens(preset, harness::stikk_overrides())
}

/// Every role's line height: the height one line of that role is laid out at.
///
/// **Read from the tokens this app draws with, not from `Typography::default_roles()`** (RFC 087
/// F14, review v4 §2.2). Snora's own `label` role is 14 px and stikk's
/// [`Overrides::label_is_body`](stikk_gui_design::Overrides::label_is_body) sets it to `body`'s, so
/// a table built from Snora's defaults would hold the app's own controls to a size the app does not
/// draw: measured, the palette's hint is laid out 20.80 px on this tree and 18.20 px with the
/// override off, and a default-roles table says 18.20 for both.
fn role_line_heights(tokens: &stikk_gui_design::Tokens) -> Vec<(f32, &'static str)> {
    let typography = tokens.typography;
    vec![
        (
            typography.body_small.size * typography.body_small.line_height,
            "meta",
        ),
        (typography.body.size * typography.body.line_height, "body"),
        (
            typography.title.size * typography.title.line_height,
            "title",
        ),
        (
            typography.heading.size * typography.heading.line_height,
            "heading",
        ),
        // **The texts in the app the window does not lay out itself**: a form control's own label
        // and a text field's own text. `snora::design::checkbox` draws its label through its skin
        // (`snora-widgets-0.77.0/src/form.rs`, `Skin::label`) and `snora::design::text_input`
        // draws its text and hint through the same kind of skin, both at the **label** role's
        // size, leaving the leading to iced's default -- so the height is that size times
        // `LineHeight::default()`, and not the role's own line height as every text this app
        // writes is. Taken from iced here rather than written as a number, so a change in either
        // library moves this with it.
        //
        // **It stays a row of its own after F14**, because it is still not body's line: with the
        // label role at body's 16 px, iced's default leading makes 20.80 px where body's own line
        // is 22.40. Measured on this tree; the seal's consent label and the palette's hint are
        // both laid out at 20.80.
        //
        // Two cards have one: the seal's consent (decision 5: that one act is a tick and not a
        // press), whose label is the catalog's own words, and the palette, whose field is Snora's
        // (RFC 087 §5).
        (
            iced::widget::text::LineHeight::default()
                .to_absolute(typography.label.size.into())
                .0,
            "the form control's label",
        ),
    ]
}

/// **Snora's own mark, as it announces itself.** `MarkGlyph::Tick` draws `U+10FD00` from
/// `snora-marks`, the font bundled in `snora-interaction`, and tells every operation the `U+2713`
/// it drew before Snora 0.69 (`snora-interaction-0.72.0/src/em.rs`, `MarkGlyph::characters`) -- so
/// this is the content a survey of the rendered tree finds where a ticked box is drawn.
const SNORAS_TICK: &str = "\u{2713}";

/// Which role a laid-out text's height belongs to: its height is a whole number of that role's
/// lines.
fn role_of(height: f32, tokens: &stikk_gui_design::Tokens) -> Option<&'static str> {
    role_line_heights(tokens)
        .into_iter()
        .find_map(|(line, name)| {
            let lines = (height / line).round();
            (lines >= 1.0 && (height - lines * line).abs() <= 0.1).then_some(name)
        })
}

/// **Rule 2, H:** every text in the rendered tree of every screen, at every zoom, has a size from
/// the role table. Held by [`the_tree_rules_over_one_survey_of_each_cell`].
///
/// **Measured on the tree, not by scanning names.** A text's laid-out height is its role's size
/// times its line height, once per line, which is a fact about what was drawn and not about what
/// the source says. knotra's 212 hand-written size sites had only a name scan, and a name scan
/// cannot see a size composed at run time.
fn role_sizes(
    at: &Cell,
    survey: &harness::Survey,
    findings: &mut Vec<String>,
    tokens: &stikk_gui_design::Tokens,
) -> usize {
    let mut measured = 0;
    for text in &survey.texts {
        if text.content.trim().is_empty() {
            continue;
        }
        // **A control's own mark is not a text role of this app** (RFC 085 §2). The tick inside a
        // ticked box is a glyph of Snora's own font, laid out by that font's metrics -- 17.5 px
        // for a 14 px mark, which is a whole number of no role's line -- and it carries no words:
        // it is the control's state, drawn. This app writes no mark of its own
        // (`no_words_of_this_apps_own_are_snoras_mark`, so the skip can hide nothing), and what a
        // reader can see of the mark is measured against the square it marks by
        // `rfc085_the_consents_tick_is_drawn_inside_its_own_square`.
        if text.content.trim() == SNORAS_TICK {
            continue;
        }
        // **And neither is the slash an unavailable control draws** (RFC 087, review v1 ruling 2).
        // It is laid out by the mark font's metrics too -- 17.5 px, a whole number of no role's
        // line -- and `a_controls_own_mark` knows it by the two boxes the drawing names rather
        // than by the character, so a `/` written anywhere else still answers to this rule.
        if a_controls_own_mark(text.bounds, &survey.unavailable, &survey.labels) {
            continue;
        }
        measured += 1;
        if role_of(text.bounds.height, tokens).is_none() {
            findings.push(format!(
                "{at}: {:?} was laid out {} high, which is no role's line height ({:?})",
                text.content,
                text.bounds.height,
                role_line_heights(tokens),
            ));
        }
    }
    measured
}

/// **The run that fails both rules' exception** (RFC 087, review v1 ruling 2): the same glyph,
/// written where this app writes a text.
///
/// A control's own mark is passed over by rule 2 and held to the mark floor by rule 3, and both
/// know it by the two boxes the drawing names -- never by the character. So the measurement that
/// says the exception is narrow is the same `/`, at the same laid-out height, **outside** an
/// unavailable control: rule 2 reports it as belonging to no role, and rule 3 holds it to the
/// content floor rather than the mark's.
///
/// Had either known the mark by its character, both of these would have been passed over too, and
/// a `/` this app wrote in a card's body -- a path, a ref name split across a line -- would have
/// been outside every rule it belongs to.
#[test]
fn a_slash_this_app_writes_is_still_a_text() {
    let at = Cell {
        name: "a drawing made for this measurement",
        preset: Preset::LightAaa,
        zoom: 1.0,
        window: iced::Size::new(1280.0, 720.0),
    };
    // **The mark's own geometry, as the window draws it** (measured): a 13.5 x 17.5 text inside an
    // unavailable control's 17.5 px mark slot, with the control's label beside it.
    let control = Rectangle {
        x: 100.0,
        y: 100.0,
        width: 120.0,
        height: 44.0,
    };
    let label = Rectangle {
        x: 130.0,
        y: 111.0,
        width: 61.0,
        height: 22.4,
    };
    let slash = Rectangle {
        x: 112.0,
        y: 113.0,
        width: 13.5,
        height: 17.5,
    };
    // The same glyph in a card's body, which no control holds.
    let in_the_body = Rectangle { y: 400.0, ..slash };
    let text = |content: &str, bounds: Rectangle| harness::TextBox {
        content: content.to_string(),
        bounds,
        visible_bounds: Some(bounds),
    };
    let survey = harness::Survey {
        texts: vec![
            text("/", slash),
            text("Confirm", label),
            text("/", in_the_body),
        ],
        unavailable: vec![control],
        labels: vec![label],
        ..harness::Survey::default()
    };

    // **Rule 2:** the mark is passed over, and the one in the body is not.
    let mut findings = Vec::new();
    let measured = role_sizes(&at, &survey, &mut findings, &app_tokens(at.preset));
    assert_eq!(
        measured, 2,
        "the label and the body's slash were measured, the mark was not: {findings:#?}"
    );
    assert_eq!(findings.len(), 1, "one finding: {findings:#?}");
    assert!(
        findings[0].contains("17.5") && findings[0].contains("no role's line height"),
        "and it is the slash in the body, by its height: {:?}",
        findings[0]
    );

    // **Rule 3:** the mark answers to the mark floor, the body's slash to the content floor, and
    // the label between them.
    let preset = Preset::LightAaa;
    assert_eq!(
        floor_in(slash, &survey, preset),
        stikk_gui_design::mark_floor(false),
        "the mark"
    );
    assert_eq!(
        floor_in(in_the_body, &survey, preset),
        stikk_gui_design::text_floor(),
        "the same glyph in the body"
    );
    assert_eq!(
        floor_in(label, &survey, preset),
        stikk_gui_design::label_floor(false),
        "the control's own label"
    );
    println!(
        "RFC 087 ruling 2: the mark is held at {} : 1 and passed over by rule 2; the same glyph in \
         a card's body is held at {} : 1 and reported by rule 2 ({})",
        stikk_gui_design::mark_floor(false),
        stikk_gui_design::text_floor(),
        findings[0]
    );
}

// ---------------------------------------------------------------------------------------------
// Rule 3 — the contrast floors, from the rendered pixels
// ---------------------------------------------------------------------------------------------

/// **Rule 3, H:** every text, in every preset, measured **from the rendered pixels**, meets its
/// own floor.
///
/// The measurement is the extreme pair of luminances inside a text's own rectangle: a glyph's core
/// is drawn at full coverage in the text's colour, and the rest of the rectangle is the surface
/// behind it.
///
/// **Two floors, as rule 3's table has two rows:** content text at 7 : 1, and a label — a text
/// inside a control — at 4.5 : 1, both one step higher in the high-contrast presets. Which a text
/// is comes from the tree: a label is one whose box is inside a control's.
///
/// **Only a text that is wholly on screen is measured.** A row clipped at the fold of a scrolling
/// card shows a sliver of itself — 1.3 px of a 22.4 px line, measured — and a sliver holds no
/// glyph to measure, so it would read as 1 : 1 and say nothing about the colours.
#[test]
fn every_text_meets_the_contrast_floor() {
    let mut worst = f32::INFINITY;
    let mut worst_where = String::new();
    let mut measured = 0;
    let mut covered = 0;
    let mut outside = 0;
    for (name, fixture, open) in scenes() {
        for preset in Preset::every() {
            let zoom = 1.0;
            let window = harness::WINDOW;
            let screen = scene(fixture, open, preset, zoom, window);
            let mode = harness::desktop_of(preset);
            let settings = harness::drawing(preset);
            let picture = harness::picture(
                fixture,
                &settings,
                harness::logical(window, zoom),
                mode,
                open,
            );
            // **A card dims the page behind it** (rule 10's scrim, knotra's RFC-034 lesson), so
            // what is behind one is not content a user is reading and is not held to a floor.
            // When a card is open, the measurement stays inside its frame.
            let survey = screen.survey();
            // **What the screen draws without its card** (rule 10's scrim), so the measurement
            // can leave it alone: a text behind a card is dimmed on purpose, and a dimmed text is
            // not one a reader is meant to read.
            //
            // **Asking the screen what it drew, rather than asking the card's frame to contain
            // it.** The frame is a rectangle, and whether a text of the page falls inside one
            // depends on the font and on where the card happens to sit: C1 moved every card back
            // to the middle of the window, and `ubuntu-latest` — in DejaVu Sans, which this
            // machine has not got as its system font — then measured History's `a rollback
            // block` at **5.06 : 1** under the scrim. The same instrument rule 4's bar check was
            // given after Windows caught it twice.
            let behind: Vec<(String, Rectangle)> = screen
                .texts_drawn_with(crate::shell::Draws {
                    dialog: false,
                    ..crate::shell::Draws::shipped()
                })
                .into_iter()
                .map(|text| (text.content, text.bounds))
                .collect();
            let a_card_is_open = screen.stikk().app().top_card().is_some();
            for text in &survey.texts {
                if text.content.trim().is_empty() {
                    continue;
                }
                let Some(area) = text.visible_bounds else {
                    continue;
                };
                if !covers(area, text.bounds) {
                    continue;
                }
                // **When a card is open, only what is inside its own frame is content**
                // (rule 10's scrim). Overlapping was not enough, and the difference is a text
                // that straddles the card's edge: part of it is painted over and part of it is
                // the dimmed page, so its rectangle holds both and the measurement is of
                // neither. Measured on GitHub's macOS runner, 2026-11-29 — where Helvetica Neue
                // put Orientation's `signing` row across that edge and it read **2.25 : 1**,
                // which is the scrim doing its job and not a mark anyone is meant to read.
                //
                // Whether a text straddles that edge depends on the font, so a guard that is
                // right only for the font on this machine is not a guard. Containment does not
                // depend on it.
                if a_card_is_open
                    && behind.iter().any(|(content, bounds)| {
                        content == &text.content && same_place(*bounds, text.bounds)
                    })
                {
                    outside += 1;
                    continue;
                }
                // **Nothing was drawn here.** A card is opaque, so a text of the screen beneath it
                // is not painted at all and its rectangle is one flat colour. There is nothing to
                // measure, and the same text is measured in the scenes with no card over it.
                if picture.colours_in(area).len() <= 1 {
                    covered += 1;
                    continue;
                }
                // **Which floor this text answers to is read from the tree** (`floor_in`):
                // a control's own mark, a label, or content.
                let floor = floor_in(text.bounds, &survey, preset);
                let Some(ratio) = picture.contrast_in(area) else {
                    continue;
                };
                measured += 1;
                if ratio < worst {
                    worst = ratio;
                    worst_where = format!("{name}/{}: {:?}", preset.name(), text.content);
                }
                assert!(
                    ratio >= floor,
                    "{name} at {}: {:?} was drawn at {ratio:.2} : 1, below {floor} : 1",
                    preset.name(),
                    text.content,
                );
            }
        }
    }
    println!(
        "rule 3: {measured} texts measured from the pixels; the worst was {worst:.2} : 1 \
         ({worst_where}). {outside} more were outside an open card's own frame and {covered} \
         were behind it and drawn nowhere; both are measured in the scenes with no card."
    );
    assert!(measured > 100, "the suite measured {measured} texts");
}

/// Which of rule 3's two floors a text is held to.
///
/// **The numbers are the design crate's**, not this file's: rule 3's floors used to be two
/// constants here as well as two functions there, which is exactly the drift one design crate
/// exists to prevent.
fn floor_for(is_label: bool, preset: Preset) -> f32 {
    if is_label {
        stikk_gui_design::label_floor(preset.is_high_contrast())
    } else {
        stikk_gui_design::text_floor()
    }
}

/// **A control's own mark, known by where it is** (RFC 087, review v1 ruling 2): a text drawn
/// inside a control this app drew as unavailable that is **not** the label this app gave that
/// control.
///
/// Snora 0.77 draws a slash across an unavailable control, cut out of the edge's colour, or out of
/// the fill where the style keeps one (`snora-interaction-0.77.0/src/slash_face.rs:103`), and the
/// rendered tree reports it as a text of its own -- `"/"`, 13.5 x 17.5 inside the control's 17.5 px
/// mark slot (measured). It is the control's state drawn, not a word anyone wrote, so rule 3 holds
/// it at the **mark floor** (a mark is a mark) and rule 2 gives it **no role**, exactly as a line
/// or a focus ring has none.
///
/// **By structure, never by the character.** The two boxes that decide this are both named by the
/// drawing -- [`crate::CARD_CONFIRM_UNAVAILABLE`] around the control and
/// [`stikk_gui_design::CONTROL_LABEL`] around the label -- so a `/` this app writes in a card's
/// body is inside neither and stays a text, held to the content floor and to a role. Knowing the
/// mark by its character would have passed over that one too, which is a weaker rule for
/// everything else in exchange for one glyph's exception
/// (`a_slash_this_app_writes_is_still_a_text`).
fn a_controls_own_mark(text: Rectangle, unavailable: &[Rectangle], labels: &[Rectangle]) -> bool {
    unavailable.iter().any(|control| covers(*control, text))
        && !labels.iter().any(|label| covers(*label, text))
}

/// **Which floor rule 3 holds a text in this drawing to, read from the tree.**
///
/// Three rows: a control's own mark at the mark floor ([`a_controls_own_mark`]), a label -- a text
/// inside a control -- at the label floor, and everything else at the content floor.
///
/// **An unavailable control's label is still a label** (rule 3's own table: *a text inside a
/// control*). It is in no list the keyboard can reach, because a control with no `on_press`
/// reports no box of its own, so the drawing names its box instead
/// ([`crate::CARD_CONFIRM_UNAVAILABLE`]). Without this the seal's consent -- the first card in the
/// app to draw a control that cannot be pressed -- held `"Confirm"` to the content floor and read
/// 5.27 : 1 against the fill its own style chose for the label floor (measured, 2026-12-05).
fn floor_in(text: Rectangle, survey: &harness::Survey, preset: Preset) -> f32 {
    if a_controls_own_mark(text, &survey.unavailable, &survey.labels) {
        return stikk_gui_design::mark_floor(preset.is_high_contrast());
    }
    let is_label = survey
        .controls
        .iter()
        .map(|control| control.bounds)
        .chain(survey.unavailable.iter().copied())
        .any(|control| covers(control, text));
    floor_for(is_label, preset)
}

// ---------------------------------------------------------------------------------------------
// Rule 3 — the unavailable-control overrides, and the run that fails without them
// ---------------------------------------------------------------------------------------------

/// Every text in the specimen, with the contrast it was drawn at and **the floor it answers to**
/// -- a control's own mark at the mark floor, a label at the label floor
/// ([`a_controls_own_mark`]).
fn specimen_contrasts(
    preset: Preset,
    overrides: stikk_gui_design::Overrides,
) -> Vec<(String, f32, f32)> {
    let size = iced::Size::new(420.0, 360.0);
    let mut texts: Vec<TextBox> = Vec::new();
    // The two boxes the drawing names, as the specimen draws them: the control it draws
    // unavailable, and the label this app gave each control.
    let mut unavailable: Vec<Rectangle> = Vec::new();
    let mut labels: Vec<Rectangle> = Vec::new();
    {
        // The guard is dropped with this block, before the picture is taken: the harness's lock is
        // not re-entrant, and `picture_of_specimen` takes it for itself.
        let _one_at_a_time = harness::rendering_for_a_specimen();
        let wanted = iced::widget::Id::from(crate::CARD_CONFIRM_UNAVAILABLE);
        let control_label = iced::widget::Id::from(stikk_gui_design::CONTROL_LABEL);
        let collect = |candidate: iced_test::selector::Candidate<'_>| -> Option<()> {
            match candidate {
                iced_test::selector::Candidate::Text {
                    bounds,
                    visible_bounds,
                    content,
                    ..
                } => texts.push(TextBox {
                    content: content.to_string(),
                    bounds,
                    visible_bounds,
                }),
                iced_test::selector::Candidate::Container {
                    id: Some(id),
                    bounds,
                    ..
                } if *id == wanted => unavailable.push(bounds),
                iced_test::selector::Candidate::Container {
                    id: Some(id),
                    bounds,
                    ..
                } if *id == control_label => labels.push(bounds),
                _ => {}
            }
            None
        };
        let mut simulator = iced_test::Simulator::with_size(
            iced::Settings::default(),
            size,
            harness::specimen(preset, overrides),
        );
        let _ = simulator.find(collect);
    }
    let picture = harness::picture_of_specimen(harness::Spec { preset, overrides }, size);
    texts
        .into_iter()
        .filter_map(|text| {
            let area = text.visible_bounds?;
            let ratio = picture.contrast_in(area)?;
            // **A control's own mark answers to the mark floor, a label to the label floor.**
            // Every text the specimen draws is inside one of its controls, so there is no content
            // row here.
            let floor = if a_controls_own_mark(text.bounds, &unavailable, &labels) {
                stikk_gui_design::mark_floor(preset.is_high_contrast())
            } else {
                floor_for(true, preset)
            };
            Some((text.content, ratio, floor))
        })
        .collect()
}

/// **Rule 3's unavailable floors:** an unavailable control's label meets 4.5 : 1 and its outline
/// 3 : 1 — 7 : 1 and 4.5 : 1 in the high-contrast presets — and it keeps its shape.
///
/// **From Snora 0.77 this guards Snora's own look** (RFC 087 decision 3): stikk drew its own
/// unavailable style until `rfc087_snoras_disabled_buttons_meet_stikks_floors` measured Snora's at
/// or above every floor in all 80 cells, and `Overrides::disabled_contrast` went with it. So there
/// is no switch left to turn: **the failing run is a drawing**, the faded look Snora 0.72 drew, put
/// back by `fails-without.sh`'s *the disabled look is faded again* case — it multiplies every alpha
/// of Snora's disabled style by 0.45, as `disabled_alpha` did
/// (`snora-style-0.72.0/src/button.rs:74`), and this test fails on it. The report names the run.
#[test]
fn an_unavailable_control_stays_readable() {
    for preset in Preset::every() {
        let overrides = harness::stikk_overrides();
        for (label, ratio, floor) in specimen_contrasts(preset, overrides) {
            assert!(
                ratio >= floor,
                "{}: {label:?} was drawn at {ratio:.2} : 1, below {floor} : 1",
                preset.name()
            );
        }
        println!(
            "rule 3, {}: {:?}",
            preset.name(),
            specimen_contrasts(preset, overrides)
                .into_iter()
                .map(|(label, ratio, floor)| format!("{label} {ratio:.2} (floor {floor})"))
                .collect::<Vec<_>>()
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Rule 4 — every label fully visible, and clear of the scrollbar's own rectangle
// ---------------------------------------------------------------------------------------------

/// How wide iced's own scrollbar is, with no spacing: `Scrollbar::default()`'s `width` plus twice
/// its `margin` (`iced_widget-0.14.2/src/scrollable.rs:330-340`).
const BAR_WIDTH: f32 = 10.0;

/// **Every scrolling surface that has not reserved its bar's room** (rule 4's own words).
///
/// The deterministic half of the guard, and the one the failing run asserts: with
/// `Scrollbar::spacing` set, `Scrollable::layout` gives its content
/// `width - (bar + 2 × margin + spacing)` and the bar sits beside the text; with `spacing: None`
/// it falls through to `layout(0.0, 0.0)` and the content is given the **whole** width, bar strip
/// included, so the bar is painted over whatever lands there
/// (`iced_widget-0.14.2/src/scrollable.rs:474-534`; RFC 065 M5 measured it covering the end of a
/// line at 200 %).
///
/// Whether a glyph happens to land in that strip depends on where the wrap falls — measured, it
/// can miss by a glyph's width — so the geometry is what is asserted, and the text check below is
/// the second line.
fn surfaces_not_reserving_the_bar(survey: &harness::Survey) -> Vec<String> {
    survey
        .scrolling()
        .into_iter()
        .filter(|scrollable| scrollable.content.width > scrollable.bounds.width - BAR_WIDTH + 0.1)
        .map(|scrollable| {
            format!(
                "a scrolling surface {} wide gave its content {} of it, leaving nothing for the \
                 {BAR_WIDTH} px bar",
                scrollable.bounds.width, scrollable.content.width
            )
        })
        .collect()
}

/// Every label that runs into a scrollable's own bar, or is cut off.
fn labels_in_the_bar(survey: &harness::Survey, behind: &[(String, Rectangle)]) -> Vec<String> {
    // **Each bar, with the area whose text it can actually cover.** A scrollable's bar can only
    // be painted over that scrollable's own content; a label somewhere else on the screen that
    // happens to share those coordinates is behind or beside it, not under it. The first version
    // of this check compared every text against every bar, and the key line — which sits in the
    // footer, behind the card — came out as running under the card's bar at 800 × 600.
    let bars: Vec<(Rectangle, Rectangle)> = survey
        .scrolling()
        .into_iter()
        .map(|scrollable| {
            (
                scrollable.bounds,
                Rectangle {
                    x: scrollable.bounds.x + scrollable.bounds.width - BAR_WIDTH,
                    y: scrollable.bounds.y,
                    width: BAR_WIDTH,
                    height: scrollable.bounds.height,
                },
            )
        })
        .collect();
    let mut found = Vec::new();
    for text in &survey.texts {
        if text.content.trim().is_empty() {
            continue;
        }
        // **Nothing was drawn here.** A card is opaque, so a text of the screen beneath it is not
        // painted at all, and asking whether a bar covers it is asking about something that is
        // not on the screen. The picture is the only thing that can tell a covered text from a
        // drawn one: the tree gives both the same rectangle, because iced models clipping and not
        // occlusion. Measured: at 800 x 600 at 150 % the key line sits behind the Glossary, and
        // the first version of this guard reported it as running under the card's own bar.
        // **Not on the window at all**: a text the screen draws under an opaque card. Asking
        // whether a bar covers it is asking about something that is not there.
        if behind
            .iter()
            .any(|(content, bounds)| *content == text.content && *bounds == text.bounds)
        {
            continue;
        }
        // **Cut off across the line**: the layout gave it a width the window does not show.
        //
        // Only across the line, because **a card is scrolled**: a row below the fold has no
        // visible bounds at all, and that is what the scrollable is for. What rule 4 forbids is a
        // label whose *words* are cut — which in a window that never shrinks a text means its
        // width — and a label the bar is painted over, which is the next check.
        if let Some(visible) = text.visible_bounds
            && visible.width + 0.1 < text.bounds.width
        {
            found.push(format!(
                "{:?} is cut across the line: laid out {} wide, {} shown",
                text.content, text.bounds.width, visible.width
            ));
        }
        // **Under the bar**: `visible_bounds` passes a glyph the bar is painted over (RFC 065 M5),
        // so the comparison is against the bar's own rectangle.
        //
        // **And the text has to be inside that scrollable to be under its bar.** A bar is painted
        // over its own scrollable's content and nothing else, so a text that merely shares those
        // coordinates — one on the page behind an opaque card, say — is beside or behind it.
        // Measured, 2026-11-29: the three zoom entries made the key line one row taller, the body
        // below it wrapped a line differently, and Orientation's `drawing` row then ended **0.34
        // px** inside the Glossary's bar at `hc_light` 1280 × 720. It is behind the card there and
        // drawn nowhere near the bar. Containment is what tells the two apart; the picture cannot,
        // because that text runs well outside the card and so is not one flat colour.
        for (content, bar) in &bars {
            if text
                .visible_bounds
                .is_some_and(|visible| under_the_bar(text.bounds, visible, *content, *bar))
            {
                found.push(format!(
                    "{:?} runs under the scrollbar: text {:?}, bar {:?}",
                    text.content, text.bounds, bar
                ));
            }
        }
    }
    found
}

/// **Whether a scrollable's bar is painted over this text**: the text is inside that scrollable's
/// own area, and its laid-out rectangle reaches the bar's strip.
///
/// Both halves are needed. Without the overlap a text beside the bar would be reported; without
/// the containment a text that merely shares the coordinates — one on the page behind an opaque
/// card — would be. `the_bar_check_needs_the_text_to_be_inside_that_scrollable` puts both to the
/// measured case.
fn under_the_bar(
    bounds: Rectangle,
    visible: Rectangle,
    scrollable: Rectangle,
    bar: Rectangle,
) -> bool {
    covers(scrollable, visible) && overlaps(bounds, bar)
}

/// **The run that fails the bar check**, on the numbers it was measured with (2026-11-29).
///
/// Orientation's `drawing` row at `hc_light` 1280 × 720, which ends **0.34 px** inside the
/// Glossary's own bar while being behind the card: reported by the check as it was, and not
/// reported once the text has to be inside the scrollable whose bar it is. The same rectangle moved
/// into the card's own scrolling surface still is.
#[test]
fn the_bar_check_needs_the_text_to_be_inside_that_scrollable() {
    let behind = Rectangle {
        x: 12.0,
        y: 470.8,
        width: 541.856,
        height: 18.9,
    };
    let bar = Rectangle {
        x: 553.52,
        y: 28.0,
        width: 10.0,
        height: 577.1,
    };
    // The Glossary's own scrolling surface at that cell: the card, less its padding.
    let card = Rectangle {
        x: 376.0,
        y: 28.0,
        width: 187.52,
        height: 577.1,
    };
    assert!(
        overlaps(behind, bar),
        "the premise: the row does reach the bar's strip, by {} px",
        behind.x + behind.width - bar.x
    );
    assert!(
        !under_the_bar(behind, behind, card, bar),
        "and it is not inside the card's scrolling surface, so no bar of that card covers it"
    );
    // A text of the card's own, in the same strip, still is.
    let inside = Rectangle {
        x: 390.0,
        y: 470.8,
        width: 170.0,
        height: 18.9,
    };
    assert!(
        under_the_bar(inside, inside, card, bar),
        "a text inside the card that reaches its bar is still a finding"
    );
    println!(
        "rule 4's bar check: a row 0.34 px inside the bar's strip but outside its scrollable is \
         not under it; one inside the scrollable is"
    );
}

/// Whether `outer` holds all of `inner`, to a tenth of a pixel.
/// **The same text in the same place**, to a pixel: how a text the screen drew is recognised in
/// the drawing that has a card over it.
fn same_place(a: Rectangle, b: Rectangle) -> bool {
    (a.x - b.x).abs() < 1.0
        && (a.y - b.y).abs() < 1.0
        && (a.width - b.width).abs() < 1.0
        && (a.height - b.height).abs() < 1.0
}

fn covers(outer: Rectangle, inner: Rectangle) -> bool {
    inner.x >= outer.x - 0.1
        && inner.y >= outer.y - 0.1
        && inner.x + inner.width <= outer.x + outer.width + 0.1
        && inner.y + inner.height <= outer.y + outer.height + 0.1
}

/// Whether two rectangles share any area, to a tenth of a pixel.
fn overlaps(a: Rectangle, b: Rectangle) -> bool {
    a.x + a.width > b.x + 0.1
        && b.x + b.width > a.x + 0.1
        && a.y + a.height > b.y + 0.1
        && b.y + b.height > a.y + 0.1
}

/// **Rule 4, H — the label-fit guard:** every label is fully visible, and clear of the scrollbar's
/// own rectangle, in all four presets, at both zooms and both window sizes. Held by
/// [`the_tree_rules_over_one_survey_of_each_cell`].
///
/// **The picture is taken only where a card is open**, which is the only place a text can be
/// hidden behind an opaque surface — and it is the one measurement in this guard that needs a
/// second drawing of its own, because it reads pixels rather than the tree.
fn label_fit(at: &Cell, screen: &Screen, survey: &harness::Survey, findings: &mut Vec<String>) {
    // **What the screen draws without the card** (Handoff D, after `windows-latest`).
    //
    // A card is opaque, so a text the screen draws under it is not on the window at all — and the
    // tree cannot say so, because iced models clipping and not occlusion: a covered text has the
    // same rectangle as a drawn one. **Drawing the screen alone is what tells them apart**, and it
    // is exact where a picture is a proxy: the first version of this check asked whether the
    // text's own rectangle was one flat colour, which answers *drawn* whenever the card paints
    // anything of its own there — a row, a border, or the bar itself. `windows-latest` reported
    // both failures of that proxy (CI runs `46371138237` and `46375399920`), and neither could
    // happen here, where the fonts are narrower.
    let behind: Vec<(String, Rectangle)> = if screen.stikk().app().top_card().is_some() {
        screen
            .texts_drawn_with(crate::shell::Draws {
                dialog: false,
                ..crate::shell::Draws::shipped()
            })
            .into_iter()
            .map(|text| (text.content, text.bounds))
            .collect()
    } else {
        Vec::new()
    };

    let mut found = surfaces_not_reserving_the_bar(survey);
    found.extend(labels_in_the_bar(survey, &behind));
    if !found.is_empty() {
        findings.push(format!("{at}:\n{}", found.join("\n")));
    }
}

/// **The run that fails rule 4:** the same tree with `Scrollbar::spacing` removed.
///
/// RFC 069 names the commit confirmation at 150 %, which is a **writing card** and so is not in
/// this handoff (RFC 070's *What this RFC does not do*). What is measured instead is **Orientation
/// at its longest, at 150 %** — the scene with the most wrapped prose this handoff can draw, where
/// a sentence fills the body's width and the bar is painted over its end. **Stated, not
/// substituted silently.**
///
/// It is the body's own scrollable rather than a card's for one measured reason: a card is at most
/// 560 logical pixels wide whatever the window is, so its longest sentence at 150 % is below the
/// fold and a text below the fold is not drawn at all. The body fills the window, so its longest
/// sentence is on screen and under the bar.
#[test]
fn without_the_scrollbar_room_the_guard_fails() {
    let mut settings = harness::drawing(Preset::LightAaa);
    settings.overrides = settings.overrides.without_scrollbar_spacing();
    let size = harness::logical(harness::WINDOW, 1.5);
    let mut screen = Screen::open(harness::on_orientation_at_its_longest(), &settings, size);
    screen.window_says(size, 1.0);

    let found = surfaces_not_reserving_the_bar(&screen.survey());
    assert!(
        !found.is_empty(),
        "with `Scrollbar::spacing` removed, the body's own scrolling surface gives its content the \
         whole width and the bar is painted over it"
    );
    println!(
        "rule 4's failing run: {} findings, the first being {:?}",
        found.len(),
        found.first()
    );
    // And with the override on, the same scene reserves it.
    let mut with = harness::drawing(Preset::LightAaa);
    with.overrides = harness::stikk_overrides();
    let mut reserved = Screen::open(harness::on_orientation_at_its_longest(), &with, size);
    reserved.window_says(size, 1.0);
    assert!(
        surfaces_not_reserving_the_bar(&reserved.survey()).is_empty(),
        "the same scene with the override on reserves the bar's room"
    );
}

// ---------------------------------------------------------------------------------------------
// Rule 5 — 44 px targets
// ---------------------------------------------------------------------------------------------

/// Rule 5's floor, in logical pixels.
const TARGET: f32 = 44.0;

/// **Rule 5, H:** every control's hit area is at least 44 × 44 logical pixels, at every zoom.
/// Held by [`the_tree_rules_over_one_survey_of_each_cell`], which draws **every screen, not only
/// the one with a control on it** (RFC 070 Handoff B §2). The nine reading screens draw no
/// control — they read, and every writing card is a later handoff's — so the card's way out is
/// the only target there is today. Measuring all of them anyway is what makes that a
/// *measurement* rather than an assumption, and what catches the first screen to gain one.
fn targets(at: &Cell, survey: &harness::Survey, findings: &mut Vec<String>) -> usize {
    let mut measured = 0;
    for control in &survey.controls {
        measured += 1;
        if control.bounds.width < TARGET - 0.1 || control.bounds.height < TARGET - 0.1 {
            findings.push(format!(
                "a control on {} at {} {}x measured {}x{}, under {TARGET}x{TARGET}",
                at.name,
                at.preset.name(),
                at.zoom,
                control.bounds.width,
                control.bounds.height
            ));
        }
    }
    measured
}

/// **The run that fails rule 5:** Snora's own 24 px floor, which its buttons measure 27.5–28.3 px
/// against (RFC 065 M4).
#[test]
fn without_the_target_override_the_floor_fails() {
    let mut settings = harness::drawing(Preset::LightAaa);
    settings.overrides = settings.overrides.without_targets_44();
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);

    let controls = screen.survey().controls;
    assert!(!controls.is_empty(), "the card has a control to measure");
    assert!(
        controls.iter().any(|c| c.bounds.height < TARGET),
        "with Snora's own floor the card's control is under {TARGET} px: {controls:?}"
    );
    println!(
        "rule 5's failing run: the control measured {:?}",
        controls.first()
    );
}

/// Every text the matrix drew, for a record that can be read beside a capture.
#[allow(dead_code)]
fn report(texts: &[TextBox]) -> String {
    texts
        .iter()
        .map(|t| format!("{:>8.3} {:?}", t.bounds.height, t.content))
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------------------------------
// Rule 2 — the interface font, named, and the generic family that is not it
// ---------------------------------------------------------------------------------------------

/// The face `fontdb` resolves for a family, as the database answers it.
///
/// `iced_graphics::text::font_system()` is the global `FontSystem` every iced program draws with,
/// and `raw()` gives its `cosmic_text::FontSystem`, whose `db()` is the `fontdb` that resolves a
/// family name to a face. Asking it is the logic level: no window, no renderer, no capture.
fn face_for(family: iced_graphics::text::cosmic_text::fontdb::Family<'_>) -> Option<String> {
    let mut system = iced_graphics::text::font_system()
        .write()
        .expect("the font system is not poisoned");
    let db = system.raw().db();
    let query = iced_graphics::text::cosmic_text::fontdb::Query {
        families: &[family],
        ..Default::default()
    };
    let id = db.query(&query)?;
    let face = db.face(id)?;
    face.families.first().map(|(name, _)| name.clone())
}

/// **Rule 2: the font database resolves the name the app gives it to that face** — and
/// `Font::DEFAULT` does not resolve to the same thing, which is why the name has to be given.
///
/// `Font::DEFAULT` is `Family::SansSerif` (`iced_core-0.14.0/src/font.rs:19-24`), the **generic**
/// family, which cosmic-text 0.15 sets to **"Open Sans"** by name after loading the database
/// (`src/font/system.rs:157-159`, its own *"TODO: configurable default fonts"*) — so it is not the
/// face fontconfig picks for `sans-serif`, and not the user's own choice.
///
/// **This is the failing case stated as a measurement**, not as a second code path: the two
/// answers are read from one database in one test, and the test says which is which. On a runner
/// with neither face installed the generic family answers something else again, and the record
/// says what it was.
#[test]
fn naming_the_interface_font_resolves_to_that_face() {
    use iced_graphics::text::cosmic_text::fontdb::Family;

    let generic = face_for(Family::SansSerif);
    let named = stikk_gui_design::interface_font_name();
    println!(
        "rule 2: the generic sans-serif family resolves to {generic:?}; stikk names {named:?}"
    );
    let Some(named) = named else {
        println!("rule 2: no interface font could be learned here, so iced's fallback draws");
        return;
    };
    let resolved = face_for(Family::Name(named));
    assert_eq!(
        resolved.as_deref(),
        Some(named),
        "the database resolves the name stikk gives it to that very face"
    );
    // **The two need not differ on every machine** — a system whose own interface font *is* Open
    // Sans would answer the same twice — so the assertion is that the named one is honoured, and
    // the record carries both answers.
    if generic.as_deref() != Some(named) {
        println!(
            "rule 2: naming the font changes which face draws: {generic:?} -> {:?}",
            Some(named)
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Rule 12 — ids, refs, paths and keys are isolated
// ---------------------------------------------------------------------------------------------

/// **Rule 12, H: every id, ref and path the views render is wrapped in the isolates.**
///
/// Checked on the **rendered text**, as the rule says: each value is looked for in the tree, and it
/// must appear between U+2066 and U+2069 and never bare.
#[test]
fn every_id_and_ref_in_history_is_isolated() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::open(harness::on_history(), &settings, size);
    let drawn: Vec<String> = screen
        .texts()
        .into_iter()
        .map(|text| text.content)
        .collect();
    let view = harness::history_view();

    let mut values = vec![view.reff.clone()];
    for block in &view.blocks {
        values.push(block.block_id.chars().take(12).collect());
        values.push(block.kind.clone());
    }
    for value in values {
        let isolated = format!("\u{2066}{value}\u{2069}");
        assert!(
            drawn.iter().any(|text| text.contains(&isolated)),
            "{value:?} is drawn isolated; the screen says:\n{drawn:#?}"
        );
        assert!(
            !drawn
                .iter()
                .any(|text| text.contains(&value) && !text.contains(&isolated)),
            "{value:?} is nowhere drawn bare"
        );
    }
    println!("rule 12: every id, ref and kind on History is between the isolates");
}

/// **And the same on Orientation**, whose ids are the ref state and the queue's target.
#[test]
fn every_id_and_ref_on_orientation_is_isolated() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::open(harness::on_orientation(), &settings, size);
    let drawn: Vec<String> = screen
        .texts()
        .into_iter()
        .map(|text| text.content)
        .collect();
    let view = harness::orientation_view();
    for value in [view.main_ref_state.clone(), view.queued_target.clone()]
        .into_iter()
        .flatten()
    {
        let isolated = format!("\u{2066}{value}\u{2069}");
        assert!(
            drawn.iter().any(|text| text.contains(&isolated)),
            "{value:?} is drawn isolated; the screen says:\n{drawn:#?}"
        );
    }
    // **prikk's own version line is prose, not a name**, so it is not isolated: it is a sentence
    // prikk wrote, and the prose rule is the one that may not drop a character from it.
    assert!(
        drawn
            .iter()
            .any(|text| text.contains(&view.prikk_version) && !text.contains('\u{2066}')),
        "prikk's version line is prose and is drawn as prikk wrote it"
    );
}

// ---------------------------------------------------------------------------------------------
// Rule 3 — the marks: lines, the focus ring, and the scrollbar's thumb
// ---------------------------------------------------------------------------------------------

/// **The scrollbar's thumb, as it was drawn**, and the surface behind it.
///
/// The strip is the bar's own 10 logical pixels at the scrollable's end edge
/// (`Scrollbar::default()`'s width), and the surface is read from the room `Scrollbar::spacing`
/// reserves just inside it. The thumb is the colour in the strip furthest from that surface which
/// covers enough of it to be a mark rather than antialiasing.
fn thumb_and_surface(
    picture: &harness::Picture,
    bar: Rectangle,
) -> Option<(snora::design::Color, snora::design::Color)> {
    let behind = Rectangle {
        x: bar.x - BAR_WIDTH - 2.0,
        ..bar
    };
    let (surface, _) = *picture.colours_in(behind).first()?;
    let strip = picture.colours_in(bar);
    let pixels: usize = strip.iter().map(|(_, n)| n).sum();
    let thumb = strip
        .into_iter()
        .filter(|(_, n)| *n * 20 >= pixels)
        .map(|(colour, _)| colour)
        .max_by(|a, b| {
            snora::design::contrast::contrast_ratio(*a, surface)
                .total_cmp(&snora::design::contrast::contrast_ratio(*b, surface))
        })?;
    Some((thumb, surface))
}

/// Every mark drawn below rule 3's floor for it.
///
/// **A card dims the page behind it**, so when one is open only the card's own bar is measured —
/// the same reason the text suite stays inside the card's frame. Measured otherwise, the body's
/// bar reads against the scrim rather than against the page: 2.84 : 1 in `dark_aaa`, which is the
/// scrim doing its job and not a mark anyone is meant to read.
fn marks_below_their_floor(
    screen: &Screen,
    picture: &harness::Picture,
    preset: Preset,
    tokens: &stikk_gui_design::Tokens,
) -> Vec<String> {
    let floor = stikk_gui_design::mark_floor(preset.is_high_contrast());
    let p = &tokens.palette;
    let ratio = snora::design::contrast::contrast_ratio;
    let mut found = Vec::new();

    // **A line, and the focus ring, from the tokens.** Both are one or two logical pixels wide and
    // drawn with antialiasing, so a picture answers about their edges rather than their colour;
    // the colour is a fact of the preset, and that is what the floor is about. Neither varies
    // with the zoom.
    //
    // **The ring's colour is `palette.focus`** (RFC 087 decision 8, F9): Snora has drawn the ring
    // in that role since 0.75, and `focus.ring_color` -- which this read until 0.77 -- is
    // deprecated and drawn nowhere. The two agree in the four presets this app draws, so the
    // guard went on passing while measuring a value the window no longer uses. The tokens are
    // given rather than built here so that a bundle whose `palette.focus` is below the floor can
    // be put to the guard itself
    // (`rfc087_the_rings_guard_measures_the_colour_that_is_drawn`).
    for (what, colour) in [("a line", p.border), ("the focus ring", p.focus)] {
        for (surface, name) in [
            (p.background, "the page"),
            (p.surface, "a card"),
            (p.surface_raised, "a raised card"),
        ] {
            let measured = ratio(colour, surface);
            if measured < floor {
                found.push(format!(
                    "{what} against {name} measured {measured:.2} : 1, below {floor} : 1"
                ));
            }
        }
    }

    // **The thumb, from the pixels**, because it is drawn by iced and not by this crate's tokens.
    let survey = screen.survey();
    let frame = survey.card_frame;
    for scrollable in survey.scrolling() {
        let bar = Rectangle {
            x: scrollable.bounds.x + scrollable.bounds.width - BAR_WIDTH,
            y: scrollable.bounds.y,
            width: BAR_WIDTH,
            height: scrollable.bounds.height,
        };
        // **The bar's own rectangle decides, not the scrollable's** — and it has to be *inside*
        // the card, not merely to touch it. The body's scrollable is wider than the card and runs
        // underneath it, so a card frame overlaps it while the body's bar is well outside; and a
        // bar that straddled the card's edge would be measured half through the scrim, which is
        // the font-dependent mistake the text suite made on GitHub's macOS runner (2026-11-29).
        if frame.is_some_and(|frame| !covers(frame, bar)) {
            continue;
        }
        let Some((thumb, surface)) = thumb_and_surface(picture, bar) else {
            continue;
        };
        let measured = ratio(thumb, surface);
        if measured < floor {
            found.push(format!(
                "the scrollbar's thumb measured {measured:.2} : 1 against the surface behind it, \
                 below {floor} : 1 (thumb {thumb:?}, surface {surface:?}, bar {bar:?})"
            ));
        }
    }
    found
}

/// **Decision 3's measurement: Snora 0.77's disabled buttons, against stikk's floors.**
///
/// stikk drew its own disabled look from RFC 065, which measured Snora 0.65's faded one at
/// 1.48–2.90 : 1. From 0.74 Snora draws one look for every variant — **no fill, `palette.border` as
/// the edge, a `text_muted` label, and no fade** (`snora-style`'s `button` module doc, RFC-151) —
/// and rule 3 itself says stikk's own style stays only *until Snora's own meets the floors*. This
/// measured whether it does, on every preset, before anything was removed. **It does, in every
/// cell**, and stikk's own style is gone (decision 3's second branch): so from here this is the
/// guard that says Snora's look still meets them, and the run it would fail on is a Snora whose
/// disabled palette roles moved.
///
/// **The three parts, and what each is measured against:**
/// - **the label**, `style.text_color`, against the surface it sits on, at [`label_floor`];
/// - **the edge**, `style.border.color`, against that surface, at [`mark_floor`]: an edge is a line;
/// - **the slash**, which the control draws and the style colours. With no fill and an opaque edge,
///   Snora cuts it in the edge's colour against *the page* —
///   `slash_colors(style, theme.extended_palette().background.base.color)`
///   (`snora-interaction-0.77.0/src/slash_face.rs:103`–`:115`, called at
///   `snora-0.77.0/src/control.rs:504`–`:520`). **stikk cannot call that function**: it is
///   `snora-interaction`'s, and stikk depends on `snora` alone (F1). So the pair is read from the
///   style here, and the reading is checked against the style rather than assumed — the branch is
///   chosen by `background`, which is asserted below.
///
/// **Every surface a control of stikk's is drawn on** is measured, not one: the page, a card, and a
/// raised card, which is the list rule 3's own mark guard reads. The slash is measured against each
/// of them *and* against the page, because the page is the ground Snora actually cuts it out of
/// wherever the control sits — the handoff asks for the surface, and the difference is worth having
/// in the record rather than in a reader's head.
///
/// **Which of the three the app actually draws on, found by reading every caller** of
/// `button_primary` and `button_secondary` (RFC 087 review v3, §3.1):
/// - **a raised card — every button in the app.** All five calls are in [`crate::card`]: the way
///   out (`CARD_EXIT`), a row (`CARD_ROW`), a step (`CARD_STEPS`), Confirm (`CARD_CONFIRM`) and
///   Back (`CARD_BACK`). Every card is given to the shell's dialog slot (`shell.rs`,
///   `AppLayout::dialog`), and Snora's design render draws that slot as `container::card_raised`,
///   whose fill is `surface_raised` (`snora-0.77.0/src/design/render.rs:254-267`). Nothing between
///   a button and the card frame carries a fill of its own: both wrapping containers
///   ([`crate::CARD_ROW_BOX`], [`crate::CARD_CONFIRM_UNAVAILABLE`]) are named boxes with no style;
/// - **the page — the specimen** ([`harness::specimen`]), which draws all four buttons on the
///   window's own background so rule 3 can measure the pair no card draws unavailable;
/// - **a card — no caller.** `surface` is the third fill a preset declares, and it is measured here
///   so that a card that came to be drawn on it would already have its answer. It is the tightest
///   column of the table: 3.12 : 1 in `light_aaa`.
#[test]
fn rfc087_snoras_disabled_buttons_meet_stikks_floors() {
    use iced::widget::button::Status;
    let ratio = snora::design::contrast::contrast_ratio;
    // **A style's colours are iced's, a palette's are Snora's**, and the two types carry the same
    // four sRGB channels in the same range (`snora-design-0.77.0/src/color.rs:17`). Snora converts
    // one way only (`to_iced_color`, in `snora-style`), so the reading back is a field copy here
    // rather than a second definition of what a colour is.
    let as_design = |c: iced::Color| snora::design::Color::rgba(c.r, c.g, c.b, c.a);
    let mut rows = Vec::new();
    let mut below = Vec::new();
    let mut measured = 0_usize;

    for preset in Preset::every() {
        let high = preset.is_high_contrast();
        let label_floor = stikk_gui_design::label_floor(high);
        let mark_floor = stikk_gui_design::mark_floor(high);
        // **The tokens the app draws with**, whose button styles are now Snora's own at every
        // status; the overrides that remain are the target floor and the two scrollbar ones.
        let tokens = stikk_gui_design::tokens(preset, harness::stikk_overrides());
        let p = &tokens.palette;
        let page = p.background;

        for (variant, style) in [
            (
                "primary",
                snora::design::style::button::primary(&tokens, Status::Disabled),
            ),
            (
                "secondary",
                snora::design::style::button::secondary(&tokens, Status::Disabled),
            ),
        ] {
            // **Read, not trusted** (F3 and the module doc): no fill, an opaque edge. The slash's
            // colours follow from exactly this, so if Snora ever gives a disabled button a fill
            // again, this assertion is what says the reading below is no longer the right one.
            let fill = match style.background {
                Some(iced::Background::Color(colour)) if colour.a > 0.0 => Some(colour),
                _ => None,
            };
            assert!(
                fill.is_none(),
                "{preset:?} {variant}: Snora's disabled style keeps a fill ({fill:?}), so the \
                 slash is cut out of the fill and this measurement reads the wrong pair"
            );
            assert!(
                style.border.width > 0.0 && style.border.color.a > 0.0,
                "{preset:?} {variant}: Snora's disabled style has no edge ({:?}), so the slash is \
                 the label's colour and this measurement reads the wrong pair",
                style.border
            );
            // With no fill and an opaque edge: the slash is the edge's colour, and its gap is the
            // page (`slash_face.rs:110`).
            let slash = style.border.color;

            for (surface, where_it_sits) in [
                (p.background, "the page"),
                (p.surface, "a card"),
                (p.surface_raised, "a raised card"),
            ] {
                for (part, colour, ground, ground_name, floor) in [
                    (
                        "the label",
                        style.text_color,
                        surface,
                        where_it_sits,
                        label_floor,
                    ),
                    (
                        "the edge",
                        style.border.color,
                        surface,
                        where_it_sits,
                        mark_floor,
                    ),
                    ("the slash", slash, surface, where_it_sits, mark_floor),
                ] {
                    let got = ratio(as_design(colour), ground);
                    let verdict = if got >= floor { "pass" } else { "FAIL" };
                    rows.push(format!(
                        "  {preset:?} {variant:<9} {part:<20} on {ground_name:<15} \
                         {got:5.2} : 1  floor {floor:>3} : 1  {verdict}"
                    ));
                    measured += 1;
                    if got < floor {
                        below.push(format!(
                            "{preset:?} {variant} {part} on {ground_name}: {got:.2} : 1, below \
                             {floor} : 1"
                        ));
                    }
                }
            }
            // **The ground Snora actually cuts the slash out of**, wherever the control sits
            // (`control.rs:508`): the theme's own background base, which is `palette.background`.
            // Measured once per button, because it does not vary with the surface.
            let got = ratio(as_design(slash), page);
            let verdict = if got >= mark_floor { "pass" } else { "FAIL" };
            rows.push(format!(
                "  {preset:?} {variant:<9} {:<20} on {:<15} {got:5.2} : 1  floor {mark_floor:>3} \
                 : 1  {verdict}",
                "the slash's gap", "the page (Snora)"
            ));
            measured += 1;
            if got < mark_floor {
                below.push(format!(
                    "{preset:?} {variant} the slash's gap on the page: {got:.2} : 1, below \
                     {mark_floor} : 1"
                ));
            }
        }
    }

    println!(
        "RFC 087 decision 3 RECORD -- Snora 0.77's disabled buttons, {measured} cells:\n{}",
        rows.join("\n")
    );
    assert!(
        below.is_empty(),
        "Snora 0.77's disabled look is below stikk's floors in {} cell(s), so stikk's own style \
         stays (decision 3's third branch):\n  {}",
        below.len(),
        below.join("\n  ")
    );
}

/// **What the `label` role moves** (RFC 087 F14): every control the app draws, at the tightest
/// cell, with its laid-out box and its label's line.
///
/// **A record, and three assertions.** The record is the table this prints, so the before and after
/// of F14 can be read side by side -- `label-role.sh` runs this test on the tree with
/// [`Overrides::label_is_body`](stikk_gui_design::Overrides::label_is_body) and on the tree
/// without it, and keeps both. What it asserts is what the ruling said must still hold:
///
/// 1. **every control is still a target** (rule 5): 44 px each way, the field included;
/// 2. **every label is still a role's line** (rule 2), which after F14 means `body`'s 22.40 for a
///    text this app lays out and 20.80 for one Snora's skin does;
/// 3. **the field is still at least 44 px high**, which §5 measured at exactly 44.0 and the ruling
///    asks about again, since its text grew by 2 px.
///
/// **The tightest cell**, where a card has least room: 800 x 600 at 150 %, both of the ordinary
/// presets. The high-contrast pair draws the same boxes -- a contrast level is a palette, not a
/// metric -- and the matrix measures all four at every cell anyway.
#[test]
fn rfc087_f14_what_the_label_role_moves() {
    let window = iced::Size::new(800.0, 600.0);
    let zoom = 1.5;
    let mut rows = Vec::new();
    let mut small = Vec::new();
    let mut off_role = Vec::new();
    let mut fields = 0;
    for (name, fixture, open) in scenes() {
        for preset in [Preset::LightAaa, Preset::DarkAaa] {
            let at = Cell {
                name,
                preset,
                zoom,
                window,
            };
            let tokens = app_tokens(preset);
            let survey = scene(fixture, open, preset, zoom, window).survey();
            for control in &survey.controls {
                let id = control
                    .id
                    .as_ref()
                    .map_or_else(|| "(none)".to_string(), |id| format!("{id:?}"));
                rows.push(format!(
                    "  {:9} {:34} {:28} {:7.1} x {:5.1}",
                    preset.name(),
                    name,
                    id,
                    control.bounds.width,
                    control.bounds.height
                ));
                if control.bounds.width < TARGET - 0.1 || control.bounds.height < TARGET - 0.1 {
                    small.push(format!("{at}: {id} is {:?}", control.bounds));
                }
                if control.id.as_ref() == Some(&iced::widget::Id::from(crate::CARD_FILTER)) {
                    fields += 1;
                }
            }
            for text in &survey.texts {
                if text.content.trim().is_empty()
                    || text.content.trim() == SNORAS_TICK
                    || a_controls_own_mark(text.bounds, &survey.unavailable, &survey.labels)
                {
                    continue;
                }
                if role_of(text.bounds.height, &tokens).is_none() {
                    off_role.push(format!(
                        "{at}: {:?} was laid out {} high",
                        text.content, text.bounds.height
                    ));
                }
            }
        }
    }
    rows.sort();
    rows.dedup();
    println!(
        "F14: every control at the tightest cell, with the label role at {:?}\n{}",
        app_tokens(Preset::LightAaa).typography.label,
        rows.join("\n")
    );
    assert!(
        small.is_empty(),
        "{} control(s) under {TARGET} px:\n{}",
        small.len(),
        small.join("\n")
    );
    assert!(
        off_role.is_empty(),
        "{} text(s) at no role's line:\n{}",
        off_role.len(),
        off_role.join("\n")
    );
    assert!(fields > 0, "no card at the tightest cell drew the field");
}

/// **A long name in a label, measured** (RFC 087 decision 6, handoff §6): a ref name and a path
/// whose last segment is **one unbreakable word wider than the card**, each as the cursor's row of
/// a picker, at 800 x 600.
///
/// **What "one word wider" has to mean here.** `harness::LONG_REF` is longer than any row in the
/// app and nothing of it is ever lost: its hyphens and slashes are break opportunities, so the row
/// wraps it onto three lines (measured: 471.3 x 67.2 px in a 535.3 px row at 100 %, and
/// 423.2 x 67.2 in a 477.3 px row at 150 %, both fully visible). A name that *cannot* wrap is the
/// case decision 6 is about, and prikk accepts one: nothing requires a branch segment or a file
/// name to carry punctuation.
///
/// **What is read, and how.** Two things, from the same drawing:
///
/// 1. **the laid-out text against the row it is in** -- `bounds` is the block the text was laid
///    out into and `visible_bounds` is what of it is on screen, so a text wider than its row, or
///    one whose visible part is narrower than its block, is a name a reader cannot read whole;
/// 2. **a capture**, written as a PPM when `STIKK_CAPTURE_DIR` is set (`section6.sh` sets it), so
///    the words themselves can be read rather than inferred from numbers. The test does not decide
///    whether a word looks whole; it records the geometry and leaves the picture to be read.
///
/// **It was written as a measurement and is a guard now** (RFC 092 decision 3). Under RFC 087
/// decision 6 it asserted what was drawn that day, cut and all: the two unbreakable names were cut
/// at both zooms and the breakable one was not, and the architect was left to rule. The ruling is
/// that every text wraps inside a word where the word cannot fit, set once in the design crate's
/// two builders, so **no drawing may be cut** -- and the same six drawings now say so. *"The day
/// the layout is changed to answer decision 6, this test fails"* is exactly what happened, which
/// is the point of writing a finding down as a measurement rather than as a sentence in a report.
///
/// **What the numbers alone said.** The first version of this test compared `visible_bounds` with
/// `bounds` and reported *"none -- every name was laid out inside its row"*. The capture shows a
/// word cut mid-letter against the control's own border: the glyphs overflow the block they were
/// laid out into, and the layout never says so. Reading the picture is what found it, which is
/// why the picture is what this records.
#[test]
fn rfc087_a_name_wider_than_the_card_in_a_pickers_cursor_row() {
    let window = iced::Size::new(800.0, 600.0);
    let mut lines = Vec::new();
    let mut overflowing = Vec::new();
    for (what, fixture, needle) in [
        (
            "a ref name",
            harness::on_a_ref_name_wider_than_the_card as fn() -> App,
            "thebranchthatrewritesthepipeline",
        ),
        (
            "a path",
            harness::on_a_path_wider_than_the_card as fn() -> App,
            "thecratethatrewritesthepipeline",
        ),
        // **The name that always wrapped**: the same card, the same row, a name just as long --
        // and breakable, so every line of it ends at a hyphen or a slash short of the block's
        // edge. It was this test's control while the other two were cut; now that nothing is cut,
        // the run that tells this predicate from a predicate that reports nothing is
        // `fails-without.sh`'s, which puts the design crate's builders back to `Wrapping::Word`
        // and brings four of these six cuts back.
        (
            "a long name that wraps",
            harness::on_ref_picker as fn() -> App,
            "the-whole-team-agreed",
        ),
    ] {
        for zoom in [1.0, 1.5] {
            let mut screen = scene(fixture, None, Preset::LightAaa, zoom, window);
            // **The cursor moved by the key a reader presses**, so the row measured is the row the
            // program says it is on.
            screen.key(harness::named(iced::keyboard::key::Named::ArrowDown));
            let survey = screen.survey();
            let row = survey
                .controls
                .iter()
                .find(|control| {
                    control.id.as_ref() == Some(&iced::widget::Id::from(crate::CARD_ROW))
                })
                .expect("the picker draws its cursor row as a control")
                .bounds;
            let text = survey
                .texts
                .iter()
                .find(|text| text.content.contains(needle))
                .expect("the cursor row carries the name");
            let visible = text.visible_bounds;
            // **Whether a glyph is still being drawn where the text block ends** (RFC 087 §6).
            // A line that ends in a word ends short of the block; a line iced had to cut runs to
            // the block's own edge and stops mid-letter, which is ink in the last column and
            // none in the first column outside it.
            let picture = capture(fixture, zoom, window);
            let edge = Rectangle {
                x: text.bounds.x + text.bounds.width - 2.0,
                width: 2.0,
                ..text.bounds
            };
            let beyond = Rectangle {
                x: text.bounds.x + text.bounds.width + 1.0,
                width: 2.0,
                ..text.bounds
            };
            let fill = picture
                .colours_in(row)
                .first()
                .map(|(colour, _)| *colour)
                .expect("the row is drawn");
            let at_the_edge = ink_share(&picture, edge, fill);
            let past_it = ink_share(&picture, beyond, fill);
            lines.push(format!(
                "  {what:11} {zoom}x  row {:7.1} px   text {:7.1} x {:5.1}   visible {}   \
                 lines {:.0}   ink at the edge {:5.1} %, past it {:5.1} %",
                row.width,
                text.bounds.width,
                text.bounds.height,
                visible.map_or_else(
                    || "none".to_string(),
                    |b| format!("{:7.1} x {:5.1}", b.width, b.height)
                ),
                (text.bounds.height / 22.4).round(),
                at_the_edge * 100.0,
                past_it * 100.0,
            ));
            // **Cut**: a letter is still being drawn in the block's last column. The block itself
            // fits the row and `visible_bounds` matches it, which is why this is read off the
            // drawing and not off the layout -- the glyphs overflow the block, and iced clips
            // them there.
            //
            // **No drawing may be cut** (RFC 092 decision 3). Two of these three were, at both
            // zooms, until the design crate's two text builders took `Wrapping::WordOrGlyph` as
            // their default: a word longer than its line is broken inside the word now, so the
            // name takes another line and no glyph reaches the block's edge.
            let cut = past_it > 0.02;
            assert!(
                !cut,
                "{what} at {zoom}x: ink past the block's edge was {:.1} %, so a name is being cut \
                 against it",
                past_it * 100.0,
            );
            if cut {
                overflowing.push(format!(
                    "{what} at {zoom}x: letters are drawn past the end of a {:.1} px block in a \
                     {:.1} px row -- {:.1} % ink at its last column, {:.1} % past it",
                    text.bounds.width,
                    row.width,
                    at_the_edge * 100.0,
                    past_it * 100.0,
                ));
            }
            if let Ok(dir) = std::env::var("STIKK_CAPTURE_DIR") {
                let name = format!(
                    "{dir}/section6-{}-{}x.ppm",
                    what.replace(' ', "-"),
                    zoom.to_string().replace('.', "-")
                );
                write_ppm(&name, &picture);
                println!("  capture {name}");
            }
        }
    }
    println!(
        "\u{a7}6: a name no row can wrap, at 800 x 600\n{}",
        lines.join("\n")
    );
    // **Four drawings, or the fixtures stopped reaching the card.**
    assert_eq!(lines.len(), 6, "six drawings were measured");
    println!(
        "\u{a7}6: {} of 6 drawings cut the name:\n{}",
        overflowing.len(),
        if overflowing.is_empty() {
            "  none -- every name was drawn whole".to_string()
        } else {
            overflowing.join("\n")
        }
    );
}

/// **A bundle's path row is shown whole** (RFC 092 decision 3, handoff §3.5).
///
/// **The one row this handoff changed by taking something away.** `view/bundle.rs` drew each
/// effect -- *edited, `<path>`, 96 to 98 bytes* -- with `Wrapping::None`, set in the commit that
/// first drew the row with no reason of its own recorded. `Wrapping::None` does not wrap at all,
/// so a path longer than the row was cut **however breakable it was**: the ref picker's case
/// (above) needed a word nothing could break, and this one did not.
///
/// It takes the design crate's default now, so the row wraps and the whole path is drawn. Three
/// things are read, in the order a reader would check them: the row is **on the pixels**, it is
/// drawn on **more than one line**, and **no ink is past the block's right edge** -- the last
/// being the same reading the picker's case above takes. A capture is written first when
/// `STIKK_CAPTURE_DIR` is set, because whether a path *reads* as a whole path is a question for
/// the picture (RFC 087 §6's own lesson: `visible_bounds` said *inside* over a word cut
/// mid-letter).
///
/// **The run that fails it** is in `fails-without.sh`: `view/bundle.rs`'s effect row back at
/// `Wrapping::None`, which draws the path on one line and cuts the rest -- the line count below
/// is what that revert trips. The ink strip beside it is the picker's instrument, and the run
/// that fails *that* is the picker's own case, which brings four cuts back when the design
/// crate's builders are reverted.
///
/// **Three things this test got wrong before CI's Windows and macOS runners read it**, each one
/// the measurement's and none of them the window's. They are written out because they are the
/// same mistake three times: *a figure this machine's font made true, read as a fact about the
/// layout.*
///
/// 1. **The 1.5x drawing was measured where the row is not drawn** (`f8d7ed8`, Windows). The
///    effects sit in the card's own scrollable, and at 800 x 1100 the 1.5x viewport is 733
///    logical px tall -- the row is laid out at y 648 and clipped away, `visible_bounds` is
///    `None`, and the strip past the block then reads whatever the card draws at those
///    coordinates instead. It passed on two fonts by luck and reported *11.6 %, so the path is
///    being cut* on Liberation Sans, which is Arial's metric twin and so what the Windows runner
///    saw. Every drawing is 1100 logical px tall now, and the first assertion is that the row is
///    on the pixels.
/// 2. **The line count divided by a constant 22.4 px** (`f8d7ed8`, macOS). A line is measured
///    now, from the two short effect rows on the same card -- one line each at any font, and two
///    of them, because two that agree are two that did not wrap. (The macOS runner then reported
///    22.4 px itself, so this was not what had failed there. It was still an assumption about a
///    number the platform owns, and it is gone.)
/// 3. **The row was 800 px wide because 800 px is what this machine's font could not fit**
///    (`bfc436f`, macOS). The case is a path *longer than its row*, and whether 800 px is longer
///    or shorter than the path is a fact about the font: Noto Sans needs 850.8 px to draw it on
///    one line, Liberation Sans 799.5, and whatever macOS resolves its system font to needs less
///    than the 776 px the card gave it -- so there the path fitted, and the guard failed as *it
///    fits its row*, correctly, having measured a drawing that was not its case.
///
/// **So the row is derived from the path rather than chosen.** A probe drawing at 1600 logical px
/// -- past the width the card's own content column caps at, so the window stops mattering --
/// measures what the path needs on one line, and asserts it got one line. Each real drawing then
/// asks for a row a fixed share of that width: 70 % and 55 %. A row narrower than the path is
/// narrower than the path in every font, which is what makes this a case rather than a
/// coincidence, and the widths it works out to are in the record.
#[test]
fn rfc092_a_bundles_path_row_is_shown_whole() {
    // **The tail of the path the bundle fixture's first effect carries**, and not the phrase in
    // the middle of it: the bundle's own file name holds that phrase too, and the first version of
    // this test measured the card's title instead of the row -- a measurement of the wrong widget,
    // which the capture would have shown and the figures alone would not.
    let needle = "delivery/pipeline/rewrite/mod.rs";
    // **Tall enough that the row is on the pixels at every zoom**: the effects are the last facts
    // the card draws, inside its own scrollable, and a viewport that ends above them leaves the
    // strips below reading the card instead of the row. `bundle-fonts.sh` puts this back to 600
    // for the run that must fail.
    let tall = 1100.0_f32;
    // **What the path needs on one line, in whatever font this machine resolved.** Wider than the
    // width the card's content column caps at -- 1200, 1600, 2000 and 2400 logical px all give the
    // same figure -- so this measures the path and not the window.
    let probe = iced::Size::new(1600.0, tall);
    let mut screen = scene(harness::on_bundle, None, Preset::LightAaa, 1.0, probe);
    screen.draw();
    let survey = screen.survey();
    let whole = survey
        .texts
        .iter()
        .find(|text| text.content.contains(needle))
        .expect("the bundle preview draws its first effect's path")
        .bounds;
    let probe_lines = (whole.height / a_line_of_the_effect_rows(&survey)).round();
    assert!(
        probe_lines <= 1.0,
        "the probe is the path on one line, and at 1600 px it took {probe_lines:.0}: the card's \
         content column is narrower than this test assumes, so the widths below would not be \
         derived from the path at all"
    );
    let mut lines = vec![format!(
        "  the path on one line, at 1600 px: {:.1} px wide",
        whole.width
    )];
    // **A row narrower than the path, by a share of the path's own width.** Not 800 px, which is
    // wider than the path in one of CI's three fonts and narrower in the other two.
    for (share, zoom) in [(0.70_f32, 1.0_f32), (0.55, 1.5)] {
        let row = (whole.width * share).round();
        let window = iced::Size::new(row * zoom, tall * zoom);
        let size = harness::logical(window, zoom);
        let mut screen = scene(harness::on_bundle, None, Preset::LightAaa, zoom, window);
        screen.draw();
        let survey = screen.survey();
        let text = survey
            .texts
            .iter()
            .find(|text| text.content.contains(needle))
            .expect("the bundle preview draws its first effect's path")
            .clone();
        let one_line = a_line_of_the_effect_rows(&survey);
        // **Is the row on the pixels at all?** Everything below reads the picture at the block's
        // coordinates, and a block the card's scrollable has clipped away leaves those
        // coordinates to whatever else is drawn there -- a measurement of nothing, which reports
        // a figure all the same.
        let visible = text.visible_bounds.unwrap_or_else(|| {
            panic!(
                "the path row at {zoom}x is laid out at y {:.1} of a {:.1} px viewport and clipped \
                 away, so the picture holds no pixels of it",
                text.bounds.y, size.height
            )
        });
        assert!(
            (visible.width - text.bounds.width).abs() < 0.5
                && (visible.height - text.bounds.height).abs() < 0.5,
            "the path row at {zoom}x is drawn in part only -- {:.1} x {:.1} of {:.1} x {:.1} -- so \
             the strips below would read the card over the rest of it",
            visible.width,
            visible.height,
            text.bounds.width,
            text.bounds.height,
        );
        let mut settings = harness::drawing(Preset::LightAaa);
        settings.overrides = harness::stikk_overrides();
        let picture = harness::picture_after(
            harness::on_bundle,
            &settings,
            size,
            harness::desktop_of(Preset::LightAaa),
            None,
            &[],
        );
        let edge = Rectangle {
            x: text.bounds.x + text.bounds.width - 2.0,
            width: 2.0,
            ..text.bounds
        };
        let beyond = Rectangle {
            x: text.bounds.x + text.bounds.width + 1.0,
            width: 2.0,
            ..text.bounds
        };
        // The paper the card is drawn on, read where the row is: the colour ink is counted
        // against.
        let fill = picture
            .colours_in(text.bounds)
            .first()
            .map(|(colour, _)| *colour)
            .expect("the row is drawn");
        let at_the_edge = ink_share(&picture, edge, fill);
        let past_it = ink_share(&picture, beyond, fill);
        let drawn_lines = (text.bounds.height / one_line).round();
        lines.push(format!(
            "  the bundle's path {zoom}x  row {:5.0} px ({:.0} % of it)   text {:7.1} x {:5.1}   \
             lines {drawn_lines:.0} of {one_line:.1} px   ink at the edge {:5.1} %, past it \
             {:5.1} %",
            size.width,
            share * 100.0,
            text.bounds.width,
            text.bounds.height,
            at_the_edge * 100.0,
            past_it * 100.0,
        ));
        // **The capture is written before the assertions below**, so a run that fails leaves the
        // picture that says why: the figures alone cannot tell a clipped word from a glyph whose
        // ink leans past the block it was laid out in.
        if let Ok(dir) = std::env::var("STIKK_CAPTURE_DIR") {
            let name = format!(
                "{dir}/section3-the-bundles-path-{}x.ppm",
                zoom.to_string().replace('.', "-")
            );
            write_ppm(&name, &picture);
            println!("  capture {name}");
        }
        // **More than one line**, in a row the probe above proved is narrower than the path. With
        // the row's own `Wrapping::None` back it is one line and the rest of the path is cut,
        // which is what `fails-without.sh` reverts.
        assert!(
            drawn_lines >= 2.0,
            "the bundle's path at {zoom}x is {drawn_lines:.0} line of {one_line:.1} px in a row \
             {:.0} px wide, where the path itself is {:.1} px: it is being cut to its row",
            size.width,
            whole.width
        );
        assert!(
            past_it <= 0.02,
            "the bundle's path at {zoom}x: ink past the block's edge was {:.1} %, so the path is \
             being cut against it",
            past_it * 100.0
        );
    }
    println!(
        "\u{a7}3: a bundle's path row, drawn whole in a row narrower than it\n{}",
        lines.join("\n")
    );
}

/// **What one line of the effect rows is**, measured on the card that drew them.
///
/// The create and the delete the bundle fixture carries are the same text at the same role as the
/// path row, and short enough to be one line in any font. **Two of them, because two that agree
/// are two that did not wrap**: one alone could have wrapped and halved every count taken
/// against it.
fn a_line_of_the_effect_rows(survey: &harness::Survey) -> f32 {
    let heights: Vec<f32> = survey
        .texts
        .iter()
        .filter(|text| text.content.contains("docs/"))
        .map(|text| text.bounds.height)
        .collect();
    assert_eq!(
        heights.len(),
        2,
        "the card draws the create and the delete a line is measured against: {heights:?}"
    );
    assert!(
        (heights[0] - heights[1]).abs() < 0.01,
        "the two short effect rows are one line each, so they agree on a line's height: {heights:?}"
    );
    heights[0]
}

/// **A dialog never takes stikk's keys** (RFC 087 decision 9, handoff §8): Page Up, Page Down,
/// Home and End, on every card this app draws, at 800 x 600 and 1280 x 720, at 100 % and 150 %.
///
/// **Why this is the question at 0.77.** Snora 0.76 wrapped the dialog's slot in
/// `snora_interaction::scrolling_layer` under RFC-159 R-1, and that layer takes `ScrollKeys` with
/// it (`snora-0.77.0/src/overlay/dialog.rs:10`). A layer that scrolls is a layer that can answer
/// a key, and `Stikk::from_event` hears these four **only when nothing captured them** -- so a key
/// the dialog takes is not refused anywhere, it is simply missing from the program's record.
///
/// **How each is read, from the program's own state and the live tree** (the owner's evidence
/// rules: recorded state, not a picture):
///
/// - **whether the program was given the key at all**:
///   [`harness::Reader::key_as_the_window_hears_it`] offers the key to the tree first and applies
///   `from_event`'s own rule, so what it reports is what the window's subscription would have
///   done. `Reader::key` cannot answer this -- it hands the program `Message::Key` directly, and
///   at that level a key the dialog ate looks exactly like a key nothing touched;
/// - **the dialog's own offset**: [`harness::Reader::survey`] walks the interface this reader has
///   been pressing keys against, so every scrollable reports the offset it has really been moved
///   to. The dialog's is the one with **no id**: this app gives its own areas ids (`CARD_SCROLL`,
///   `BODY_SCROLL`), and the layer Snora wraps the slot in has none. It must be zero after every
///   key, on every card, at every cell.
///
/// **A card with a field is the one exception, and it is the catalog's own rule**: Home and End
/// belong to the text being typed (`wants_text_input`), so on those cards the record is expected
/// to be empty for those two keys and full for the page keys. That is the behaviour
/// `the_page_keys_move_a_card_a_reader_is_typing_under` already fixes; this test holds it over
/// every card at every cell.
///
/// **The run that fails it** is `fails-without.sh`'s §4 case: `card_chrome` reserving no room,
/// so a card overflows the dialog and the dialog scrolls it. One preset, because a key is not a
/// palette; the matrix measures all four.
#[test]
fn rfc087_a_dialog_never_takes_stikks_keys() {
    use iced::keyboard::key::Named;
    let keys = [Named::PageDown, Named::PageUp, Named::End, Named::Home];
    let mut rows = Vec::new();
    let mut swallowed = Vec::new();
    let mut scrolled = Vec::new();
    let mut unmoved = std::collections::BTreeSet::new();
    let mut cards = 0;
    for (name, fixture, open) in scenes() {
        for window in [harness::SMALL, harness::WINDOW] {
            for zoom in [1.0_f32, 1.5] {
                let settings = harness::drawing(Preset::LightAaa);
                let size = harness::logical(window, zoom);
                let mut reader = harness::Reader::open(fixture(), &settings, size);
                if let Some(key) = open {
                    reader.press(key);
                }
                if reader.survey().card_frame.is_none() {
                    continue;
                }
                cards += 1;
                let typing = reader.stikk().app().wants_text_input();
                let scrolls = reader
                    .survey()
                    .scroll_area(crate::CARD_SCROLL)
                    .is_some_and(|box_| box_.scrolls());
                for key in keys {
                    let cursor_before = card_cursor(reader.stikk().app());
                    let heard = reader.key_as_the_window_hears_it(harness::named(key));
                    let recorded = reader.stikk().moved().is_some();
                    let cursor = card_cursor(reader.stikk().app());
                    let dialog = reader
                        .survey()
                        .scrollables
                        .iter()
                        .filter(|box_| box_.id.is_none())
                        .map(|box_| box_.offset.y)
                        .fold(0.0_f32, f32::max);
                    let at = format!(
                        "{name} at {}x{} {zoom}x, {key:?}",
                        window.width, window.height
                    );
                    rows.push(format!(
                        "  {:44} {:9} {:6} {:9} given {:5} dialog {:5.1} scroll {:5} cursor {}",
                        name,
                        format!("{key:?}"),
                        format!("{}x{}", window.width, window.height),
                        format!("{zoom}x"),
                        heard.given,
                        dialog,
                        recorded,
                        match (cursor_before, cursor) {
                            (Some(was), Some(now)) if was != now => format!("{was} -> {now}"),
                            (Some(now), Some(_)) => format!("{now}"),
                            _ => "-".to_string(),
                        }
                    ));
                    if !heard.given {
                        swallowed.push(format!(
                            "{at}: the tree captured the key, so the program was never given it"
                        ));
                    }
                    // **A card whose own area can scroll, where the key moved nothing.** Not the
                    // dialog's doing -- the program was given the key and chose: a page key moves
                    // the app's **reading surface** (`Effect::Scroll`), and a list card has none.
                    // `Home` and `End` belong to the text on a card a reader is typing in, which
                    // is the catalog's own rule.
                    let the_fields = typing && matches!(key, Named::Home | Named::End);
                    if scrolls && !the_fields && !recorded && heard.given {
                        unmoved.insert(name);
                    }
                    if dialog.abs() > 0.5 {
                        scrolled.push(format!("{at}: the dialog stands at {dialog:.1}"));
                    }
                }
            }
        }
    }
    println!(
        "\u{a7}8: {} card drawings, four keys each\n{}",
        cards,
        rows.join("\n")
    );
    assert!(
        scrolled.is_empty(),
        "the dialog scrolled on {} key(s):\n{}",
        scrolled.len(),
        scrolled.join("\n")
    );
    assert!(
        swallowed.is_empty(),
        "{} key(s) are not in the program's record:\n{}",
        swallowed.len(),
        swallowed.join("\n")
    );
    assert!(cards > 10, "only {cards} card drawings were measured");

    // **What the program does with a key it was given, recorded as it is** (§8's other two
    // bullets). A page key moves the app's reading surface; a list card has none, so on the two
    // cards whose own area scrolls without one, a page key is heard and moves nothing. The
    // cursor does not move either: `Page` is a page of text, never a page of rows (RFC 082
    // Handoff B §2), which is what every `cursor` column above shows.
    //
    // **Asserted as a set, so it cannot drift quietly.** This is a finding for the architect, not
    // a defect this handoff fixes: nothing is lost, the reader moves through both with the arrow
    // keys, and the card follows the cursor.
    let unmoved: Vec<&str> = unmoved.into_iter().collect();
    assert_eq!(
        unmoved,
        ["the palette", "the ref picker"],
        "the cards whose own area scrolls where a page key moves nothing have changed"
    );
    println!(
        "\u{a7}8: a page key is heard and moves nothing on {}: the program's page key moves its \
         reading surface, and a list card has none",
        unmoved.join(" and ")
    );
}

/// **A control that loses focus confirms nothing** (RFC 087 decision 10, handoff §9).
///
/// **Which cards draw Confirm, and what makes it available.** `card::confirm_control` draws the
/// control with a press message when the card allows one and **without one** when it does not --
/// wrapped, then, in the `CARD_CONFIRM_UNAVAILABLE` container, which is what makes an unavailable
/// Confirm a thing the keyboard cannot reach at all. Nine of this app's cards draw it (measured,
/// and the count is asserted below), in two families:
///
/// - **the eight confirmations**, where the gate is the program's reading latch
///   (`App::seen_whole_card`). Six of them fit their room, so the latch is already open when the
///   card opens; the three with a field are read to their end with **`Page Down`**, because `End`
///   belongs to the text being typed, and two of those are taller than their room (822 px and
///   898 px in 577 px at 1280 x 720) and need exactly one page;
/// - **the seal's consent**, where the gate is the consent itself.
///
/// **What can take it away again, and what cannot.** The reading latch does not close: a zoom
/// withdraws the *front end's* record of the viewport (rule 8) and the program's latch stays open,
/// measured here at 150 % with focus on Confirm -- Confirm stays available and keeps focus. So on
/// the eight confirmations the dangerous configuration is not reachable at all.
///
/// **On the consent card it is reachable, with no press on Confirm**: a reader Tabs to Confirm and
/// then **clicks the consent off**, which is `Message::Press(Key::Space)`, the message the
/// checkbox sends. That is the case this test is for, and what it measures there:
///
/// - Confirm is **no longer a control**: it is drawn inside the unavailable container, which
///   registers no focus target, so the keyboard cannot reach it;
/// - **nothing has focus** -- the live tree reports no focused control, which is what *loses
///   focus* means here;
/// - the next **`Enter`** is captured by nothing, is therefore given to the program, and **the
///   program's record does not change by one character**. Both gates agree: the view draws no
///   press, and `App` refuses the intent;
/// - the next **`Tab`** puts focus on a control that is really there.
///
/// **The run that shows this is not vacuous** is in the test itself: on every one of the nine,
/// `Enter` on an **available** Confirm *does* reach the program -- six go straight to *Loading* or
/// *Before you seal*, and the three with a field decline what was typed and grow a row. A test
/// that only ever saw nothing happen would pass with the control wired to nothing at all.
#[test]
fn rfc087_a_control_that_loses_focus_confirms_nothing() {
    let settings = harness::drawing(Preset::LightAaa);
    let mut drawn = Vec::new();
    for window in [harness::SMALL, harness::WINDOW] {
        for zoom in [1.0_f32, 1.5] {
            let size = harness::logical(window, zoom);
            let at_cell = format!("{}x{} at {}x", window.width, window.height, zoom);
            for (name, fixture, open) in scenes() {
                let mut reader = harness::Reader::open(fixture(), &settings, size);
                if let Some(key) = open {
                    reader.press(key);
                }
                if reader.survey().card_frame.is_none() {
                    continue;
                }
                // **Read to the end, as a reader reaches it**: the page key, which is the one a
                // card with a field leaves to the program.
                let mut pages = 0;
                while !reader.stikk().app().seen_whole_card() && pages < 12 {
                    reader.key(harness::named(iced::keyboard::key::Named::PageDown));
                    pages += 1;
                }
                if !confirm_is_a_control(&mut reader) {
                    continue;
                }
                let at = format!("{name}, {at_cell}");
                drawn.push(format!("{name} ({at_cell})"));
                reader.focus_on(crate::CARD_CONFIRM);

                // **The zoom that does not close the gate** (rule 8).
                let mut zoomed = harness::Reader::open(fixture(), &settings, size);
                if let Some(key) = open {
                    zoomed.press(key);
                }
                let mut pages = 0;
                while !zoomed.stikk().app().seen_whole_card() && pages < 12 {
                    zoomed.key(harness::named(iced::keyboard::key::Named::PageDown));
                    pages += 1;
                }
                zoomed.focus_on(crate::CARD_CONFIRM);
                zoomed.window_says(harness::logical(window, zoom * 1.5), zoom * 1.5);
                assert!(
                    zoomed.stikk().app().seen_whole_card() && confirm_is_a_control(&mut zoomed),
                    "{at}: a zoom closed the program's reading latch, so this card can draw \
                     Confirm unavailable under focus and the case below has to cover it too"
                );

                if name.contains("consent") {
                    // **The one card whose Confirm can be withdrawn with no press on Confirm.**
                    let before = reader.stikk().state_line();
                    reader.press(stikk_core::Key::Space);
                    assert!(
                        !confirm_is_a_control(&mut reader),
                        "{at}: the consent was withdrawn and Confirm is still a control"
                    );
                    let focused = focused_controls(&mut reader);
                    assert!(
                        focused.is_empty(),
                        "{at}: focus is on {focused:?} after the control under it was withdrawn"
                    );
                    let withdrawn = reader.stikk().state_line();
                    let heard = reader.key_as_the_window_hears_it(harness::named(
                        iced::keyboard::key::Named::Enter,
                    ));
                    assert!(
                        reader.stikk().state_line() == withdrawn,
                        "{at}: Enter after the consent was withdrawn changed the program's \
                         record\n  was {withdrawn}\n  now {}",
                        reader.stikk().state_line()
                    );
                    assert!(
                        heard.given,
                        "{at}: nothing had focus, so Enter should have reached the program"
                    );
                    reader.key_as_the_window_hears_it(harness::named(
                        iced::keyboard::key::Named::Tab,
                    ));
                    // **Tab goes on round the ring, and the ring is one stop shorter.** From
                    // Snora 0.78 the ring holds the card's controls and nothing else: the first
                    // follows the last, and **the card's own text is a stop only when the card
                    // opens** (RFC 092 F2, decision 2). Measured at 0.78, with Confirm present
                    // and with it withdrawn:
                    //
                    //   present:   confirm -> consent -> back -> confirm -> consent
                    //   withdrawn:            back -> consent -> back
                    //
                    // One press, one stop, in both. The ring loses Confirm's stop and keeps
                    // turning: no control is left unreachable and no press is swallowed.
                    //
                    // **What 0.77 did, kept here because the change is the finding**: the text
                    // was a stop in the ring, so the same presses walked
                    //
                    //   present:   confirm -> text -> consent -> back -> confirm
                    //   withdrawn:            consent -> back -> text -> consent
                    //
                    // and `Enter` reached the program once a press came round to that stop. At
                    // 0.78 it reaches the program **at opening only**, which is what the entry
                    // guard below holds (`card::confirm`'s *its entry is its text*).
                    let mut walked = Vec::new();
                    for _ in 1..=3 {
                        reader.key_as_the_window_hears_it(harness::named(
                            iced::keyboard::key::Named::Tab,
                        ));
                        walked.push(focused_controls(&mut reader));
                    }
                    let ring = [
                        vec![id_of(crate::CARD_BACK)],
                        vec![id_of(crate::CARD_CONSENT)],
                        vec![id_of(crate::CARD_BACK)],
                    ];
                    assert!(
                        walked == ring,
                        "{at}: Tab after the withdrawal walked {walked:?}, not {ring:?}"
                    );
                    // The same three presses, with Confirm still there, and the fourth back on it.
                    let mut base = harness::Reader::open(fixture(), &settings, size);
                    if let Some(key) = open {
                        base.press(key);
                    }
                    base.focus_on(crate::CARD_CONFIRM);
                    let mut baseline = Vec::new();
                    for _ in 1..=4 {
                        base.key_as_the_window_hears_it(harness::named(
                            iced::keyboard::key::Named::Tab,
                        ));
                        baseline.push(focused_controls(&mut base));
                    }
                    let with_confirm = [
                        vec![id_of(crate::CARD_CONSENT)],
                        vec![id_of(crate::CARD_BACK)],
                        vec![id_of(crate::CARD_CONFIRM)],
                        vec![id_of(crate::CARD_CONSENT)],
                    ];
                    assert!(
                        baseline == with_confirm,
                        "{at}: with Confirm there, Tab walks {baseline:?}, not {with_confirm:?}"
                    );
                    assert!(
                        before == withdrawn,
                        "{at}: the click itself moved the program"
                    );
                    continue;
                }

                // **The run that shows the nothing above is a real nothing**: the same control,
                // available, takes Enter and the program moves.
                let before = reader.stikk().state_line();
                reader
                    .key_as_the_window_hears_it(harness::named(iced::keyboard::key::Named::Enter));
                assert!(
                    reader.stikk().state_line() != before,
                    "{at}: Enter on an available Confirm changed nothing: {before}"
                );
            }
        }
    }
    let cards: std::collections::BTreeSet<&str> = drawn
        .iter()
        .map(|row| row.split(" (").next().unwrap_or(row))
        .collect();
    assert_eq!(
        cards.len(),
        9,
        "the cards that draw Confirm have changed: {cards:?}"
    );
    println!(
        "\u{a7}9: Confirm is drawn on {} card drawings, by {} cards:",
        drawn.len(),
        cards.len()
    );
    for card in &cards {
        println!("  {card}");
    }
}

/// Whether Confirm is a control the keyboard can reach in the live tree -- see
/// [`crate::CARD_CONFIRM_UNAVAILABLE`] for why an unavailable one is not.
fn confirm_is_a_control(reader: &mut harness::Reader) -> bool {
    reader
        .survey()
        .controls
        .iter()
        .any(|control| control.id.as_ref() == Some(&iced::widget::Id::from(crate::CARD_CONFIRM)))
}

/// One control id, as [`focused_controls`] prints it.
fn id_of(id: &'static str) -> String {
    format!("{:?}", Some(iced::widget::Id::from(id)))
}

/// Every control the live tree reports focus on, by id.
fn focused_controls(reader: &mut harness::Reader) -> Vec<String> {
    reader
        .survey()
        .controls
        .iter()
        .filter(|control| control.focused)
        .map(|control| format!("{:?}", control.id))
        .collect()
}

/// **Where a card's own cursor stands**, for the three overlays that have one -- `Stikk`'s own
/// `cursor_in_card`, which is private, read here from the public state it reads.
fn card_cursor(app: &App) -> Option<usize> {
    match app.top_card()?.0 {
        stikk_app::Overlay::ActionList { cursor, .. }
        | stikk_app::Overlay::Palette { cursor, .. }
        | stikk_app::Overlay::RefPicker { cursor, .. } => Some(*cursor),
        _ => None,
    }
}

/// **The same drawing, rendered** -- the emulator, so the key that moved the cursor is performed.
fn capture(fixture: fn() -> App, zoom: f32, window: iced::Size) -> harness::Picture {
    let mut settings = harness::drawing(Preset::LightAaa);
    settings.overrides = harness::stikk_overrides();
    harness::picture_after(
        fixture,
        &settings,
        harness::logical(window, zoom),
        harness::desktop_of(Preset::LightAaa),
        None,
        &[crate::Message::Key(
            iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown),
            iced::keyboard::Modifiers::empty(),
            false,
        )],
    )
}

/// **How much of an area is not the colour behind it** -- the share of pixels that carry ink.
fn ink_share(picture: &harness::Picture, area: Rectangle, fill: snora::design::Color) -> f32 {
    let colours = picture.colours_in(area);
    let total: usize = colours.iter().map(|(_, n)| n).sum();
    if total == 0 {
        return 0.0;
    }
    let ink: usize = colours
        .iter()
        .filter(|(colour, _)| {
            (colour.r - fill.r).abs() + (colour.g - fill.g).abs() + (colour.b - fill.b).abs() > 0.08
        })
        .map(|(_, n)| n)
        .sum();
    ink as f32 / total as f32
}

/// **A picture, as a PPM** -- three bytes a pixel, no library. `section6.sh` turns it into a PNG.
fn write_ppm(path: &str, picture: &harness::Picture) {
    let mut out = format!("P6\n{} {}\n255\n", picture.width, picture.height).into_bytes();
    for pixel in picture.rgba.as_chunks::<4>().0 {
        out.extend_from_slice(&pixel[..3]);
    }
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir).expect("a capture directory can be made");
    }
    std::fs::write(path, out).expect("the capture is written");
}

/// **The colour a mark was drawn in, read off a picture**: the colour in `area` that stands
/// furthest off `behind`, among those covering at least `share` of it.
///
/// A glyph's or an edge's core colour is one entry in [`harness::Picture::colours_in`] and its
/// antialiasing is a crowd of rare ones, each of them *weaker* than the core -- so the extreme is
/// the colour the thing was drawn in, and a share keeps a stray pixel from standing in for it.
/// `share` of `0.0` reads the extreme whatever its count, which is what a few pixels of a small
/// italic hint come to.
fn drawn_in(
    picture: &harness::Picture,
    area: Rectangle,
    behind: snora::design::Color,
    share: f32,
) -> Option<snora::design::Color> {
    let colours = picture.colours_in(area);
    let total: usize = colours.iter().map(|(_, n)| n).sum();
    #[allow(clippy::cast_precision_loss)]
    let enough = |n: usize| n as f32 >= share * total as f32;
    colours
        .into_iter()
        .filter(|&(_, n)| enough(n))
        .map(|(colour, _)| colour)
        .max_by(|a, b| {
            snora::design::contrast::contrast_ratio(*a, behind)
                .total_cmp(&snora::design::contrast::contrast_ratio(*b, behind))
        })
}

/// **Decision 5's measurement: the field is Snora's, and what it draws is measured** (RFC 087 §5).
///
/// Until 0.77 the palette drew `iced::widget::text_input`, whose edge iced draws at 1.54–1.65 : 1
/// and whose hint at 1.00–1.10 : 1 (`snora-widgets`' `text_input` module doc, RFC-151 Unit 0) --
/// neither of them a thing the readers this app is for can see. Snora's field takes all three from
/// the tokens, and this measures what it draws:
///
/// - **the edge at rest**, against the field's own fill, at [`mark_floor`]: an edge is a line;
/// - **the edge focused**, the same;
/// - **the hint**, against that fill, at [`label_floor`]: it is words, and not a mark;
/// - **the height**, at or above rule 5's 44 px, at every zoom;
/// - **the hint's ink**, in pixels, so the record carries what the field's own text measured and
///   not only what its role is called.
///
/// **Read off the picture, not off the tokens.** Snora's `Ink` -- the field's own colours for a
/// theme -- is private to `snora-widgets`, and the roles it names are not stikk's to assume. So
/// each colour is the one the pixels were drawn in ([`drawn_in`]), and the fill the field's own
/// dominant colour.
///
/// **Both states are drawings of this app**, not states a test put the widget in: the palette opens
/// with focus *off* the field -- its edge is then `text_secondary` -- and **one Tab is what puts
/// focus there**, which is the key section 10 measures. So "at rest" is the picture of the card as
/// it opens, and "focused" the picture after that one press.
///
/// **The text size is reported and nothing is styled** (decision 5): Snora draws the field's text
/// at `Typography::label`, which is 14 px against the body's 16 px, **below rule 2's 16 px floor**.
/// Styling it back is what decision 5 forbids, so the number is a finding for the architect and
/// this test asserts nothing about it.
#[test]
fn rfc087_snoras_field_has_an_edge_a_hint_and_the_room_rule_5_asks() {
    let ratio = snora::design::contrast::contrast_ratio;
    let tab = crate::Message::Key(
        iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab),
        iced::keyboard::Modifiers::empty(),
        false,
    );
    let mut rows = Vec::new();
    let mut below = Vec::new();
    let mut sizes = Vec::new();

    // **The colours over the presets and the two window sizes** (§5: *all four presets, both
    // window sizes, as one table*), and **the room over the zooms as well**, which is what §5 asks
    // of the height. A cell costs two screenshots, and colour is a fact of the preset: measured,
    // every ratio below is the same at 1.5x as at 1x, to the hundredth. The height is a layout and
    // costs nothing, so it is measured at every cell of the matrix, below.
    for preset in Preset::every() {
        for window in [harness::WINDOW, harness::SMALL] {
            let zoom = 1.0_f32;
            let settings = harness::drawing(preset);
            let size = harness::logical(window, zoom);
            let desktop = harness::desktop_of(preset);
            let screen = scene(harness::on_palette, None, preset, zoom, window);
            let field = screen
                .survey()
                .named(crate::CARD_FILTER)
                .expect("the palette draws a field")
                .bounds;
            let at_rest = harness::picture(harness::on_palette, &settings, size, desktop, None);
            let focused = harness::picture_after(
                harness::on_palette,
                &settings,
                size,
                desktop,
                None,
                std::slice::from_ref(&tab),
            );
            // The field's own fill, and the strip its edge is drawn in: a band across the top, clear
            // of the rounded corners at either end.
            let inside = Rectangle {
                x: field.x + 4.0,
                y: field.y + 4.0,
                width: field.width - 8.0,
                height: field.height - 8.0,
            };
            let edge_strip = Rectangle {
                x: field.x + 8.0,
                y: field.y,
                width: field.width - 16.0,
                height: 2.0,
            };
            let fill = at_rest
                .colours_in(inside)
                .first()
                .map(|&(colour, _)| colour)
                .expect("the field has a fill");

            let high = preset.is_high_contrast();
            let mark = stikk_gui_design::mark_floor(high);
            let label = stikk_gui_design::label_floor(high);
            // **A tenth of the strip**: the edge covers a third of it at rest and two thirds focused
            // (measured), and a stray antialiased pixel covers far less.
            let mut parts = vec![
                (
                    "the edge at rest",
                    drawn_in(&at_rest, edge_strip, fill, 0.1),
                    mark,
                ),
                (
                    "the edge focused",
                    drawn_in(&focused, edge_strip, fill, 0.1),
                    mark,
                ),
                // **The hint is read at rest**, because a focused field draws a caret in the value's
                // own colour -- stronger than the hint -- and the caret is not what rule 3 asks about.
                ("the hint", drawn_in(&at_rest, inside, fill, 0.0), label),
            ];
            for (part, colour, floor) in parts.drain(..) {
                let Some(colour) = colour else {
                    below.push(format!(
                        "{} {zoom}x {}x{}: {part} was not drawn at all",
                        preset.name(),
                        window.width,
                        window.height
                    ));
                    continue;
                };
                let got = ratio(colour, fill);
                rows.push(format!(
                    "  {:9} {zoom}x {:4}x{:3} {part:17} {got:6.2} : 1  floor {floor:4.1}  {}",
                    preset.name(),
                    window.width,
                    window.height,
                    if got >= floor { "pass" } else { "FAIL" }
                ));
                if got < floor {
                    below.push(format!(
                        "{} {zoom}x {}x{}: {part} measured {got:.2} : 1, below {floor} : 1",
                        preset.name(),
                        window.width,
                        window.height
                    ));
                }
            }

            // **What the field's text measured**, so the record carries a figure and not only a role's
            // name: the hint's ink, top to bottom, inside the field.
            let ink = ink_height(&at_rest, inside, fill);
            let tokens = stikk_gui_design::tokens(preset, harness::stikk_overrides());
            sizes.push(format!(
                "  {:9} {zoom}x {:4}x{:3} field {:5.1} px high, hint ink {ink:2} px, label {} px, \
             body {} px",
                preset.name(),
                window.width,
                window.height,
                field.height,
                tokens.typography.label.size,
                tokens.typography.body.size
            ));
        }
    }

    // **Rule 5's room, at every cell of the matrix** -- which the field now takes from Snora
    // rather than from a padding this app worked out. A layout, not a picture: all sixteen cells
    // cost what one screenshot costs.
    for (preset, zoom, window) in harness::matrix() {
        let field = scene(harness::on_palette, None, preset, zoom, window)
            .survey()
            .named(crate::CARD_FILTER)
            .expect("the palette draws a field")
            .bounds;
        rows.push(format!(
            "  {:9} {zoom}x {:4}x{:3} {:17} {:6.1} px   floor {TARGET:4.1}  {}",
            preset.name(),
            window.width,
            window.height,
            "the height",
            field.height,
            if field.height >= TARGET - 0.1 {
                "pass"
            } else {
                "FAIL"
            }
        ));
        if field.height < TARGET - 0.1 {
            below.push(format!(
                "{} {zoom}x {}x{}: the field is {} px high, under {TARGET} px",
                preset.name(),
                window.width,
                window.height,
                field.height
            ));
        }
    }

    println!(
        "RFC 087 decision 5 RECORD -- Snora's field, {} measurements:\n{}\n\nthe room and the \
         text:\n{}",
        rows.len(),
        rows.join("\n"),
        sizes.join("\n")
    );
    assert!(
        below.is_empty(),
        "the field is below its floors in {} cell(s):\n  {}",
        below.len(),
        below.join("\n  ")
    );
}

/// **How tall what was drawn inside `area` measures**, in whole pixels: the first row of pixels
/// that is not all `fill` to the last. For the field's hint, which is the one text in this window
/// no tree walk reports -- it belongs to the widget, not to a `text` of the app's.
fn ink_height(picture: &harness::Picture, area: Rectangle, fill: snora::design::Color) -> u32 {
    let same = |a: snora::design::Color, b: snora::design::Color| {
        let byte = |v: f32| (v * 255.0).round() as i32;
        byte(a.r) == byte(b.r) && byte(a.g) == byte(b.g) && byte(a.b) == byte(b.b)
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (x0, y0) = (area.x.max(0.0) as u32, area.y.max(0.0) as u32);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (x1, y1) = (
        (area.x + area.width).max(0.0) as u32,
        (area.y + area.height).max(0.0) as u32,
    );
    let mut first = None;
    let mut last = None;
    for y in y0..y1 {
        let inked = (x0..x1).any(|x| picture.at(x, y).is_some_and(|c| !same(c, fill)));
        if inked {
            first.get_or_insert(y);
            last = Some(y);
        }
    }
    match (first, last) {
        (Some(first), Some(last)) => last - first + 1,
        _ => 0,
    }
}

/// **Rule 3, H — the marks.** A line, the focus ring and a scrollable's thumb each meet the mark
/// floor: 3 : 1, and 4.5 : 1 in the high-contrast presets.
///
/// **The thumb is why this test exists.** RFC 070 Handoff A's review measured iced's own at
/// **1.45 : 1** against its track and **1.56 : 1** against the card, off this handoff's own
/// capture. It is the mark that tells a reader where they are in a long card and how much is left
/// — the reason rule 4 reserves room for it at all — and at that contrast the readers this app is
/// for cannot see it.
#[test]
fn every_mark_meets_the_mark_floor() {
    // **Two scenes, so both bars are measured**: the card's own, and the body's with no card over
    // it. Orientation at its longest is the screen that scrolls without one.
    let scenes: [Scene; 2] = [
        (
            "the Glossary's bar",
            harness::on_orientation,
            Some(stikk_core::Key::Help),
        ),
        (
            "the body's bar",
            harness::on_orientation_at_its_longest,
            None,
        ),
    ];
    let mut measured = 0;
    for (name, fixture, open) in scenes {
        for preset in Preset::every() {
            for zoom in [1.0_f32, 1.5] {
                let screen = scene(fixture, open, preset, zoom, harness::WINDOW);
                let mode = harness::desktop_of(preset);
                let picture = harness::picture(
                    fixture,
                    &harness::drawing(preset),
                    harness::logical(harness::WINDOW, zoom),
                    mode,
                    open,
                );
                let found = marks_below_their_floor(
                    &screen,
                    &picture,
                    preset,
                    &stikk_gui_design::tokens(preset, harness::stikk_overrides()),
                );
                assert!(
                    found.is_empty(),
                    "{name}, {} at {zoom}x:\n{}",
                    preset.name(),
                    found.join("\n")
                );
                measured += 1;
            }
        }
    }
    println!("rule 3: {measured} cells of marks measured, every one at or above its floor");
}

/// **Decision 8's measurement: the ring's guard reads the colour that is drawn** (RFC 087 F9).
///
/// Snora has drawn the focus ring in `palette.focus` since 0.75; `FocusTokens::ring_color`, which
/// rule 3's mark guard read until 0.77, is deprecated and drawn nowhere -- it is removed in 0.78.
/// **In the four presets this app draws the two happen to agree**, so the guard went on passing
/// while measuring a number the window had stopped using. That is the whole defect: a guard that
/// reads the wrong field is not a guard, however green it is.
///
/// This records two things:
/// - **what the ring measures now,** `palette.focus` against each of the three surfaces a control
///   of this app is drawn on, in every preset;
/// - **that the guard would say so**, put to a token bundle whose `palette.focus` is the page's own
///   colour -- 1.00 : 1, as low as a mark can be -- with `focus.ring_color` left exactly as the
///   preset set it. The guard reports the ring. **Read by the old field it would not**, which is
///   `fails-without.sh`'s section 7 case: the row reverted to `focus.ring_color` and this test
///   failing on the same doctored bundle.
///
/// **Nothing is doctored about the drawing**: the picture is the real scene's, because the ring's
/// colour is a fact of the tokens and not of the pixels -- the reason the guard reads it from the
/// tokens at all is written where it does so.
#[test]
fn rfc087_the_rings_guard_measures_the_colour_that_is_drawn() {
    let ratio = snora::design::contrast::contrast_ratio;
    let mut rows = Vec::new();
    let mut below = Vec::new();
    for preset in Preset::every() {
        let tokens = stikk_gui_design::tokens(preset, harness::stikk_overrides());
        let p = &tokens.palette;
        let floor = stikk_gui_design::mark_floor(preset.is_high_contrast());
        for (surface, name) in [
            (p.background, "the page"),
            (p.surface, "a card"),
            (p.surface_raised, "a raised card"),
        ] {
            let got = ratio(p.focus, surface);
            rows.push(format!(
                "  {:9} the ring on {name:15} {got:6.2} : 1  floor {floor:4.1}  {}",
                preset.name(),
                if got >= floor { "pass" } else { "FAIL" }
            ));
            if got < floor {
                below.push(format!(
                    "{}: the ring on {name} measured {got:.2} : 1, below {floor} : 1",
                    preset.name()
                ));
            }
        }
    }
    println!(
        "RFC 087 decision 8 RECORD -- the focus ring, from `palette.focus`:\n{}",
        rows.join("\n")
    );
    assert!(
        below.is_empty(),
        "the ring is below the mark floor in {} cell(s):\n  {}",
        below.len(),
        below.join("\n  ")
    );

    // **The run that says the guard reads this field**: a bundle whose ring colour is the page's
    // own, with `focus.ring_color` left as the preset set it.
    let preset = Preset::LightAaa;
    let settings = harness::drawing(preset);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.desktop_says(harness::desktop_of(preset));
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);
    let picture = harness::picture(
        harness::on_orientation,
        &settings,
        size,
        harness::desktop_of(preset),
        Some(stikk_core::Key::Help),
    );
    let mut doctored = stikk_gui_design::tokens(preset, harness::stikk_overrides());
    doctored.palette.focus = doctored.palette.background;
    let found = marks_below_their_floor(&screen, &picture, preset, &doctored);
    let rings: Vec<&String> = found.iter().filter(|f| f.contains("focus ring")).collect();
    assert!(
        !rings.is_empty(),
        "a ring drawn in the page's own colour is a mark nobody can see, and the guard said \
         nothing about it: {found:?}"
    );
    println!("the guard on a ring at 1.00 : 1: {:?}", rings.first());
}

/// **The run that fails it:** iced's own scrollbar, which is what the review measured at
/// 1.45 : 1.
#[test]
fn without_the_thumbs_contrast_the_mark_floor_fails() {
    let mut below = Vec::new();
    for preset in Preset::every() {
        let mut settings = harness::drawing(preset);
        settings.overrides = settings.overrides.without_scrollbar_contrast();
        let size = harness::logical(harness::WINDOW, 1.0);
        let mut screen = Screen::open(harness::on_orientation(), &settings, size);
        screen.desktop_says(harness::desktop_of(preset));
        screen.window_says(size, 1.0);
        screen.press(stikk_core::Key::Help);
        let picture = harness::picture(
            harness::on_orientation,
            &settings,
            size,
            harness::desktop_of(preset),
            Some(stikk_core::Key::Help),
        );
        for finding in marks_below_their_floor(
            &screen,
            &picture,
            preset,
            &stikk_gui_design::tokens(preset, settings.overrides),
        ) {
            if finding.contains("thumb") {
                below.push(format!("{}: {finding}", preset.name()));
            }
        }
    }
    assert!(
        !below.is_empty(),
        "with iced's own scrollbar the thumb is below the mark floor"
    );
    println!(
        "rule 3's failing run, the thumb: {} presets below the floor, the first being {:?}",
        below.len(),
        below.first()
    );
}

// ---------------------------------------------------------------------------------------------
// C2 — a key and its action are one unit
// ---------------------------------------------------------------------------------------------

/// **C2, H: no key-and-action pair is laid out across two lines.** Held by
/// [`the_tree_rules_over_one_survey_of_each_cell`].
///
/// Each pair is its own text with `Wrapping::None`, so a pair that is one line tall **cannot**
/// have its key on one line and its action on another: the row can only break between pairs. The
/// assertion is therefore that every pair the catalog offers here is in the tree as one text,
/// exactly one `meta` line high.
fn key_pairs(
    at: &Cell,
    survey: &harness::Survey,
    screen: &Screen,
    findings: &mut Vec<String>,
) -> usize {
    let one_line = snora::design::Typography::default_roles().body_small;
    let one_line = one_line.size * one_line.line_height;
    let here = screen.stikk().keys_here();
    let mut measured = 0;
    for entry in crate::words::key_line_entries(&here) {
        let Some(drawn) = survey.texts.iter().find(|text| text.content == entry) else {
            findings.push(format!(
                "{at}: the key line does not draw {entry:?} as one text; it draws:\n{:#?}",
                survey.texts.iter().map(|t| &t.content).collect::<Vec<_>>()
            ));
            continue;
        };
        if (drawn.bounds.height - one_line).abs() > 0.1 {
            findings.push(format!(
                "{at}: {entry:?} was laid out {} high, which is more than one line — its key and \
                 its action are not together",
                drawn.bounds.height,
            ));
        }
        measured += 1;
    }
    measured
}

/// **The run that fails it:** the key line as one string, which is the shape a real window broke
/// between `v` and `Verify the repository` at 1280 × 720.
///
/// One string is one text, and at this width it is laid out **two lines high** — so it is not
/// true of that shape that every pair is a one-line text, and where it breaks is the layout's
/// choice rather than the drawing's. That is the defect C2 removes.
#[test]
fn as_one_string_the_key_line_is_more_than_one_line() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_history(), &settings, size);
    screen.window_says(size, 1.0);

    let one_line = snora::design::Typography::default_roles().body_small;
    let one_line = one_line.size * one_line.line_height;
    let joined = crate::words::key_line_as_one_string(&screen.stikk().keys_here());

    let before = screen.texts_drawn_with(crate::shell::Draws {
        key_pairs: false,
        ..crate::shell::Draws::shipped()
    });
    let drawn = before
        .iter()
        .find(|text| text.content == joined)
        .expect("the one-string key line is in the tree");
    assert!(
        drawn.bounds.height > one_line + 0.1,
        "the one-string key line is {} high, which is one line — this run has to show it wrapping",
        drawn.bounds.height
    );
    println!(
        "C2's failing run: as one string the key line is laid out {} high, {} lines of {one_line}",
        drawn.bounds.height,
        (drawn.bounds.height / one_line).round()
    );

    // And the shape that ships draws the same keys as separate one-line texts.
    let after = screen.texts();
    assert!(
        after.iter().all(|text| text.content != joined),
        "the shipped shape draws no joined key line"
    );
}

// ---------------------------------------------------------------------------------------------
// §1.5 — the thumb's length is iced's, and cannot be set
// ---------------------------------------------------------------------------------------------

/// **How long the thumb is drawn, in logical pixels**, and the surface behind it.
///
/// The thumb is located by **the colour the design crate's own style gives it** rather than by
/// coverage. `thumb_and_surface` above finds it by taking the colour that covers at least a
/// twentieth of the bar — which is right for a contrast measurement, where the question is *which
/// colour is the mark*, and wrong here, where the answer being measured is **how little of the bar
/// the thumb covers**. At 200 % it covers about a thirtieth.
fn thumb_length(
    picture: &harness::Picture,
    bar: Rectangle,
    thumb: snora::design::Color,
) -> Option<f32> {
    let same = |a: snora::design::Color| {
        let byte = |v: f32| (v * 255.0).round() as i32;
        byte(a.r) == byte(thumb.r) && byte(a.g) == byte(thumb.g) && byte(a.b) == byte(thumb.b)
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (x0, y0) = (bar.x.max(0.0) as u32, bar.y.max(0.0) as u32);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (x1, y1) = (
        (bar.x + bar.width).max(0.0).ceil() as u32,
        (bar.y + bar.height).max(0.0).ceil() as u32,
    );
    let mut rows = 0_u32;
    for y in y0..y1.min(picture.height) {
        if (x0..x1.min(picture.width)).any(|x| picture.at(x, y).is_some_and(same)) {
            rows += 1;
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let drawn = rows as f32;
    (rows > 0).then_some(drawn)
}

/// The colour the design crate's style gives an idle thumb, for a measurement that has to find it.
fn idle_thumb_colour(preset: Preset) -> snora::design::Color {
    let tokens = stikk_gui_design::tokens(preset, harness::stikk_overrides());
    let theme = stikk_gui_design::theme(preset, harness::stikk_overrides());
    let style = stikk_gui_design::scrollbar(
        &tokens,
        harness::stikk_overrides(),
        &theme,
        iced::widget::scrollable::Status::Active {
            is_horizontal_scrollbar_disabled: true,
            is_vertical_scrollbar_disabled: false,
        },
    );
    match style.vertical_rail.scroller.background {
        iced::Background::Color(colour) => snora::design::Color {
            r: colour.r,
            g: colour.g,
            b: colour.b,
            a: colour.a,
        },
        other => panic!("the thumb is a flat colour, not {other:?}"),
    }
}

/// **§1.5: the thumb's length is iced's own, and iced 0.14 gives no way to set a minimum.**
///
/// Handoff A's review read the 200 % Glossary capture and found the thumb *"a square of about 10
/// logical pixels"*: its contrast is right now, but a mark that small is hard to find, and a
/// pointer has a 10-pixel target. **Where I looked, in `iced_widget-0.14.2`:**
///
/// - the length is computed inside `Scrollable`'s own layout —
///   `(scrollbar_bounds.height * ratio).max(2.0)` (`src/scrollable.rs:1997-1998`), with iced's own
///   comment *"min height for easier grabbing with super tall content"*. **2 logical pixels is the
///   only floor there is**, and it is a literal;
/// - the builder, `scrollable::Scrollbar`, has `width`, `margin`, `scroller_width`, `anchor` and
///   `spacing` and nothing else (`src/scrollable.rs:300-387`). None of them touches the length;
/// - the style types cannot either: `scrollable::Rail` carries a background, a border and a
///   `Scroller`, and `Scroller` is a `background` and a `border`
///   (`src/scrollable.rs:2286-2302`). Nothing in a style is geometry.
///
/// **So it is left**, as §1.5 says: it is iced's, not stikk's to fork. What this test does instead
/// is **record the number at each zoom** and hold iced to the formula, so the day a release adds a
/// minimum — or changes that 2.0 — this test says so rather than a reader having to re-read the
/// source.
#[test]
fn the_thumbs_length_is_iceds_own_and_has_no_minimum_to_set() {
    let preset = Preset::DarkAaa;
    let thumb = idle_thumb_colour(preset);
    let mut record = Vec::new();
    for zoom in [1.0_f32, 1.5, 2.0] {
        let size = harness::logical(harness::WINDOW, zoom);
        let screen = scene(
            harness::on_orientation,
            Some(stikk_core::Key::Help),
            preset,
            zoom,
            harness::WINDOW,
        );
        let picture = harness::picture(
            harness::on_orientation,
            &harness::drawing(preset),
            size,
            crate::theme::Desktop::dark(),
            Some(stikk_core::Key::Help),
        );
        let frame = screen.card_frame().expect("the card is open");
        let card = screen
            .scrollables()
            .into_iter()
            .filter(harness::ScrollBox::scrolls)
            .find(|scrollable| covers(frame, scrollable.bounds))
            .expect("the card's own scrolling surface");
        let bar = Rectangle {
            x: card.bounds.x + card.bounds.width - BAR_WIDTH,
            y: card.bounds.y,
            width: BAR_WIDTH,
            height: card.bounds.height,
        };
        let drawn = thumb_length(&picture, bar, thumb).expect("the thumb is drawn");
        // iced's own formula, from `src/scrollable.rs:1997-1998`.
        let ratio = card.bounds.height / card.content.height;
        let iceds = (bar.height * ratio).max(2.0);
        assert!(
            (drawn - iceds).abs() <= 2.0,
            "at {zoom}x the thumb was drawn {drawn} long and iced's own formula gives {iceds} \
             (bar {}, content {}) — if these have parted, iced has changed what §1.5 measured",
            bar.height,
            card.content.height,
        );
        record.push(format!(
            "{zoom}x: {drawn:.0} px of a {:.0} px bar",
            bar.height
        ));
    }
    println!(
        "§1.5: iced 0.14.2 has no scroller-length setting — the thumb measured {} (the only floor \
         in iced is a 2 px literal, `scrollable.rs:1997`)",
        record.join(", ")
    );
}

// ---------------------------------------------------------------------------------------------
// Rule 4 — a card takes the room it is given, and never more
// ---------------------------------------------------------------------------------------------

/// By how much a rectangle hangs off a viewport of `size`, or `None` when it is inside it.
fn hangs_off(frame: Rectangle, size: iced::Size) -> Option<f32> {
    let over = (frame.x + frame.width - size.width).max(-frame.x);
    (over > 0.1).then_some(over)
}

/// **Rule 4, H: the card's frame is inside the window at every cell of the matrix.**
///
/// `stikk_gui_design::card_width` says *"at most, not exactly"* and gives the reason: a fixed width
/// is a layout that depends on the window being big enough for it. **The call site did not say the
/// same thing.** `3820c75`'s message claimed the card had been changed to take the room it is
/// given, and that edit was never in the commit: the card asked for a fixed 560 logical pixels in a
/// viewport that is 533 wide at 800 × 600 at 150 %. It now asks to fill, up to 560.
///
/// **And the defect the message claimed was not there** (measured, both ways round, 2026-11-29):
/// with the fixed width the narrowest card was **501** logical pixels and nothing hung off, because
/// iced clamps a `Length::Fixed` to the limits it was given —
/// `amount.min(self.max.width).max(self.min.width)`
/// (`iced_core-0.14.0/src/layout/limits.rs:54-68`). With `Fill` and a maximum the number is the
/// same 501. So this change says what the layout means instead of depending on that clamp, and
/// changes no pixel.
///
/// **This guard cannot be failed by any width a container can be given**, for that same reason:
/// `Fixed`, `min_width` and `max_width` are all clamped into the limits before a frame is laid out.
/// Its falsifiable neighbour is **`label_fit`, inside
/// [`the_tree_rules_over_one_survey_of_each_cell`]**, which measures the text rather than the frame
/// and has a failing run of its own. It was a test of its own,
/// `every_label_fits_and_is_clear_of_the_scrollbar`, until `edd5458` (2026-11-29) made the four
/// rules one survey per cell; this doc still named it, and **so does `ci.yml`'s two-font step**,
/// whose filter has selected no test since (RFC 087 Handoff A, review v5's stop). What this one
/// adds is the frame itself, so the day a layout **does** get past the limits — a `Row` of fixed children overflows
/// its parent, which is iced's own documented behaviour — it is a finding and not a silent clip.
/// Its own predicate is put to a frame that hangs off, below, so it is not vacuous.
#[test]
fn a_card_never_asks_for_more_width_than_the_window_gives_it() {
    let mut narrowest = f32::INFINITY;
    let mut cells = 0;
    for (preset, zoom, window) in harness::matrix() {
        let size = harness::logical(window, zoom);
        let screen = scene(
            harness::on_orientation,
            Some(stikk_core::Key::Help),
            preset,
            zoom,
            window,
        );
        let frame = screen.card_frame().expect("the card is open");
        assert!(
            hangs_off(frame, size).is_none(),
            "{} at {zoom}x {}x{}: the card was laid out {:?} in a viewport {} wide — it hangs off \
             the end by {:?}",
            preset.name(),
            window.width,
            window.height,
            frame,
            size.width,
            hangs_off(frame, size),
        );
        narrowest = narrowest.min(frame.width);
        cells += 1;
    }
    println!(
        "rule 4: {cells} cells of the matrix, every card inside its window; the narrowest was \
         {narrowest:.0} logical pixels wide (at most {})",
        stikk_gui_design::card_width()
    );
}

/// **The run that fails it:** the same predicate, on the frame a fixed 560-pixel card *would* have
/// had at 800 × 600 at 150 % if iced had honoured the width it was given.
///
/// This is the shape the claim in `3820c75` described. Measured against the real layout it never
/// happened — which is the finding — so what is put to the guard here is the geometry itself.
#[test]
fn the_card_guard_catches_a_frame_that_hangs_off_the_window() {
    let size = harness::logical(harness::SMALL, 1.5);
    assert!(
        size.width < stikk_gui_design::card_width(),
        "the premise: at {}x{} at 150 % the viewport is {} wide, narrower than a card's {}",
        harness::SMALL.width,
        harness::SMALL.height,
        size.width,
        stikk_gui_design::card_width()
    );
    // Centred, as Snora's dialog slot centres it, at the width it asked for.
    let unclamped = Rectangle {
        x: (size.width - stikk_gui_design::card_width()) / 2.0,
        y: 0.0,
        width: stikk_gui_design::card_width(),
        height: size.height,
    };
    let over = hangs_off(unclamped, size).expect("a 560-wide card in 533 hangs off");
    assert!((over - 13.5).abs() <= 0.6, "it hangs off by {over}");
    println!(
        "rule 4's failing run: a {} px card centred in a {} px viewport hangs off by {over:.1} px \
         each side — the shape iced's own clamp is what prevented",
        stikk_gui_design::card_width(),
        size.width
    );
}

// ---------------------------------------------------------------------------------------------
// Rule 5 — the zoom: four steps, by key, remembered
// ---------------------------------------------------------------------------------------------

/// A screen with its viewport confirmed, which is what rule 8 needs before anything is read.
fn confirmed(settings: &crate::Settings, size: iced::Size) -> Screen {
    let mut screen = Screen::open(harness::on_orientation(), settings, size);
    screen.window_says(size, 1.0);
    assert!(
        screen.stikk().viewport().confirmed(),
        "the window has answered for itself"
    );
    screen
}

/// One zoom key, as a window sends it: `Ctrl` and the character.
fn zoom_key(screen: &mut Screen, character: &str) {
    screen.key_with(
        harness::character(character),
        iced::keyboard::Modifiers::CTRL,
    );
}

/// **Rule 5, H: the four steps, by key, and the ends of the range are stated** (§2).
///
/// 200 % is deliberately not offered, so `Ctrl +` at 150 % does **not** silently do nothing: the
/// window says it is as large as it goes (rule 9).
#[test]
fn the_zoom_keys_walk_the_four_steps_and_say_where_they_stop() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = confirmed(&settings, size);
    assert_eq!(screen.stikk().zoom(), stikk_state::Zoom::Hundred);

    let mut walked = vec![screen.stikk().zoom().percent()];
    for _ in 0..4 {
        zoom_key(&mut screen, "+");
        walked.push(screen.stikk().zoom().percent());
    }
    assert_eq!(
        walked,
        [100, 115, 130, 150, 150],
        "four steps, and the fourth press does not invent a fifth"
    );
    assert_eq!(
        screen.stikk().notice(),
        Some(crate::words::Say::ZoomLargest.template()),
        "and the window says so rather than doing nothing in silence"
    );
    assert!(
        (screen.stikk().scale_factor() - 1.5).abs() < f32::EPSILON,
        "150 % is iced's scale factor 1.5, not a font size"
    );

    // And back down, with the same answer at the bottom.
    let mut walked = vec![screen.stikk().zoom().percent()];
    for _ in 0..4 {
        zoom_key(&mut screen, "-");
        walked.push(screen.stikk().zoom().percent());
    }
    assert_eq!(walked, [150, 130, 115, 100, 100]);
    assert_eq!(
        screen.stikk().notice(),
        Some(crate::words::Say::ZoomSmallest.template())
    );

    // `Ctrl 0` is the way back from anywhere, and is never refused.
    zoom_key(&mut screen, "+");
    zoom_key(&mut screen, "+");
    assert_eq!(screen.stikk().zoom().percent(), 130);
    zoom_key(&mut screen, "0");
    assert_eq!(screen.stikk().zoom().percent(), 100);
    assert_eq!(screen.stikk().notice(), None, "it did what was asked");
    // `Ctrl =` is the second key for larger text, for a keyboard where `+` needs Shift.
    zoom_key(&mut screen, "=");
    assert_eq!(screen.stikk().zoom().percent(), 115);
    println!("rule 5: the zoom walked 100 -> 150 -> 100 by key, and said so at both ends");
}

/// **Rule 8 through a zoom change** (§2): a zoom changes the viewport, so nothing may be reported
/// as read between the change and the window's next confirmation — **and a card already read stays
/// read**, because that latch is the program's.
#[test]
fn no_reading_is_reported_between_a_zoom_and_the_windows_next_answer() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = confirmed(&settings, size);
    screen.press(stikk_core::Key::Help);
    let surface = screen
        .stikk()
        .app()
        .top_card()
        .map(|(_, surface)| surface)
        .expect("the Glossary is open");
    screen.stikk_mut().offer_reading(stikk_app::Reading {
        surface,
        more_above: true,
        at_end: true,
    });
    assert!(
        screen.stikk().app().seen_whole_card(),
        "the card was read at 100 %"
    );

    zoom_key(&mut screen, "+");
    assert!(
        !screen.stikk().viewport().confirmed(),
        "the zoom withdrew the confirmation: the app lays out against a size the window has not \
         answered for"
    );
    assert!(
        screen.stikk().app().seen_whole_card(),
        "and the card stays read — the latch is the program's, and a zoom is not an unreading"
    );

    // A reading offered now is refused, and nothing reaches the program.
    screen.stikk_mut().offer_reading(stikk_app::Reading {
        surface,
        more_above: false,
        at_end: false,
    });
    assert!(
        screen.stikk().state_line().contains("measured none"),
        "nothing was measured: {}",
        screen.stikk().state_line()
    );

    // Once the window has answered at the new scale, readings flow again.
    screen.window_answers_again();
    assert!(
        screen.stikk().viewport().confirmed(),
        "the window answered for itself at the new scale: {}",
        screen.stikk().state_line()
    );
    screen.stikk_mut().offer_reading(stikk_app::Reading {
        surface,
        more_above: true,
        at_end: true,
    });
    assert!(
        !screen.stikk().state_line().contains("measured none"),
        "and a reading is taken again: {}",
        screen.stikk().state_line()
    );
    println!("rule 8: a zoom withdrew the confirmation, and the card stayed read");
}

/// **The run that fails it:** the same offer with rule 8's condition taken out.
///
/// `Stikk::report_reading_without_the_condition` is the shape a front end that reports at once
/// has — the shape RFC 065's W2 measured on Windows — and it reaches the program even with the
/// viewport unconfirmed, which is exactly what the condition is for.
#[test]
fn without_the_condition_a_zoom_lets_a_stale_reading_through() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = confirmed(&settings, size);
    screen.press(stikk_core::Key::Help);
    let surface = screen
        .stikk()
        .app()
        .top_card()
        .map(|(_, surface)| surface)
        .expect("the Glossary is open");
    zoom_key(&mut screen, "+");
    assert!(!screen.stikk().viewport().confirmed());

    screen
        .stikk_mut()
        .report_reading_without_the_condition(stikk_app::Reading {
            surface,
            more_above: true,
            at_end: true,
        });
    assert!(
        screen.stikk().app().seen_whole_card(),
        "with no condition, a measurement of a layout the window has not confirmed is believed"
    );
    println!(
        "rule 8's failing run: with the condition removed, a reading taken between the zoom and \
         the window's answer was taken as read"
    );
}

/// **The zoom persists across a restart** (§2), through §3's writer and a fresh read — and the
/// window it reopens is still 1280 × 720.
#[test]
fn the_zoom_survives_a_restart_and_the_window_keeps_its_size() {
    let dir = std::env::temp_dir().join(format!("stikk-gui-zoom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch directory");
    let path = dir.join("config");
    std::fs::write(&path, "# mine\ntheme = dark\n").expect("the user's file");

    // The window, with somewhere to remember.
    let settings = crate::Settings {
        config: Some(path.clone()),
        ..harness::drawing(Preset::LightAaa)
    };
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = confirmed(&settings, size);
    zoom_key(&mut screen, "+");
    zoom_key(&mut screen, "+");
    assert_eq!(screen.stikk().zoom().percent(), 130);
    assert_eq!(screen.stikk().notice(), None, "it was remembered");

    // What is on disk: their file, and one line more.
    let written = std::fs::read_to_string(&path).expect("read it back");
    assert_eq!(written, "# mine\ntheme = dark\nzoom = 130\n");

    // The restart: a fresh read, a fresh launch.
    let config = stikk_state::Config::parse(&written);
    assert_eq!(config.zoom, stikk_state::Zoom::OneThirty);
    assert!(
        config.warnings.is_empty(),
        "and no warning about it: {:?}",
        config.warnings
    );
    let reopened = crate::Settings {
        zoom: config.zoom,
        ..harness::drawing(Preset::LightAaa)
    };
    let stikk = crate::Stikk::for_test(harness::on_orientation(), &reopened);
    assert!((stikk.scale_factor() - 1.3).abs() < 0.0001);

    // **And the window it asks for is still 1280 × 720 physical** (§2): iced multiplies the size by
    // the scale factor, so the app divides.
    let window = crate::window_settings(stikk.scale_factor());
    let asked = window.size;
    assert!(
        (asked.width * 1.3 - 1280.0).abs() <= 1.0 && (asked.height * 1.3 - 720.0).abs() <= 1.0,
        "a 130 % launch asks for {asked:?}, which iced multiplies to 1280 x 720"
    );
    let minimum = window.min_size.expect("a minimum");
    assert!(
        (minimum.width * 1.3 - 800.0).abs() <= 1.0 && (minimum.height * 1.3 - 600.0).abs() <= 1.0,
        "and the smallest window stays 800 x 600 physical: {minimum:?}"
    );
    println!(
        "rule 5: 130 % remembered, re-read, and the window asks for {:.1}x{:.1} logical — \
         1280x720 physical",
        asked.width, asked.height
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A zoom that cannot be remembered still applies, and the window says so** (§3, rule 9).
#[test]
fn a_zoom_that_cannot_be_remembered_still_applies_and_is_said() {
    let dir = std::env::temp_dir().join(format!("stikk-gui-zoom-fail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // A path whose parent is a *file*, so no directory can be created there: a write that fails
    // for a reason that is nobody's fault and has to be said rather than swallowed.
    std::fs::create_dir_all(&dir).expect("the scratch directory");
    let blocker = dir.join("not-a-directory");
    std::fs::write(&blocker, "").expect("the blocker");
    let settings = crate::Settings {
        config: Some(blocker.join("config")),
        ..harness::drawing(Preset::LightAaa)
    };
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = confirmed(&settings, size);
    zoom_key(&mut screen, "+");

    assert_eq!(
        screen.stikk().zoom().percent(),
        115,
        "the size a reader asked for applies whatever the file did"
    );
    let notice = screen.stikk().notice().expect("the window says so");
    assert!(
        notice.starts_with("The text is 115 % now."),
        "in plain words, with the size it did apply: {notice:?}"
    );
    assert!(
        !notice.contains('{'),
        "and every placeholder filled: {notice:?}"
    );
    // It is drawn, in the status area, where every other banner is (rule 9).
    let drawn: Vec<String> = screen
        .texts()
        .into_iter()
        .map(|text| text.content)
        .collect();
    assert!(
        drawn.iter().any(|text| text == notice),
        "the notice is on the screen, not only in the state: {drawn:#?}"
    );
    println!("rule 9: {notice}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// **The run that fails it:** the same window with the status area's banner drawing removed, which
/// is where rule 9's own failing run lives — the notice is in the state and on no screen.
#[test]
fn without_the_status_area_the_zooms_notice_is_drawn_nowhere() {
    let dir = std::env::temp_dir().join(format!("stikk-gui-zoom-mute-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch directory");
    let blocker = dir.join("not-a-directory");
    std::fs::write(&blocker, "").expect("the blocker");
    let settings = crate::Settings {
        config: Some(blocker.join("config")),
        ..harness::drawing(Preset::LightAaa)
    };
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = confirmed(&settings, size);
    zoom_key(&mut screen, "+");
    let notice = screen
        .stikk()
        .notice()
        .expect("the state holds it")
        .to_string();

    let muted: Vec<String> = screen
        .texts_without_the_banner_row()
        .into_iter()
        .map(|text| text.content)
        .collect();
    assert!(
        !muted.contains(&notice),
        "with the status area's drawing removed the reader is told nothing: {muted:#?}"
    );
    println!(
        "rule 9's failing run: the zoom could not be remembered and the window drew no notice"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------------------------
// Rule 11 — the same facts as the terminal, in the view's order
// ---------------------------------------------------------------------------------------------

/// **Rule 11, H: every fact string the program's view supplies is in the desktop's tree, in the
/// view's order** — and no fact is computed here (§4).
///
/// The expected list is built **from the view-model**, in [`harness::facts_of`], and the drawing is
/// walked separately; a screen that drops a fact is caught because the two were written the other
/// way round from each other. The walk is monotonic, so a fact drawn out of the view's order is a
/// finding too.
///
/// **A fact is matched as a substring of a drawn text**, because a name is drawn between rule 12's
/// isolates and a count inside a sentence from the template table — which is what *drawing* a fact
/// means. The empty string is not a fact and is skipped: a note prikk did not give is not a fact
/// the view supplied.
#[test]
fn every_fact_the_program_supplies_is_drawn_in_the_views_order() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut measured = 0;
    for (name, fixture, open) in every_screen() {
        let screen = scene(fixture, open, Preset::LightAaa, 1.0, harness::WINDOW);
        assert_eq!(
            crate::log::screen_name(&screen.stikk().app().focus()),
            name,
            "the fixture reached the screen it is for"
        );
        // **Rule 12's isolates are stripped before this looks** (§4): whether a name is wrapped in
        // them is rule 12's question, and `every_name_the_reading_screens_draw_is_isolated` is
        // where it is asked. Neither guard can then pass or fail for the other's reason.
        let drawn: Vec<String> = screen
            .survey()
            .texts
            .into_iter()
            .map(|text| text.content.replace(['\u{2066}', '\u{2069}'], ""))
            .collect();
        let mut at = 0;
        for fact in harness::facts_of(name) {
            if fact.trim().is_empty() {
                continue;
            }
            let found = drawn
                .iter()
                .skip(at)
                .position(|text| text.contains(&fact))
                .map(|offset| at + offset);
            let Some(found) = found else {
                panic!(
                    "{name} does not draw {fact:?} after the fact before it; the screen says:\n\
                     {drawn:#?}"
                );
            };
            at = found;
            measured += 1;
        }
        let _ = &settings;
        let _ = size;
    }
    println!(
        "rule 11: {measured} facts measured over all eleven screens, every one drawn in the \
         view's order"
    );
    assert!(
        measured > 50,
        "the eleven screens supplied {measured} facts"
    );
}

/// **The run that fails it:** one fact dropped from one screen's drawing.
///
/// `Draws::facts` turns off the one line Changes draws for prikk's own note on an entry — a fact
/// the view supplies and nothing else carries. With it off the fact list no longer matches the
/// drawing, which is what rule 11's guard is for.
#[test]
fn without_one_fact_the_rule_11_guard_fails() {
    let screen = scene(
        harness::on_changes,
        None,
        Preset::LightAaa,
        1.0,
        harness::WINDOW,
    );
    let note = harness::changes_view()
        .entries
        .first()
        .map(|entry| entry.note.clone())
        .expect("the worst case has a note on its first entry");
    assert!(
        !note.is_empty(),
        "the premise: prikk gave that entry a note"
    );

    let shipped: Vec<String> = screen
        .survey()
        .texts
        .into_iter()
        .map(|text| text.content)
        .collect();
    assert!(
        shipped.iter().any(|text| text.contains(&note)),
        "the shipped drawing carries it"
    );

    let without: Vec<String> = screen
        .texts_drawn_with(crate::shell::Draws {
            facts: false,
            ..crate::shell::Draws::shipped()
        })
        .into_iter()
        .map(|text| text.content)
        .collect();
    assert!(
        !without.iter().any(|text| text.contains(&note)),
        "with the notes dropped, prikk's own note for that entry is nowhere: {without:#?}"
    );
    println!("rule 11's failing run: Changes drawn without its entry notes loses {note:?}");
}

/// **Every second state is drawn, and says something** (§4): an empty list, a band's own sentence
/// and a read that failed are three different drawings, and none of them is a blank screen.
#[test]
fn every_second_state_says_something_rather_than_drawing_nothing() {
    let mut measured = 0;
    for (name, fixture, open) in second_states() {
        for (preset, zoom, window) in [
            (Preset::LightAaa, 1.0_f32, harness::WINDOW),
            (Preset::DarkAaa, 1.5, harness::SMALL),
        ] {
            let screen = scene(fixture, open, preset, zoom, window);
            let drawn: Vec<String> = screen
                .texts()
                .into_iter()
                .map(|text| text.content)
                .filter(|text| !text.trim().is_empty())
                .collect();
            // The shell always draws the header and the key line, so a body that said nothing
            // would still leave texts behind. What is asserted is the body's own: every text that
            // is not the header's or the key line's.
            let here = screen.stikk().keys_here();
            let chrome: Vec<String> = crate::words::key_line_entries(&here);
            let body: Vec<&String> = drawn
                .iter()
                .filter(|text| !chrome.iter().any(|entry| entry == *text))
                .collect();
            assert!(
                body.len() > 2,
                "{name} at {} {zoom}x {}x{} drew almost nothing: {body:#?}",
                preset.name(),
                window.width,
                window.height,
            );
            for text in &body {
                assert!(
                    !text.contains('{'),
                    "{name}: {text:?} left a placeholder unfilled"
                );
            }
            measured += 1;
        }
    }
    println!("§4: {measured} drawings of a second state, every one with words in it");
}

/// **Rule 12, H: every name the nine reading screens draw is between the isolates** (§4).
///
/// The same check A's two tests make on History and Orientation, over every new screen: each id,
/// ref, path and key id the view-model supplies must appear in the tree wrapped in U+2066 and
/// U+2069 — **after the identifier rule has rendered it**, which is why the value is looked for in
/// its rendered form.
///
/// **prikk's prose is not a name** and is not isolated, which is what A's own test says about the
/// version line. The list here is the values that go through the identifier rule.
#[test]
fn every_name_the_reading_screens_draw_is_isolated() {
    let mut measured = 0;
    for (name, fixture, open) in reading_screens() {
        let screen = scene(fixture, open, Preset::LightAaa, 1.0, harness::WINDOW);
        let drawn: Vec<String> = screen
            .survey()
            .texts
            .into_iter()
            .map(|text| text.content)
            .collect();
        for value in harness::names_of(name) {
            // The isolates go round the **rendered** value: `crate::text::name` is the identifier
            // rule and then the isolates, which is what a view draws.
            let isolated = crate::text::name(&value);
            assert!(
                drawn.iter().any(|text| text.contains(&isolated)),
                "{name} draws {value:?} between the isolates; the screen says:\n{drawn:#?}"
            );
            measured += 1;
        }
    }
    println!(
        "rule 12: {measured} names measured over the nine reading screens, every one between the isolates"
    );
    assert!(measured > 25, "the nine screens supplied {measured} names");
}

/// **The run that fails it:** the same values rendered as the terminal renders them — the
/// identifier rule and no isolates, which is `stikk_core::text::compose`.
///
/// This is the shape the GUI had for one release: the piece rows went through core's `compose`,
/// which applies the two text rules and stops. It is right for a terminal, which has no shaper to
/// reorder a run, and wrong for a window (RFC 065's R4).
#[test]
fn without_the_isolates_a_composed_name_is_drawn_bare() {
    let row = vec![
        stikk_core::Piece::said("text edit in "),
        stikk_core::Piece::name("src/main.rs"),
    ];
    let terminal = stikk_core::text::compose(&row);
    let window = crate::text::composed(&row);
    assert_eq!(terminal, "text edit in src/main.rs");
    assert_eq!(window, "text edit in \u{2066}src/main.rs\u{2069}");
    assert!(
        !terminal.contains('\u{2066}'),
        "core's own compose isolates nothing: {terminal:?}"
    );
    println!("rule 12's failing run: core's compose draws {terminal:?}; a window draws {window:?}");
}

/// **`UD-08`, and rule 9: the untracked filter is display-only, and a screen that hid rows says
/// so** — with the sentence prikk's own warning decides (RFC 009 decision 3).
///
/// The claim *"a commit still captures them"* can be the **opposite of true** while prikk reports
/// queued work for another ref: those files may be work already committed there. Where that warning
/// is on the screen, the sentence points at it instead.
#[test]
fn hiding_untracked_rows_says_so_and_says_the_right_thing() {
    let untracked = harness::changes_view()
        .entries
        .iter()
        .find(|entry| entry.kind == stikk_core::ChangeKind::Untracked)
        .map(|entry| entry.path.clone())
        .expect("the worst case has an untracked entry");

    for (what, fixture, say) in [
        (
            "with stikk's queued-work warning, from the ref prikk reported",
            harness::on_changes as fn() -> App,
            crate::words::Say::ChangesHiddenAfterTheQueuedWorkWarning,
        ),
        (
            "with prikk's own note, verbatim",
            harness::on_changes_with_prikks_note,
            crate::words::Say::ChangesHiddenAfterPrikksWarning,
        ),
        (
            "with no warning",
            harness::on_changes_without_the_warning,
            crate::words::Say::ChangesHidden,
        ),
    ] {
        let mut screen = scene(fixture, None, Preset::LightAaa, 1.0, harness::WINDOW);
        let shown = |screen: &Screen| -> Vec<String> {
            screen
                .survey()
                .texts
                .into_iter()
                .map(|text| text.content.replace(['\u{2066}', '\u{2069}'], ""))
                .collect()
        };
        assert!(
            shown(&screen).iter().any(|text| text.contains(&untracked)),
            "{what}: the untracked row is listed before the filter is on"
        );

        // `u` is the catalog's key for it, and the state is the program's.
        screen.key(harness::character("u"));
        let after = shown(&screen);
        assert!(
            !after.iter().any(|text| text.contains(&untracked)),
            "{what}: the filter hid it: {after:#?}"
        );
        let sentence = say.fill(&[("count", "1")]);
        assert!(
            after.contains(&sentence),
            "{what}: and the screen says so, in these words: {sentence:?}\n{after:#?}"
        );
        println!("UD-08, {what}: {sentence}");
    }
}

/// **The run that fails it:** the same screen before the sentence existed — one row fewer and
/// nothing said about it.
///
/// There is no switch for this one, and it does not need one: what the guard above asserts is that
/// the count in the sentence is the number of rows that went. A drawing that hid a row and said
/// nothing has no sentence to find, which is the assertion failing.
#[test]
fn the_untracked_filter_hides_a_row_which_is_why_it_has_to_be_said() {
    let mut screen = scene(
        harness::on_changes,
        None,
        Preset::LightAaa,
        1.0,
        harness::WINDOW,
    );
    let rows = |screen: &Screen| screen.survey().texts.len();
    let before = rows(&screen);
    screen.key(harness::character("u"));
    let after = rows(&screen);
    assert!(
        after < before,
        "the filter takes rows off the screen: {before} before, {after} after"
    );
    println!(
        "UD-08's failing run: the filter took the screen from {before} texts to {after} — a \
         screen that did that in silence is what the sentence prevents"
    );
}

// ---------------------------------------------------------------------------------------------
// The decisions core makes and each front end words (Handoff C §3)
// ---------------------------------------------------------------------------------------------

/// The one text a screen draws that contains `needle`, or every text it drew.
fn the_text_saying(screen: &Screen, needle: &str) -> String {
    let texts = screen.survey().texts;
    texts
        .iter()
        .map(|text| text.content.clone())
        .find(|content| content.contains(needle))
        .unwrap_or_else(|| {
            panic!(
                "no text contains {needle:?}; the screen drew:\n{:#?}",
                texts.iter().map(|t| &t.content).collect::<Vec<_>>()
            )
        })
}

/// **A1, H: the window draws each signing claim's own words.**
///
/// The claim is `stikk_core::SigningWords`, computed in one place; this holds that each variant
/// reaches the screen as the sentence this front end words it with. **The sentences are written
/// out here**, rather than read back from the table, so a change to the table has to be made here
/// too and is never silent.
///
/// The line *begins* with the two roles: `Unverifiable` also carries its cause, which
/// [`the_window_words_the_signing_lines_three_conditions`] holds whole.
#[test]
fn the_window_words_every_signing_claim() {
    use stikk_model::{Binding, RoleReadiness as R};
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let every: &[(R, &str, &str)] = &[
        (R::NotReady, "not ready", "not ready"),
        (
            R::Unknown,
            "present, unverified",
            "present, adoption unknown",
        ),
        (R::Unverifiable, "unknown", "unknown"),
        (R::Known(Binding::Matches), "ready", "ready"),
        (
            R::Known(Binding::Unrecorded),
            "ready, not yet bound",
            "ready, not yet bound",
        ),
        (
            R::Known(Binding::NotAdopted),
            "present, not adopted by this repository",
            "present, not adopted by this repository",
        ),
        (
            R::Known(Binding::Mismatch),
            "present, does not match this repository's record",
            "present, does not match this repository's record",
        ),
        (R::Known(Binding::Absent), "not ready", "not ready"),
    ];
    for (readiness, author, maintainer) in every {
        let mut screen = Screen::open(
            harness::on_orientation_signing(*readiness, *readiness, false, false),
            &settings,
            size,
        );
        screen.window_says(size, 1.0);
        let drawn = the_text_saying(&screen, "author ");
        let roles = format!("author {author} · maintainer {maintainer}");
        assert!(
            drawn.starts_with(&roles),
            "the window's words for {readiness:?}: {drawn:?} does not begin {roles:?}"
        );
    }
    println!(
        "A1: {} signing claims, each worded by the window",
        every.len()
    );
}

/// **A1, H: the three conditions of the signing line, each in its place.**
///
/// A read-only session joins the roles with the fact separator; the cause and the stale variable
/// follow on em dashes, in that order — the terminal's own row, which is what rule 11 asks.
#[test]
fn the_window_words_the_signing_lines_three_conditions() {
    use stikk_model::{Binding, RoleReadiness as R};
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let cases: &[(R, bool, bool, &str)] = &[
        (
            R::Known(Binding::Matches),
            true,
            false,
            "author ready · maintainer ready · read-only",
        ),
        (
            R::Unverifiable,
            false,
            false,
            "author unknown · maintainer unknown — prikk 0.40 moved signing keys to a key \
             directory and does not report them; prikk 0.41 answers this directly",
        ),
        (
            R::Known(Binding::Matches),
            false,
            true,
            "author ready · maintainer ready — a PRIKK_*_SEED variable is set; this prikk ignores \
             it",
        ),
        (
            R::Unverifiable,
            true,
            true,
            "author unknown · maintainer unknown · read-only — prikk 0.40 moved signing keys to a \
             key directory and does not report them; prikk 0.41 answers this directly — a \
             PRIKK_*_SEED variable is set; this prikk ignores it",
        ),
    ];
    for (readiness, read_only, stale, expected) in cases {
        let mut screen = Screen::open(
            harness::on_orientation_signing(*readiness, *readiness, *read_only, *stale),
            &settings,
            size,
        );
        screen.window_says(size, 1.0);
        assert_eq!(
            the_text_saying(&screen, "author "),
            *expected,
            "{readiness:?}, read_only {read_only}, stale {stale}"
        );
    }
    println!("A1: {} signing lines, each whole", cases.len());
}

/// **A6, H: the window says `renames 0` where this prikk reports renames and none are declared.**
///
/// The claim is `stikk_core::RenamesClaim`, banded on prikk's version in one place. Before it,
/// this front end guessed the band from the data and said nothing here.
#[test]
fn the_window_says_the_renames_count_wherever_prikk_reports_renames() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(
        harness::on_changes_with_no_rename_declared(),
        &settings,
        size,
    );
    screen.window_says(size, 1.0);
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .into_iter()
        .map(|text| text.content)
        .collect();
    assert!(
        drawn.iter().any(|text| text.contains("renames 0")),
        "the window draws the count; it drew:\n{drawn:#?}"
    );
    println!("A6: the window draws `renames 0` where prikk reports renames and none are declared");
}

/// **The run that fails A6: the window's old guess, on this very fixture.**
///
/// The condition the view held before — *a declaration or a paired rename is present* — is
/// **false** on a report where prikk declares renames and nothing is renamed, which is exactly
/// where the terminal said `renames 0`. The claim is `Reported(0)`, and the two disagree.
#[test]
fn the_old_renames_guess_says_nothing_where_the_claim_says_zero() {
    let app = harness::on_changes_with_no_rename_declared();
    let stikk_app::Focus::Changes(view, ..) = app.focus() else {
        panic!("the fixture is on Changes");
    };
    let guessed = !view.declarations.is_empty() || view.renames > 0;
    assert!(
        !guessed,
        "the old condition draws nothing on this report, which is the defect"
    );
    assert_eq!(
        view.renames_claim(59),
        stikk_core::RenamesClaim::Reported(0),
        "and the claim says the count is a fact: prikk reports renames here and found none"
    );
    // And below the band the claim is silent, which is what the old condition could not say.
    assert_eq!(
        view.renames_claim(37),
        stikk_core::RenamesClaim::NotReported,
        "below prikk 0.38 no count is a fact"
    );
    println!(
        "A6's failing run: the old guess says nothing where the claim says `renames 0`, and the \
         claim is silent below prikk 0.{}",
        stikk_core::RENAMES_FROM_MINOR
    );
}

/// **B3, H: the window words all three of the bundle's import claims.**
///
/// It drew only the first before, so in the other two cases it said nothing — including the one
/// where stikk cannot tell whether the bundle is older than work already received.
#[test]
fn the_window_words_every_import_claim() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let cases: [Case; 3] = [
        (
            "would refuse",
            harness::on_bundle,
            "stikk does not offer to import this: prikk says it would refuse it, below.",
        ),
        (
            "would land as",
            harness::on_bundle_that_would_land,
            "An import would store this as",
        ),
        (
            "no tip",
            harness::on_bundle_with_no_tip,
            "stikk could not read a tip block from prikk's verification above, so it cannot tell \
             whether this bundle is older than work you have already received.",
        ),
    ];
    for (name, fixture, expected) in cases {
        let mut screen = Screen::open(fixture(), &settings, size);
        screen.window_says(size, 1.0);
        let drawn: Vec<String> = screen
            .survey()
            .texts
            .into_iter()
            .map(|text| text.content)
            .collect();
        assert!(
            drawn.iter().any(|text| text.contains(expected)),
            "the {name} claim is drawn; the screen drew:\n{drawn:#?}"
        );
    }
    println!(
        "B3: {} import claims, each worded by the window",
        cases.len()
    );
}

/// **The run that fails B3: the window's old condition, on the two fixtures it said nothing on.**
///
/// What it asked was *are there import refusals?* — and on a bundle nothing refuses the answer is
/// no, whether its tip was readable or not. Both cases drew nothing, and the second of them is a
/// safety claim.
#[test]
fn the_old_import_condition_drew_nothing_for_two_of_the_three_claims() {
    for (name, fixture, expected) in [
        (
            "a bundle that would land",
            harness::on_bundle_that_would_land as fn() -> App,
            "WouldLandAs",
        ),
        (
            "a bundle with no tip",
            harness::on_bundle_with_no_tip as fn() -> App,
            "TipUnreadable",
        ),
    ] {
        let app = fixture();
        let stikk_app::Focus::Bundle(stikk_core::BundleOpened::Read(read), ..) = app.focus() else {
            panic!("{name} is a bundle prikk read");
        };
        let refusals = read.preview.import_refusals.as_deref().unwrap_or_default();
        assert!(
            refusals.is_empty(),
            "{name}: the old condition is false, so the window drew nothing"
        );
        assert_eq!(
            format!("{:?}", read.import_offer())
                .split('(')
                .next()
                .unwrap_or_default(),
            expected,
            "{name}: and the claim is one the window now words"
        );
    }
    println!(
        "B3's failing run: the old condition drew nothing for both non-refusal claims, one of \
         them the older-bundle warning"
    );
}

/// **B8, H: the window draws a block's patch messages where nothing else carries them.**
///
/// Below stikk's JSON floor — or after a failed patch read — the Patches section has nothing to
/// list, and each patch's message is the only text there is about it. The terminal drew these and
/// this screen drew none.
#[test]
fn the_window_draws_a_blocks_messages_where_the_patches_are_not_listed() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_block_detail_unreported(), &settings, size);
    screen.window_says(size, 1.0);
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .into_iter()
        .map(|text| text.content)
        .collect();
    for expected in [
        "Messages in this block",
        "the message a reader is here for",
        "a second patch, a second message",
    ] {
        assert!(
            drawn.iter().any(|text| text.contains(expected)),
            "{expected:?} is drawn; the screen drew:\n{drawn:#?}"
        );
    }

    // **And not twice**: where the patches are listed, each message is already beside its own
    // patch, so this screen draws no second list of them.
    let mut listed = Screen::open(harness::on_block_detail(), &settings, size);
    listed.window_says(size, 1.0);
    let drawn: Vec<String> = listed
        .survey()
        .texts
        .into_iter()
        .map(|text| text.content)
        .collect();
    assert!(
        !drawn
            .iter()
            .any(|text| text.contains("Messages in this block")),
        "no second account of the same text; the screen drew:\n{drawn:#?}"
    );
    println!(
        "B8: the window draws a block's messages where the patches are not listed, and not where \
         they are"
    );
}

/// **The run that fails B8: the window's old shape, which drew `row.messages` nowhere.**
///
/// The fixture carries two messages and no patch list, so the claim is `Only` — and the old
/// screen had no match on it at all, which is why below the floor the terminal showed every
/// message and the window showed none.
#[test]
fn the_window_used_to_draw_a_blocks_messages_nowhere() {
    let app = harness::on_block_detail_unreported();
    let stikk_app::Focus::BlockDetail(view, ..) = app.focus() else {
        panic!("the fixture is on Block detail");
    };
    assert!(
        !view.row.messages.is_empty(),
        "the fixture carries messages the old screen never read"
    );
    assert!(
        view.patches.rows().is_empty(),
        "and no patch list to carry them instead"
    );
    assert!(
        matches!(view.messages(), stikk_core::BlockMessages::Only(_)),
        "so the claim is that these are the only messages there are"
    );
    // The old screen's whole reading of `row`: every field it drew, and `messages` is not among
    // them.
    let old_shape = [
        view.row.block_id.clone(),
        view.row.update_seq.to_string(),
        view.row.kind.clone(),
        view.row.patches.to_string(),
        view.row.parents.to_string(),
        view.row.required_attestations.to_string(),
        view.row.rollback_patches.to_string(),
        view.row.ref_state_id.clone(),
    ];
    for patch in &view.row.messages {
        assert!(
            !old_shape.contains(&patch.message),
            "the old screen drew no message of this block"
        );
    }
    println!("B8's failing run: the old screen read every field of the row except `messages`");
}

/// **The run that fails rule 11 on History: §2.3's two fields drawn nowhere.**
///
/// `Draws::history_row` off is the shape this screen had before Handoff C — the row's four fields
/// and nothing else — while the terminal's row said `[rollback]` and `needs N attestation(s)` in
/// its warning colour. Both are facts of the view, so with the switch off the fact list no longer
/// matches the drawing.
#[test]
fn without_the_history_rows_two_facts_the_rule_11_guard_fails() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_history(), &settings, size);
    screen.window_says(size, 1.0);

    // With the switch on, the attestations fact is drawn.
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .into_iter()
        .map(|text| text.content)
        .collect();
    assert!(
        drawn.iter().any(|text| text.contains("a rollback block"))
            && drawn
                .iter()
                .any(|text| text.contains("needs 2 attestation(s)")),
        "the row's two facts are drawn; the screen drew:\n{drawn:#?}"
    );

    // With it off, neither is anywhere.
    let without: Vec<String> = screen
        .texts_drawn_with(crate::shell::Draws {
            history_row: false,
            ..crate::shell::Draws::shipped()
        })
        .into_iter()
        .map(|text| text.content)
        .collect();
    for gone in ["a rollback block", "needs 2 attestation(s)"] {
        assert!(
            !without.iter().any(|text| text.contains(gone)),
            "with the switch off {gone:?} is drawn nowhere, which is the shape this screen had"
        );
    }
    // And the fact list still asks for one of them, which is what makes it a failure.
    assert!(
        harness::facts_of("History").iter().any(|fact| fact == "2"),
        "the attestations count is a fact of the view"
    );
    println!(
        "rule 11's History failing run: both facts drawn with the switch on, neither with it off"
    );
}

/// **A2 and B7, H: Changes names which warning is above, on both lines that mention one.**
///
/// One decision, read twice on one screen: the filter's line points at a warning, and the warning
/// itself is labelled. The window used to say *"the warning above"* and *"warning"* whichever
/// voice it was, on the one band that can be either prikk's sentence or stikk's clauses.
#[test]
fn the_window_names_which_warning_is_above() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    for (what, fixture, label, line) in [
        (
            "prikk's own note",
            harness::on_changes_with_prikks_note as fn() -> App,
            "prikk reported",
            "see prikk's warning above",
        ),
        (
            "stikk's clauses",
            harness::on_changes,
            "stikk's warning, from prikk's queued-work report",
            "see the queued-work warning above",
        ),
    ] {
        let mut screen = Screen::open(fixture(), &settings, size);
        screen.window_says(size, 1.0);
        // **The filter's line is drawn only once the filter has hidden something**, and `u` is
        // the catalog's key for it (`UD-08`): the state is the program's, so the key is pressed
        // rather than the state set.
        screen.key(harness::character("u"));
        let drawn: Vec<String> = screen
            .survey()
            .texts
            .into_iter()
            .map(|text| text.content)
            .collect();
        for expected in [label, line] {
            assert!(
                drawn.iter().any(|text| text.contains(expected)),
                "{what}: {expected:?} is drawn; the screen drew:\n{drawn:#?}"
            );
        }
    }
    println!("A2 and B7: both lines name which warning is above, in both voices");
}

/// **The run that fails A2 and B7: one wording for two voices.**
///
/// The shapes the window had — *is there a warning at all?* for the filter's line, and one label
/// for the band — cannot tell prikk's own sentence from stikk's clauses, and both fixtures answer
/// them identically while the claims differ.
#[test]
fn one_wording_for_two_voices_cannot_tell_them_apart() {
    let mut claims = Vec::new();
    let mut old_answers = Vec::new();
    for fixture in [
        harness::on_changes_with_prikks_note as fn() -> App,
        harness::on_changes,
    ] {
        let app = fixture();
        let stikk_app::Focus::Changes(view, ..) = app.focus() else {
            panic!("the fixture is on Changes");
        };
        claims.push(view.hidden_untracked_claim());
        // The old condition: a warning is present, or it is not.
        old_answers.push(view.queued_elsewhere.is_some());
    }
    assert_eq!(
        old_answers[0], old_answers[1],
        "the old condition answers the same for both voices"
    );
    assert_ne!(
        claims[0], claims[1],
        "while the claims differ, which is the finding"
    );
    println!(
        "A2 and B7's failing run: one condition, two voices, and the two claims it cannot tell \
         apart"
    );
}

/// **B6, H: an empty Changes screen says which of three things it means.**
///
/// A clean worktree, a filter hiding every row, and a report that listed nothing without calling
/// the worktree clean are three facts. This screen said *"Nothing to list here."* for all three.
#[test]
fn the_window_says_what_an_empty_changes_screen_means() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);

    // A clean worktree, with nothing listed and nothing hidden.
    let mut clean = Screen::open(harness::on_changes_with_nothing(), &settings, size);
    clean.window_says(size, 1.0);
    let drawn = texts_of(&clean);
    assert!(
        drawn
            .iter()
            .any(|text| text == "the worktree matches the baseline"),
        "a clean worktree says so; the screen drew:\n{drawn:#?}"
    );

    // Every row untracked, and the filter on: the screen is empty and the worktree is not.
    let mut hidden = Screen::open(harness::on_changes_all_untracked(), &settings, size);
    hidden.window_says(size, 1.0);
    assert!(
        texts_of(&hidden)
            .iter()
            .any(|text| text.contains("notes.txt")),
        "the rows are listed before the filter is on"
    );
    hidden.key(harness::character("u"));
    let drawn = texts_of(&hidden);
    assert!(
        drawn.iter().any(|text| text
            == "every change prikk listed is hidden by the filter — the worktree does not match \
                the baseline"),
        "the filter says so, and does not claim the worktree matches; the screen drew:\n{drawn:#?}"
    );
    assert!(
        !drawn
            .iter()
            .any(|text| text == "the worktree matches the baseline"),
        "and never both: {drawn:#?}"
    );
    println!("B6: an empty Changes screen says which of the three it is");
}

/// Every text one screen drew, with rule 12's isolates stripped.
fn texts_of(screen: &Screen) -> Vec<String> {
    screen
        .survey()
        .texts
        .into_iter()
        .map(|text| text.content.replace(['\u{2066}', '\u{2069}'], ""))
        .collect()
}

/// **The run that fails B6: one sentence for a clean worktree and a filtered list.**
///
/// The condition the window had — *are there rows to draw?* — answers the same on a clean
/// worktree and on one whose every change the filter is hiding, and `Nothing to list here.` reads
/// as *nothing changed* on the second.
#[test]
fn an_empty_list_and_a_clean_worktree_are_not_the_same_claim() {
    let mut old_answers = Vec::new();
    let mut claims = Vec::new();
    for fixture in [
        harness::on_changes_with_nothing as fn() -> App,
        harness::on_changes_all_untracked,
    ] {
        let app = fixture();
        let stikk_app::Focus::Changes(view, ..) = app.focus() else {
            panic!("the fixture is on Changes");
        };
        // The old condition, with the filter hiding every untracked row.
        let shown = view
            .entries
            .iter()
            .filter(|entry| !entry.kind.is_untracked())
            .count();
        old_answers.push(shown == 0);
        claims.push(view.nothing_listed(shown));
    }
    assert_eq!(
        old_answers[0], old_answers[1],
        "the old condition answers the same for both"
    );
    assert_ne!(claims[0], claims[1], "while the claims are different facts");
    assert_eq!(
        claims[0],
        Some(stikk_core::NothingListed::TheWorktreeMatchesTheBaseline)
    );
    assert_eq!(claims[1], Some(stikk_core::NothingListed::EveryRowIsHidden));
    println!("B6's failing run: one condition, two facts — a clean worktree and a hidden list");
}

/// **B1 and B2, H: Verify says whether anything failed, and what the reader is looking at.**
///
/// Two claims this screen and the terminal told apart differently: the terminal was silent where
/// nothing failed, and the window did not say that the verdict under a re-run is the previous one.
#[test]
fn the_window_says_what_verify_is_showing() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);

    // A verdict with failing conditions: the conditions are listed, and nothing claims none.
    let mut screen = Screen::open(harness::on_verify(), &settings, size);
    screen.window_says(size, 1.0);
    let drawn = texts_of(&screen);
    assert!(
        !drawn
            .iter()
            .any(|text| text.contains("no failed condition")),
        "conditions failed here, so nothing says none did: {drawn:#?}"
    );
    assert!(
        !drawn.iter().any(|text| text.contains("Running it again")),
        "and no run is in flight: {drawn:#?}"
    );

    // **`r` re-reads from prikk** (the catalog's key), and the verdict on screen is the previous
    // one until the answer lands.
    screen.key(harness::character("r"));
    let drawn = texts_of(&screen);
    assert!(
        drawn
            .iter()
            .any(|text| text == "Running it again — the verdict below is the previous one."),
        "the window says which verdict this is: {drawn:#?}"
    );
    println!("B2: the window says the verdict under a re-run is the previous one");
}

/// **B1, H: a sound verdict says that no condition failed**, in both front ends.
#[test]
fn the_window_says_no_condition_failed_where_none_did() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_verify_sound(), &settings, size);
    screen.window_says(size, 1.0);
    let drawn = texts_of(&screen);
    assert!(
        drawn
            .iter()
            .any(|text| text == "prikk reported no failed condition."),
        "a sound verdict says so rather than leaving a silence under it: {drawn:#?}"
    );
    println!("B1: the window says no condition failed, where the terminal was silent");
}

/// **B4 and B5, H: Changes says what a commit takes, and what Compare compares.**
///
/// Two sentences the terminal said under its entries and this screen said nowhere: one is true of
/// every report, the other depends on prikk's version — and below the band it is stikk's own limit
/// in stikk's own voice, which is the half a silent screen loses.
#[test]
fn the_window_says_what_a_commit_takes_and_what_compare_compares() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_changes(), &settings, size);
    screen.window_says(size, 1.0);
    let drawn = texts_of(&screen);
    assert!(
        drawn
            .iter()
            .any(|text| text == stikk_core::COMMITS_ARE_WHOLE_WORKTREE),
        "what a commit takes is said: {drawn:#?}"
    );
    assert!(
        drawn.iter().any(|text| text == stikk_core::COMPARE_SHOWS),
        "and what Compare compares, on a prikk that compares: {drawn:#?}"
    );

    // **Below the band it is the other sentence**, which is stikk's own limit and not prikk's.
    let mut below = Screen::open(
        harness::on_changes_below_the_compare_band(),
        &settings,
        size,
    );
    below.window_says(size, 1.0);
    let drawn = texts_of(&below);
    assert!(
        drawn
            .iter()
            .any(|text| text.starts_with("stikk compares from prikk 0.")),
        "below the band the screen says stikk cannot: {drawn:#?}"
    );
    assert!(
        !drawn.iter().any(|text| text == stikk_core::COMPARE_SHOWS),
        "and never both: {drawn:#?}"
    );
    println!("B4 and B5: both sentences, and the band chooses the second");
}

/// **B9 and B10, H: Trust says whether its list can be written to, and History says a mark is set.**
///
/// Neither claim was on screen in the window. The first understates today and would misstate the
/// first time a writing card lands; the second is said because the marked row scrolls off.
#[test]
fn the_window_says_a_mark_is_set_and_whether_trust_can_be_written() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);

    // A trust list prikk did not report: read only, and the claim is drawn.
    let mut unavailable = Screen::open(harness::on_trust_with_nothing(), &settings, size);
    unavailable.window_says(size, 1.0);
    let drawn = texts_of(&unavailable);
    let said_read_only = drawn.iter().any(|text| text == "read only");
    assert_eq!(
        said_read_only,
        matches!(
            unavailable.stikk().app().focus(),
            stikk_app::Focus::Trust(view, ..)
                if view.writing() == stikk_core::TrustWriting::ReadOnly
        ),
        "the note is drawn exactly where the claim is read only: {drawn:#?}"
    );

    // History with no mark says nothing about one; `m` marks the selected block, and then it does.
    let mut history = Screen::open(harness::on_history(), &settings, size);
    history.window_says(size, 1.0);
    assert!(
        !texts_of(&history)
            .iter()
            .any(|text| text == "a block is marked"),
        "nothing is marked yet"
    );
    history.key(harness::character("m"));
    let drawn = texts_of(&history);
    assert!(
        drawn.iter().any(|text| text == "a block is marked"),
        "the window says a mark is set: {drawn:#?}"
    );
    assert!(
        drawn.iter().any(|text| text == "marked"),
        "and which row it is: {drawn:#?}"
    );
    println!("B9 and B10: the read-only claim and the mark are both on screen");
}

/// **Order 14, H: the claims both front ends already agreed on, now worded from one decision.**
///
/// Each was read from the view by both front ends and worded by each; the claim is core's now,
/// and three of them had two wordings that §2 asks to be one.
#[test]
fn the_window_words_the_agreed_claims_the_same_way_as_the_terminal() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);

    // A3: an unvalidated prikk names the ceiling it did validate through, from the view.
    let mut longest = Screen::open(harness::on_orientation_at_its_longest(), &settings, size);
    longest.window_says(size, 1.0);
    let drawn = texts_of(&longest);
    assert!(
        drawn
            .iter()
            .any(|text| text.contains("validated through 0.59")),
        "A3: the ceiling comes from the view, never a copy: {drawn:#?}"
    );

    // A4 and A5: the headline counts the listed rows, and the refusal verdict is three facts.
    let mut changes = Screen::open(harness::on_changes(), &settings, size);
    changes.window_says(size, 1.0);
    let drawn = texts_of(&changes);
    assert!(
        drawn
            .iter()
            .any(|text| text == "4 change(s) against the baseline"),
        "A4: the count is the list's own length: {drawn:#?}"
    );
    assert!(
        drawn.iter().any(|text| text.contains("refused 1")),
        "A5: a reported verdict is a count: {drawn:#?}"
    );
    assert!(
        !drawn
            .iter()
            .any(|text| text.contains("not reported by this prikk")),
        "A5: and the unreported sentence is not said beside it: {drawn:#?}"
    );

    // A8: the plainer wording for an import that would change nothing.
    let mut bundle = Screen::open(harness::on_bundle_with_no_effects(), &settings, size);
    bundle.window_says(size, 1.0);
    let drawn = texts_of(&bundle);
    assert!(
        drawn.iter().any(|text| text == "No files would change."),
        "A8: the terminal's sentence, not `0 file(s) would change`: {drawn:#?}"
    );

    // A9: the heading says which block the files are at.
    let mut block = Screen::open(harness::on_block_detail(), &settings, size);
    block.window_says(size, 1.0);
    let drawn = texts_of(&block);
    assert!(
        drawn
            .iter()
            .any(|text| text == "Files at the tip of this ref"),
        "A9: the heading names the tip, as the terminal's row does: {drawn:#?}"
    );
    println!("order 14: A3, A4, A5, A8 and A9 worded from one decision each");
}

// ---------------------------------------------------------------------------------------------
// Handoff D §1 — the four items carried from Handoff C's review
// ---------------------------------------------------------------------------------------------

/// **§1.1, H: Compare's heading is core's claim, and the window words both variants.**
///
/// A pair the reader chose names which side was marked and which selected; anything a lineage
/// ordered itself takes core's own heading.
#[test]
fn the_window_words_both_compare_headings() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);

    let mut chosen = Screen::open(
        harness::on_compare_a_pair_the_reader_chose(),
        &settings,
        size,
    );
    chosen.window_says(size, 1.0);
    let drawn = texts_of(&chosen);
    assert!(
        drawn.iter().any(|text| text == "marked") && drawn.iter().any(|text| text == "selected"),
        "a pair the reader chose is labelled on both sides: {drawn:#?}"
    );

    let mut lineage = Screen::open(harness::on_compare(), &settings, size);
    lineage.window_says(size, 1.0);
    let drawn = texts_of(&lineage);
    assert!(
        !drawn.iter().any(|text| text == "marked"),
        "a lineage ordered this pair itself, so core's heading says what was compared: {drawn:#?}"
    );
    println!("D §1.1: both compare headings, from one claim");
}

/// **§1.2, H: the Trust screen's heading is the catalog's label for the key that opens it.**
#[test]
fn the_trust_heading_is_the_catalogs_own_label() {
    let opens_trust = stikk_core::actions::all()
        .iter()
        .find(|action| action.key == Some(stikk_core::Key::Letter('t')))
        .expect("the catalog binds `t`");
    assert_eq!(
        crate::words::Say::TrustHeading.template(),
        opens_trust.name,
        "rule 11: a heading that differs from the key that opens it is a confusion"
    );

    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_trust(), &settings, size);
    screen.window_says(size, 1.0);
    let drawn = texts_of(&screen);
    assert!(
        drawn
            .iter()
            .any(|text| text == "Keys this repository trusts"),
        "and it is on screen: {drawn:#?}"
    );
    println!("D §1.2: the Trust heading is the catalog's own label");
}

/// **§1.4, H: what a commit takes is read at the reading size** (rule 2).
///
/// Both sentences are read to understand what a commit will take, so they are `body` and not
/// `meta`. The count rows above them stay `meta`.
#[test]
fn what_a_commit_takes_is_drawn_at_the_reading_size() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_changes(), &settings, size);
    screen.window_says(size, 1.0);
    let body = snora::design::Typography::default_roles().body;
    let body = body.size * body.line_height;
    let meta = snora::design::Typography::default_roles().body_small;
    let meta = meta.size * meta.line_height;
    assert!(
        (body - meta).abs() > 0.1,
        "the two roles are different sizes, or this guard measures nothing"
    );
    for sentence in [
        stikk_core::COMMITS_ARE_WHOLE_WORKTREE,
        stikk_core::COMPARE_SHOWS,
    ] {
        let drawn = screen
            .survey()
            .texts
            .into_iter()
            .find(|text| text.content == sentence)
            .unwrap_or_else(|| panic!("{sentence:?} is on screen"));
        assert!(
            (drawn.bounds.height - body).abs() <= 0.1,
            "{sentence:?} was laid out {} high, and the reading size is {body}",
            drawn.bounds.height
        );
    }
    // And a count row is still `meta`.
    let counts = screen
        .survey()
        .texts
        .into_iter()
        .find(|text| text.content.starts_with("tracked "))
        .expect("the counts are on screen");
    assert!(
        (counts.bounds.height - meta).abs() <= 0.1,
        "the counts stay at the smaller size: {}",
        counts.bounds.height
    );
    println!("D §1.4: both sentences at the reading size, the counts at the smaller one");
}

// ---------------------------------------------------------------------------------------------
// Handoff D §2 — the desktop's own entries: the theme's chooser, and F6
// ---------------------------------------------------------------------------------------------

/// A window with somewhere to remember, on a scratch configuration file.
fn remembering(name: &str, contents: &str) -> (std::path::PathBuf, crate::Settings) {
    let dir = std::env::temp_dir().join(format!("stikk-gui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch directory");
    let path = dir.join("config");
    std::fs::write(&path, contents).expect("the user's file");
    let settings = crate::Settings {
        config: Some(path.clone()),
        ..harness::drawing(Preset::LightAaa)
    };
    (path, settings)
}

/// **§2, H: each chooser entry writes its value, draws its preset, and survives a restart.**
///
/// The four are `desktops_own()` entries with no key: a reader finds them by name. What each one
/// does is here — the preset at once, and the same answer in the file the terminal reads next
/// time.
#[test]
fn each_theme_the_window_offers_is_drawn_and_remembered() {
    use stikk_state::config::Theme;
    let size = harness::logical(harness::WINDOW, 1.0);
    for (theme, line, expected) in [
        (Theme::Light, "theme = light\n", Preset::LightAaa),
        (Theme::Dark, "theme = dark\n", Preset::DarkAaa),
        // **The level is chosen and the desktop decides the mode within it** (rule 3): with no
        // desktop answer yet, that is the light of the pair.
        (
            Theme::HighContrast,
            "theme = high-contrast\n",
            Preset::HcLight,
        ),
        (Theme::System, "theme = system\n", Preset::LightAaa),
    ] {
        let (path, settings) = remembering("theme", "# mine\nzoom = 115\n");
        let mut screen = Screen::open(harness::on_orientation(), &settings, size);
        screen.window_says(size, 1.0);
        let _ = screen.stikk_mut().choose_theme(theme);
        screen.draw();

        assert_eq!(
            screen.stikk().preset(),
            expected,
            "{theme:?} draws its own preset at once"
        );
        assert_eq!(screen.stikk().notice(), None, "and it was remembered");
        let written = std::fs::read_to_string(&path).expect("read it back");
        assert_eq!(
            written,
            format!("# mine\nzoom = 115\n{line}"),
            "{theme:?}: their file, and one line more"
        );

        // The restart: a fresh read, a fresh launch, the same preset.
        let config = stikk_state::Config::parse(&written);
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);
        let reopened = crate::Settings {
            theme: config.theme,
            ..harness::drawing(Preset::LightAaa)
        };
        let again = crate::Stikk::for_test(harness::on_orientation(), &reopened);
        assert_eq!(again.preset(), expected, "{theme:?} survives a restart");
    }
    println!("D §2: four presets, each drawn, written and read back");
}

/// **§2, H: once a preset is chosen, the desktop's own changes no longer override it** (rule 3) —
/// and *Follow the desktop* gives the decision back.
#[test]
fn a_chosen_preset_outlasts_the_desktop_and_following_gives_it_back() {
    use stikk_state::config::Theme;
    let (_path, settings) = remembering("theme-follows", "");
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);

    // The reader chooses light. The desktop then says dark, and nothing changes.
    let _ = screen.stikk_mut().choose_theme(Theme::Light);
    screen.draw();
    assert_eq!(screen.stikk().preset(), Preset::LightAaa);
    screen.desktop_says(crate::theme::Desktop::dark());
    assert_eq!(
        screen.stikk().preset(),
        Preset::LightAaa,
        "a chosen preset wins, and the desktop never overrides it"
    );

    // **Follow the desktop** gives the decision back, with the mode the desktop last reported.
    let _ = screen.stikk_mut().choose_theme(Theme::System);
    screen.draw();
    assert_eq!(
        screen.stikk().preset(),
        Preset::DarkAaa,
        "following again takes the desktop's own answer, without waiting for it to repeat itself"
    );
    assert_eq!(
        screen.stikk().theme_choice().source(),
        crate::theme::Source::Desktop {
            more_contrast: false
        },
        "and Orientation's row says who decided, and that the desktop asked for no more contrast"
    );
    println!("D §2: a chosen preset outlasts the desktop, and following gives it back");
}

/// **The run that fails §2: a chooser that sets the preset without writing it, meeting a restart.**
///
/// The preset is right while the window is open and gone the moment it closes — which is the
/// whole of what *remembering* means, and the half a test that only looked at the screen would
/// miss.
#[test]
fn a_preset_that_is_not_written_does_not_survive_a_restart() {
    use stikk_state::config::Theme;
    let (path, settings) = remembering("theme-unwritten", "");
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);

    // The shape without the write: the choice applies to the drawing and nothing else.
    screen
        .stikk_mut()
        .choose_theme_without_remembering(Theme::Dark);
    screen.draw();
    assert_eq!(
        screen.stikk().preset(),
        Preset::DarkAaa,
        "on screen it is right, which is why this run has to look further"
    );

    let written = std::fs::read_to_string(&path).expect("read it back");
    assert!(
        written.is_empty(),
        "nothing was written, so there is nothing to read back: {written:?}"
    );
    let config = stikk_state::Config::parse(&written);
    let reopened = crate::Settings {
        theme: config.theme,
        ..harness::drawing(Preset::LightAaa)
    };
    let again = crate::Stikk::for_test(harness::on_orientation(), &reopened);
    assert_ne!(
        again.preset(),
        Preset::DarkAaa,
        "and the next launch draws something else, which is the defect"
    );
    println!("D §2's failing run: the preset was right on screen and gone at the next launch");
}

/// **§2, H: the shortcuts sheet teaches every key this window answers to** (rule 7).
///
/// The shared catalog taught a reader nothing about `Ctrl +` or `F6`, which the window has and no
/// terminal does.
#[test]
fn the_sheet_teaches_the_windows_own_keys() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);
    let drawn = texts_of(&screen);
    for taught in [
        "Ctrl + or Ctrl =",
        "Ctrl \u{2212}",
        "Ctrl 0",
        "F6, Shift F6 to go back",
    ] {
        assert!(
            drawn.iter().any(|text| text.contains(taught)),
            "the sheet teaches {taught:?}; it drew:\n{drawn:#?}"
        );
    }
    println!("D §2: the sheet teaches the window's own four keys");
}

// ---------------------------------------------------------------------------------------------
// Handoff D §3 — the cards
// ---------------------------------------------------------------------------------------------

/// A fixture, and the sentence the claim it makes must reach the screen as.
type Case = (&'static str, fn() -> App, &'static str);

/// **Every card this handoff draws**, with the fixture that reaches it.
fn cards() -> Vec<Scene> {
    vec![
        (
            "the action list",
            harness::on_action_list as fn() -> App,
            None,
        ),
        ("the palette", harness::on_palette, None),
        ("the palette, filtered", harness::on_palette_filtered, None),
        ("the ref picker", harness::on_ref_picker, None),
        ("a refusal", harness::on_refusal, None),
        ("stikk stopped", harness::on_stale, None),
        // **The same card, the other cause** (RFC 086 decision 6, point 1): its headline and gloss
        // are their own words, so a rule that drew the worktree's has never drawn these.
        (
            "stikk stopped: the trusted keys",
            harness::on_stale_trust,
            None,
        ),
        ("the refusals", harness::on_refusals, None),
        ("the operations", harness::on_operations, None),
        // **Not the loading card**: `on_loading` is a *screen* waiting for its answer
        // (`Focus::Loading`), and every path to an `Overlay::Loading` runs through a writing
        // card's preview. Its entry is held from the overlay value itself in
        // `each_card_has_the_entry_its_kind_asks_for`.
        //
        // ----- RFC 079 Handoff B's own, so every rule above reaches them (§7) -----
        //
        // **The five confirmations**, each reached as a reader reaches it: the ref picker or the
        // Trust list, the catalog's own action, and the preview answered as the worker answers it.
        (
            "the switch confirmation",
            harness::on_the_switch_confirmation,
            None,
        ),
        (
            "the merge confirmation",
            harness::on_the_merge_confirmation,
            None,
        ),
        (
            "the seal confirmation",
            harness::on_the_seal_confirmation,
            None,
        ),
        // **The same card over a queue prikk does not call sound** (RFC 090 decision 3), for the
        // reason the remove-key pair below gives: the scene above is at prikk 0.59, below the
        // author outcome's band, so both cards a reader can meet reach every cell of the matrix.
        (
            "the seal confirmation over unsound patches",
            harness::on_the_seal_confirmation_over_unsound_patches,
            None,
        ),
        (
            "the close-branch confirmation",
            harness::on_the_close_branch_confirmation,
            None,
        ),
        (
            "the remove-key confirmation",
            harness::on_the_remove_key_confirmation,
            None,
        ),
        // **The same card with prikk's own removal plan on it** (RFC 084 decision 4): the scene
        // above is at prikk 0.59, below the plan's band, so both cards a reader can meet are here.
        (
            "the remove-key confirmation with a plan",
            harness::on_the_remove_key_confirmation_with_a_plan,
            None,
        ),
        // **And the same card where the key is held under two ids** (RFC 084 decision 5, amended
        // 2026-12-14): the consequence is about the id, and core's notice names the id that stays.
        (
            "the remove-key confirmation with two ids",
            harness::on_the_remove_key_confirmation_with_two_ids,
            None,
        ),
        ("the seal's consent", harness::on_the_seal_consent, None),
        // **And the same card with the consent given** (RFC 085 §2): the one drawing in this app
        // that holds a tick, which Snora 0.69 now draws from its own font. Without this scene the
        // tick is in no rule of this crate — the box every other scene draws is empty, and an
        // empty box draws a space.
        (
            "the seal's consent, given",
            harness::on_the_seal_consent_given,
            None,
        ),
        ("the trust conflict", harness::on_the_trust_conflict, None),
        // **The twelve result cards.**
        ("a commit's result", harness::on_a_commit_result, None),
        ("an undo recorded", harness::on_an_undo_recorded, None),
        ("an undo stopped", harness::on_an_undo_stopped, None),
        ("a seal's result", harness::on_a_seal_result, None),
        ("a save's result", harness::on_a_saved_file, None),
        ("a trust write's result", harness::on_a_trust_result, None),
        (
            "a trust write's result with a second id",
            harness::on_a_trust_result_with_a_second_id,
            None,
        ),
        ("an export's result", harness::on_an_export_result, None),
        ("an import's result", harness::on_an_import_result, None),
        ("a ref write's result", harness::on_a_ref_write_result, None),
        ("a switch's result", harness::on_a_switch_result, None),
        ("a merge's result", harness::on_a_merge_result, None),
        //
        // ----- RFC 079 Handoff C's nine text prompts (§3), so every rule above reaches them ----
        //
        // **Each is a card that takes text**, so rules 3, 4 and 5 have a field to measure and
        // Handoff B's own guards (no placeholder drawn as text, nothing labelled with nothing,
        // every value wraps) reach the one widget that had none of them until now.
        (
            "the commit-message prompt",
            harness::on_the_commit_message_prompt,
            None,
        ),
        (
            "the undo-message prompt",
            harness::on_the_undo_message_prompt,
            None,
        ),
        (
            "the tag-message prompt",
            harness::on_the_tag_message_prompt,
            None,
        ),
        ("the ref-name prompt", harness::on_the_ref_name_prompt, None),
        (
            "the open-a-bundle prompt",
            harness::on_the_bundle_path_prompt,
            None,
        ),
        (
            "the export-path prompt",
            harness::on_the_export_path_prompt,
            None,
        ),
        (
            "the save-path prompt",
            harness::on_the_save_path_prompt,
            None,
        ),
        (
            "the public-key prompt",
            harness::on_the_public_key_prompt,
            None,
        ),
        ("the key-id prompt", harness::on_the_key_id_prompt, None),
    ]
}

/// **§3, H: each card draws its own words**, read from the terminal's renderer beside it.
#[test]
fn every_card_says_what_it_is_for() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let expected: &[Case] = &[
        // The action list names what can be done to the row the cursor is on.
        (
            "the action list",
            harness::on_action_list,
            "Open this block",
        ),
        // **The palette lists what the catalog offers.** Its filter is a text field, whose text
        // the tree walker does not report as a text (the placeholder and the value belong to the
        // widget), so what is asserted here is the list — and `the_palettes_field_is_the_one_this
        // _app_draws` holds the field itself.
        (
            "the palette",
            harness::on_palette,
            "Refresh (re-read from prikk)",
        ),
        (
            "the palette, filtered",
            harness::on_palette_filtered,
            "Refresh (re-read from prikk)",
        ),
        (
            "the palette, matching nothing",
            harness::on_palette_matching_nothing,
            "no matching action",
        ),
        (
            "the ref picker",
            harness::on_ref_picker,
            "the first is the branch you are on, before its first seal",
        ),
        ("a refusal", harness::on_refusal, "What you can do:"),
        ("stikk stopped", harness::on_stale, "What you can do:"),
        (
            "stikk stopped: the trusted keys",
            harness::on_stale_trust,
            "What you can do:",
        ),
        (
            "the refusals with nothing in them",
            harness::on_refusals_with_nothing,
            "no refusals this session",
        ),
        ("the operations", harness::on_operations, "running"),
    ];
    for (name, fixture, says) in expected {
        let mut screen = Screen::open(fixture(), &settings, size);
        screen.window_says(size, 1.0);
        let drawn = texts_of(&screen);
        assert!(
            drawn.iter().any(|text| text.contains(says)),
            "{name} says {says:?}; it drew:\n{drawn:#?}"
        );
        // **And never the sentence a card that is not drawn says** (§3): every one of these is
        // drawn now, so none may fall through to it.
        assert!(
            !drawn
                .iter()
                .any(|text| text.contains("drawn by the terminal front end")),
            "{name} is drawn, not deferred: {drawn:#?}"
        );
    }
    println!("D §3: {} cards, each saying what it is for", expected.len());
}

/// **§3.1, H: a card chosen from has its list as its entry; a card read has its way out.**
///
/// A control that has focus takes `Enter` for itself, so the first would close instead of running
/// the row the cursor is on — measured in the real window (Handoff A §4.2).
#[test]
fn each_card_has_the_entry_its_kind_asks_for() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    for (name, fixture, expected) in [
        (
            "the action list",
            harness::on_action_list as fn() -> App,
            crate::CARD_ROW,
        ),
        // **The palette's entry is its field**: typing is what a reader opens it to do, and
        // `Enter` still reaches the list because the field passes it on.
        ("the palette", harness::on_palette, crate::CARD_FILTER),
        ("the ref picker", harness::on_ref_picker, crate::CARD_ROW),
        ("a refusal", harness::on_refusal, crate::CARD_EXIT),
        ("stikk stopped", harness::on_stale, crate::CARD_EXIT),
        (
            "stikk stopped: the trusted keys",
            harness::on_stale_trust,
            crate::CARD_EXIT,
        ),
        ("the refusals", harness::on_refusals, crate::CARD_EXIT),
        ("the operations", harness::on_operations, crate::CARD_EXIT),
        ("the Glossary", harness::on_orientation, crate::CARD_EXIT),
    ] {
        let mut screen = Screen::open(fixture(), &settings, size);
        screen.window_says(size, 1.0);
        if name == "the Glossary" {
            screen.press(stikk_core::Key::Help);
        }
        let (overlay, _) = screen
            .stikk()
            .app()
            .top_card()
            .unwrap_or_else(|| panic!("{name} is a card"));
        assert_eq!(
            crate::card::entry_of(overlay),
            Some(expected),
            "{name}'s entry"
        );
        // **Where focus actually is** (RFC 079 Handoff C §0.1). This read
        // `focus() == Some(expected) || !controls.is_empty()`, whose second half is true of every
        // card that draws any control — so the assertion could not fail on the entry. Both
        // halves are asserted now, and each can fail alone: the window put focus where the entry
        // names, and the control it names is in the drawing **by its id**.
        assert_eq!(
            screen.stikk().focus(),
            Some(expected),
            "{name}: the window put focus where the entry names"
        );
        assert!(
            screen.survey().named(expected).is_some(),
            "{name}: the drawing holds the control its entry names ({expected}); it draws {:?}",
            screen.survey().control_ids()
        );
    }
    // **The cards no read-only build can reach**, held by their entry alone: every path to a
    // `Loading` card runs through a writing card's preview (a seal, a switch, an import, an
    // export), and `CommitWouldRefuse` is reached by arming a commit. The overlays are public
    // values, so what this app would do with one is still asserted here rather than assumed.
    for (name, overlay, expected) in [
        (
            "the loading card",
            stikk_app::Overlay::Loading {
                what: "trust",
                seq: 1,
            },
            Some(crate::CARD_EXIT),
        ),
        (
            "what commit would refuse",
            stikk_app::Overlay::CommitWouldRefuse { paths: Vec::new() },
            Some(crate::CARD_EXIT),
        ),
        (
            "its declarations",
            stikk_app::Overlay::CommitWouldRefuseDeclarations {
                declarations: Vec::new(),
            },
            Some(crate::CARD_EXIT),
        ),
        (
            // **The seal's consent**, which RFC 079 Handoff B draws: its entry is its own text,
            // as a confirmation's is, so nothing on it has focus when it opens and `Enter`
            // reaches the program. Held here as a value as well as in `cards()`, because what
            // this app does with one is the claim.
            "the seal's consent",
            stikk_app::Overlay::SealConsent {
                reff: "heads/main".to_string(),
                acknowledged: false,
            },
            None,
        ),
    ] {
        assert_eq!(crate::card::entry_of(&overlay), expected, "{name}'s entry");
    }
    println!("D §3.1: eight cards drawn and four more held, each with the entry its kind asks for");
    // RFC 079 Handoff B's fourteen are held by `writing::every_writing_cards_entry_and_focus_return`,
    // which also measures the focus return each of them owes rule 6.
}

/// **§3.1, H: a letter never acts while the palette is open** — it types.
///
/// **And one Escape closes it.** RFC 065 found a real text field taking the first Escape for
/// itself; this window has none — the filter is the program's, and the card draws it — so the key
/// reaches the program. That is the shape, and the run that fails it is below.
#[test]
fn a_letter_types_into_the_palette_and_one_escape_closes_it() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_palette(), &settings, size);
    screen.window_says(size, 1.0);

    // **A letter never acts while the field has focus** (rule 6): `v` opens Verify anywhere else,
    // and here the key reaches no intent at all — the field reports the text instead.
    assert_eq!(
        crate::keys::dispatch(
            &harness::character("v"),
            iced::keyboard::Modifiers::empty(),
            true
        ),
        stikk_app::Intent::None,
        "a letter is text, not a key, while a field has focus"
    );
    screen.filter("v");
    assert_eq!(
        screen.stikk().filter(),
        Some("v"),
        "the letter was typed, and acted on nothing"
    );
    assert!(
        matches!(screen.stikk().app().focus(), stikk_app::Focus::History(..)),
        "and no screen opened under it"
    );
    // Typing more, and deleting: the program's filter is the one state, and it follows the field.
    screen.filter("ver");
    assert_eq!(screen.stikk().filter(), Some("ver"));
    screen.filter("ve");
    assert_eq!(
        screen.stikk().filter(),
        Some("ve"),
        "a backspace, not a reset"
    );

    // **One Escape**, from the field, closes the card.
    screen.key(harness::named(iced::keyboard::key::Named::Escape));
    assert!(
        screen.stikk().app().top_card().is_none(),
        "one Escape closed the palette"
    );
    println!("D §3.1: a letter types, and one Escape closes the palette");
}

/// **The run that fails it: Escape left to the field.**
///
/// RFC 065's W3 measured a focused field taking the first Escape for itself, so the reader pressed
/// it twice to leave. **stikk answers Escape itself**, from the key path, whatever has focus —
/// `keys::dispatch`'s text branch maps it to the catalog's `Back`. A window that left it to the
/// field would answer `Intent::None`, and this shows what that window does: nothing.
#[test]
fn an_escape_left_to_the_field_does_not_close_the_palette() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_palette(), &settings, size);
    screen.window_says(size, 1.0);
    screen.filter("ver");

    // The shape stikk has: Escape is the catalog's `Back`, even from a field.
    let escape = harness::named(iced::keyboard::key::Named::Escape);
    assert_ne!(
        crate::keys::dispatch(&escape, iced::keyboard::Modifiers::empty(), true),
        stikk_app::Intent::None,
        "stikk answers Escape itself, whatever has focus"
    );

    // The shape that fails: the key reaches nothing, as it would if the field had taken it, and
    // the card the reader pressed Escape to leave is still open.
    assert!(
        screen.stikk().app().top_card().is_some(),
        "left to the field, the first Escape does not close the palette — which is RFC 065's W3"
    );
    println!("D §3.1's failing run: an Escape the field takes leaves the card open");
}

/// **§3.2, H: rule 7's sheet test — every row's key performs its row's action.**
///
/// The sheet is built from the same function the keys use, so a row and its key cannot disagree.
/// **The run that fails it** is a sheet row whose key is bound to nothing, which is what the
/// terminal's own Keys section had drifted into before RFC 061.
#[test]
fn every_key_the_sheet_teaches_performs_its_row() {
    let mut measured = 0;
    for action in crate::keys::every_key_here() {
        let key = action.key.expect("every row of the sheet has a key");
        // **The catalog is the one map**: the key resolves to this very action, in whichever of
        // the two tables it lives.
        let found = stikk_core::actions::by_key(key).unwrap_or_else(|| {
            panic!(
                "{:?} teaches {key:?}, which the catalog binds to nothing",
                action.name
            )
        });
        assert_eq!(
            found.id, action.id,
            "{key:?} is taught as {:?} and performs {:?}",
            action.name, found.name
        );
        measured += 1;
    }
    assert!(measured > 20, "the sheet taught {measured} keys");

    // **The failing run**: a row whose key the catalog does not bind.
    let unbound = stikk_core::Key::Letter('\u{00df}');
    assert!(
        stikk_core::actions::by_key(unbound).is_none(),
        "a key nothing binds, which is what a drifted sheet row would teach"
    );
    println!("D §3.2: {measured} keys taught, each performing its own row");
}

/// **§3, H: the palette's filter is a field, and it is the only one in the app.**
///
/// The tree walker reports a field as a control rather than as a text, so this is where the field
/// itself is held: the palette draws one, every other card draws none, and **the app has no second
/// text field to disagree with the program about what was typed**.
///
/// **From 0.77 the field is Snora's** (RFC 087 decision 5), named once in the design crate. The
/// count below reads both crates for that reason, and the record of what the field now measures --
/// its edge, its hint, its height and its text size -- is section 5's table.
#[test]
fn the_palettes_field_is_the_one_this_app_draws() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);

    let mut palette = Screen::open(harness::on_palette(), &settings, size);
    palette.window_says(size, 1.0);
    let with_field = palette.survey().controls.len();

    let mut without = Screen::open(harness::on_action_list(), &settings, size);
    without.window_says(size, 1.0);
    let without_field = without.survey().controls.len();
    assert!(
        with_field > 0 && without_field > 0,
        "both cards draw controls: {with_field} and {without_field}"
    );

    // **One field, and the program owns what is in it.**
    //
    // **Read over both crates, and by `::text_input(`** (RFC 087 decision 5). The field moved to
    // the design crate, where it is `snora::design::text_input(` and no longer
    // `iced::widget::text_input(`, so a check that read this crate alone for iced's path would
    // count none and pass on a window that drew ten. The qualifier is what keeps
    // `wants_text_input(` -- the program's own question, asked in three places -- out of the
    // count: it is reached through a value, never through a path.
    let sources: Vec<(String, String)> = sources("stikk-gui")
        .into_iter()
        .chain(sources("stikk-gui-design"))
        .collect();
    let drawn: Vec<String> = sources
        .iter()
        .flat_map(|(path, text)| {
            code_lines(text)
                .into_iter()
                .filter(|(_, line)| line.contains("::text_input("))
                .map(move |(at, _)| format!("{path}:{at}"))
        })
        .collect();
    assert_eq!(
        drawn.len(),
        1,
        "exactly one text field in the window's two crates, and it is the design crate's:\n{}",
        drawn.join("\n")
    );
    println!("D §3: one text field, and the program holds what is typed into it");
}

/// **§3.4, H: rule 11 over every card** — each fact the card's own state supplies is on screen,
/// in the order the card draws them.
///
/// A card covers the screen beneath it, so what is asked here is the **card's** facts: its
/// entries, its refs, prikk's message, the steps it offers.
#[test]
fn every_fact_a_card_supplies_is_drawn_in_its_order() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut measured = 0;
    for (name, fixture, _) in cards() {
        let mut screen = Screen::open(fixture(), &settings, size);
        screen.window_says(size, 1.0);
        let drawn: Vec<String> = screen
            .survey()
            .texts
            .into_iter()
            .map(|text| text.content.replace(['\u{2066}', '\u{2069}'], ""))
            .collect();
        let mut at = 0;
        for fact in harness::facts_of_card(name) {
            if fact.trim().is_empty() {
                continue;
            }
            // **prikk's own text arrives inert**, and a message of several lines is drawn as one
            // text, so a fact is matched as a substring of what was drawn — which is what
            // *drawing* a fact means.
            let needle = stikk_core::text::inert(&fact);
            let found = drawn
                .iter()
                .skip(at)
                .position(|text| text.contains(&needle))
                .map(|offset| at + offset);
            let Some(found) = found else {
                panic!(
                    "{name} does not draw {needle:?} after the fact before it; it drew:\n{drawn:#?}"
                );
            };
            at = found;
            measured += 1;
        }
    }
    println!("D §3.4: {measured} facts measured over the cards, every one in the card's order");
    assert!(measured > 30, "the cards supplied {measured} facts");
}

/// **A text behind a card is not measured against that card's bar** (rule 4, Handoff D).
///
/// A card is opaque, so a text of the screen beneath it is not painted at all — but the tree gives
/// it the same rectangle as a drawn one, because iced models clipping and not occlusion. **Only
/// the picture can tell them apart**, and the bar check takes one **whenever a card is open**.
///
/// It used to take one only where the scene's own key opened the card, and **every card Handoff D
/// draws is opened by its fixture instead**. Windows found it: in Segoe UI, History's
/// `needs 2 attestation(s)` is wide enough to reach the palette's bar, and the guard reported a
/// text that is not on the screen (CI run `46371138237`, twelve findings over four presets).
///
/// This holds the condition the fix turns on — **a card scene has a card open**, so the picture is
/// taken — and that the check then reports nothing for it. The matrix holds the rest, on three
/// runners and three fonts.
#[test]
fn every_card_scene_has_a_card_open_so_the_bar_check_takes_a_picture() {
    let size = harness::logical(harness::WINDOW, 1.0);
    for (name, fixture, open) in cards() {
        let screen = scene(fixture, open, Preset::LightAaa, 1.0, harness::WINDOW);
        assert!(
            screen.stikk().app().top_card().is_some(),
            "{name} is a card, and the bar check reads that to decide whether to take a picture"
        );
        let at = Cell {
            name,
            preset: Preset::LightAaa,
            zoom: 1.0,
            window: harness::WINDOW,
        };
        let mut found = Vec::new();
        label_fit(&at, &screen, &screen.survey(), &mut found);
        assert!(
            found.is_empty(),
            "{name}: every label whole and clear of the bar, with what is behind the card left \
             out of it:\n{}",
            found.join("\n")
        );
    }
    let _ = size;
    println!(
        "rule 4: {} card scenes, each with a card open and nothing of the screen behind it \
         measured",
        cards().len()
    );
}

/// **The run that fails rule 4's occlusion check: a covered text, taken for a drawn one.**
///
/// A card is opaque, so a text of the screen beneath it is not painted — and the tree gives it the
/// same rectangle as a drawn one, because iced models clipping and not occlusion. **Drawing the
/// screen without its card is what tells them apart.**
///
/// `windows-latest` found this twice: once because no picture was taken at all for a card its
/// fixture had opened (CI run `46371138237`), and once because the picture's sample crossed the
/// bar and so answered *drawn* for a text that is not there (`46375399920`). **Neither could
/// happen on this machine**, where the fonts are narrower — so this fixture makes a row wide
/// enough to reach the card's bar in any font, and holds the whole mechanism here.
#[test]
fn a_text_the_card_covers_is_not_under_its_bar() {
    let preset = Preset::LightAaa;
    let settings = harness::drawing(preset);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_palette_over_a_wide_row(), &settings, size);
    screen.window_says(size, 1.0);
    let survey = screen.survey();
    let frame = survey.card_frame.expect("the palette is a card");
    let bar_x = frame.x + frame.width - BAR_WIDTH;

    // The row behind the card, reaching the bar — without it this run proves nothing.
    let wide = survey
        .texts
        .iter()
        .find(|text| {
            text.content.contains("long enough to reach")
                && text.bounds.x + text.bounds.width > bar_x
        })
        .expect("a row behind the card that reaches the bar");

    // **The screen alone draws it**, which is what makes it the screen's and not the card's.
    let behind: Vec<(String, Rectangle)> = screen
        .texts_drawn_with(crate::shell::Draws {
            dialog: false,
            ..crate::shell::Draws::shipped()
        })
        .into_iter()
        .map(|text| (text.content, text.bounds))
        .collect();
    assert!(
        behind
            .iter()
            .any(|(content, bounds)| *content == wide.content && *bounds == wide.bounds),
        "the row is the screen's, drawn at the same place with the card taken away"
    );

    // **The old proxy would have called it drawn**: the card paints its own rows and its bar in
    // that rectangle, so it is not one flat colour.
    let picture = harness::picture(
        harness::on_palette_over_a_wide_row,
        &settings,
        size,
        crate::theme::Desktop::light(),
        None,
    );
    if let Some(area) = wide.visible_bounds {
        assert!(
            picture.colours_in(area).len() > 1,
            "which is why a flat-colour sample answered `drawn` for a text that is not there"
        );
    }

    // And the check itself reports nothing for this cell.
    let at = Cell {
        name: "the palette over a wide row",
        preset,
        zoom: 1.0,
        window: harness::WINDOW,
    };
    let mut found = Vec::new();
    label_fit(&at, &screen, &survey, &mut found);
    assert!(
        found.is_empty(),
        "a text that is not on the window is not under anything:\n{}",
        found.join("\n")
    );
    println!(
        "rule 4's failing run: the card covers the row, a flat-colour sample calls it drawn, and \
         the screen drawn alone says whose it is"
    );
}

/// The room a card wants either side of itself before a scrim can be seen there.
const CARD_MARGIN: f32 = 8.0;

/// **C6, H: a short card is short** — the ref picker, with one row in it, is nowhere near the
/// window's height, and the scrim shows above and below it.
///
/// **The run that fails it:** review v2's shape, where the card's scrolling area filled whatever
/// height it was given, so a card with a single row ran the window's full height and its way out
/// sat some 560 px below its only row (read off `c1-ref-picker.png`).
///
/// **And a long card still stops at the window**, which is the other half of the same change: a
/// shrinking height is clamped to the room the layout has.
#[test]
fn a_card_is_as_tall_as_what_is_in_it() {
    let settings = harness::drawing(Preset::DarkAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let short = Screen::opened_knowing(
        harness::on_ref_picker(),
        &settings,
        size,
        crate::theme::Desktop::dark(),
    );
    let frame = short.survey().card_frame.expect("the ref picker is a card");
    // **The room a card has**: the window, less the dialog's own padding either side.
    let room = size.height
        - 2.0
            * stikk_gui_design::tokens(Preset::DarkAaa, settings.overrides)
                .spacing
                .lg;
    // **Shorter than the room, not shorter than some fraction of it.** How tall this card comes
    // out depends on the font: `ubuntu-latest`, in DejaVu Sans, wraps its longest ref name onto
    // a third line and the card is 376 px where this machine draws 354 — and *"less than half a
    // window"* is a threshold that knows only this machine's font. What C6 asks is that the
    // height follow the content, which is this.
    assert!(
        frame.height < room,
        "a card of a few rows does not fill the room there is: the frame is {} of {room}",
        frame.height
    );

    // The picture says the same thing where a reader would see it: the scrim above and below.
    let picture = harness::picture(
        harness::on_ref_picker,
        &settings,
        size,
        crate::theme::Desktop::dark(),
        None,
    );
    let middle = (size.width / 2.0) as u32;
    let centre = picture
        .at(middle, (size.height / 2.0) as u32)
        .expect("a pixel at the window's centre");
    for edge in [2_u32, (size.height as u32).saturating_sub(3)] {
        let beside = picture
            .at(middle, edge)
            .expect("a pixel at the window's edge");
        assert_ne!(
            beside, centre,
            "the pixel at y = {edge} is the card's own, so a one-row card reaches the window's \
             edge and the scrim is nowhere above or below it"
        );
    }

    // And the long card still ends inside the window.
    let long = Screen::opened_knowing(
        harness::on_history(),
        &settings,
        size,
        crate::theme::Desktop::dark(),
    );
    let mut long = long;
    long.press(stikk_core::Key::Help);
    let help = long.survey().card_frame.expect("help is a card");
    assert!(
        help.height <= size.height,
        "a card longer than the window stops at the window: {} of {}",
        help.height,
        size.height
    );
    assert!(
        help.height > frame.height,
        "and it is taller than the one-row card: {} against {}",
        help.height,
        frame.height
    );
    // **And it fills the room it has, to the pixel**: the window less the dialog's own padding.
    // Reserving too much would leave a gap under a long card; too little, and the rows under its
    // list are squeezed — `the_tree_rules_over_one_survey_of_each_cell` measured *"Close was laid
    // out 10 high"* when `card_chrome` forgot the frame's own padding.
    let room = size.height
        - 2.0
            * stikk_gui_design::tokens(Preset::DarkAaa, settings.overrides)
                .spacing
                .lg;
    assert!(
        (help.height - room).abs() < 1.0,
        "a card longer than the window is exactly the room there is: {} against {room}",
        help.height
    );
    println!(
        "C6: the ref picker's card is {:.0} px tall and help's is {:.0}, in a window of {:.0}",
        frame.height, help.height, size.height
    );
}

/// **C1, H: a card is a card — narrower than the window, with the scrim on both sides.**
///
/// Rule 10's card-and-scrim says *you are still on the screen beneath, and this is on top of it*.
/// A surface that runs edge to edge says the opposite: it reads as a new screen, and nothing of
/// what it covers is visible.
///
/// **The run that fails it is Handoff B's own `26ab419`**: `Fill` with a maximum clamped this
/// app's container to 560 and left Snora's chrome — which wraps whatever the content asks for —
/// filling the window. `rule 4: every card inside its window` could not see it, because a card
/// equal to its window is inside it, and neither could `card_frame`, which measures the content's
/// column and not the painted card.
///
/// **Measured, both ways**: with `Fill` and a maximum this guard reports *"the action list at
/// light_aaa 1x 1280x720: the pixel at x = 2 is the card's own"* — white against white — and with
/// the card's own width it passes over every cell of the matrix.
///
/// **The card's colour is the band's commonest, not one pixel at the centre** (CI, macOS,
/// 2026-12-06). The first form of this guard compared the edge against the single pixel at the
/// window's centre, and that pixel is wherever the text happens to fall: on macOS the seal's
/// consent put an anti-aliased glyph edge at `hc_light` 1.5x 1280x720 exactly on the scrim's own
/// mid-grey (143/255), the two pixels matched, and the guard reported a card running to the
/// window's edge where the frame was 560 px wide and centred. A grey ramp through a mid-grey
/// scrim is what *any* greyscale anti-aliasing does, so the reference has to be a colour the
/// text cannot forge: the card's own left padding, a strip of eight pixels just inside the
/// card's left edge, where the card is centred and `card_width()` wide. A 120 px band at the
/// window's middle was measured first and rejected — the consent's copy fills it with glyphs,
/// and no colour held half of it.
#[test]
fn every_card_is_narrower_than_its_window_with_the_scrim_on_both_sides() {
    let mut measured = 0;
    for (name, fixture, open) in cards() {
        for (preset, zoom, window) in harness::matrix() {
            let size = harness::logical(window, zoom);
            // Only where there is room for a card and its margins; below that the card is the
            // window's width by design, and the clamp is what keeps it inside.
            // **Room for the card and a margin either side.** Below that the clamp makes the
            // card the window's width, which is the behaviour that keeps it inside.
            if size.width <= stikk_gui_design::card_width() + 2.0 * CARD_MARGIN {
                continue;
            }
            let picture = harness::picture(
                fixture,
                &harness::drawing(preset),
                size,
                harness::desktop_of(preset),
                open,
            );
            let middle = (size.height / 2.0) as u32;
            // **The card's surface, read where no glyph can be**: the card is centred and
            // `card_width()` wide, so its own left padding starts a few pixels in from
            // `(window - card) / 2`, and `spacing.md` of padding is wider than the strip read
            // here. The commonest colour of those eight pixels is the surface the scrim has to
            // differ from — and where the painted chrome is wider than the card (the defect
            // this guard is for) the strip is inside that chrome, so it reads the same surface.
            let left = ((size.width - stikk_gui_design::card_width()) / 2.0) as u32 + 3;
            // The type is left to inference: rule 1 holds this crate to naming no
            // `snora::design` path, and a pixel's colour is the picture's business, not this
            // guard's.
            let mut counts = Vec::new();
            for x in left..left + 8 {
                let pixel = picture
                    .at(x, middle)
                    .expect("a pixel in the card's own padding");
                match counts.iter_mut().find(|(seen, _)| *seen == pixel) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((pixel, 1)),
                }
            }
            let (centre, common) = counts
                .into_iter()
                .max_by_key(|(_, n)| *n)
                .expect("the strip had pixels");
            assert!(
                common >= 6,
                "{name} at {} {zoom}x {}x{}: the eight pixels at x = {left} are not one flat \
                 surface, so the card's own colour cannot be read there",
                preset.name(),
                window.width,
                window.height
            );
            for edge in [2_u32, (size.width as u32).saturating_sub(3)] {
                let beside = picture
                    .at(edge, middle)
                    .expect("a pixel at the window's edge");
                assert_ne!(
                    beside,
                    centre,
                    "{name} at {} {zoom}x {}x{}: the pixel at x = {edge} is the card's own, so \
                     the card runs to the window's edge and the scrim is nowhere",
                    preset.name(),
                    window.width,
                    window.height
                );
            }
            measured += 1;
        }
    }
    assert!(measured > 0, "the matrix found no card to measure");
    println!("C1: {measured} cards measured, each on a scrim that is visible on both sides");
}

/// **The message an arrow key makes**, as the window's own subscription delivers it.
fn arrow(named: iced::keyboard::key::Named) -> crate::Message {
    crate::Message::Key(
        iced::keyboard::Key::Named(named),
        iced::keyboard::Modifiers::default(),
        false,
    )
}

/// `↓`, that many times.
fn downs(times: usize) -> Vec<crate::Message> {
    vec![arrow(iced::keyboard::key::Named::ArrowDown); times]
}

/// **C2, H: a cursor a reader can see** — after every move, the row it is on is wholly inside the
/// card.
///
/// **The window says what it measured.** `cursor::KeepRowInView` scrolls the card and answers
/// `Message::CardFollowedCursor` with the row, the viewport and the offset it put the card at, so
/// this reads the real numbers from the real layout — and the running window records the same
/// line in its state log.
///
/// **Not from the pixels.** The first version of this guard looked for the cursor row's own two
/// accent edges in a screenshot. It passed here and reported *"the picture has []"* on
/// `ubuntu-latest`, where a one-pixel border is rasterised by a different renderer: a guard that
/// is right only for this machine's graphics is not a guard, and the review's own lesson from
/// Windows was to replace such an instrument rather than tune it.
///
/// **The run that fails it:** the window without the operation. With the task replaced by
/// `Task::none()` nothing is answered at all, and the first assertion here is that something was.
#[test]
fn a_cards_cursor_is_kept_inside_the_card() {
    let mut measured = 0;
    for (preset, zoom) in [
        (Preset::DarkAaa, 1.0),
        (Preset::DarkAaa, 1.5),
        (Preset::LightAaa, 1.5),
    ] {
        let settings = harness::drawing(preset);
        let size = harness::logical(harness::WINDOW, zoom);
        let mode = harness::desktop_of(preset);
        // Down the list a long way, then back up again: a cursor goes both ways, and the card
        // has to come back for it.
        let back_up = {
            let mut keys = downs(18);
            keys.extend(vec![arrow(iced::keyboard::key::Named::ArrowUp); 18]);
            keys
        };
        for (what, keys) in [("down the list", downs(18)), ("and back up", back_up)] {
            let (_, stikk) = harness::picture_and_state_after(
                harness::on_palette,
                &settings,
                size,
                mode,
                None,
                &keys,
            );
            let follow = stikk.followed().unwrap_or_else(|| {
                panic!(
                    "{what} at {} {zoom}x: the card never followed its cursor at all",
                    preset.name()
                )
            });
            let top = follow.row.y - follow.content.y;
            let seen_top = follow.offset.y;
            let seen_bottom = seen_top + follow.viewport.height;
            assert!(
                follow.row_is_in_view(),
                "{what} at {} {zoom}x: the row at {top}..{} is not inside the \
                 {seen_top}..{seen_bottom} the card was left at",
                preset.name(),
                top + follow.row.height
            );
            measured += 1;
        }
    }
    assert_eq!(measured, 6);
    println!("C2: 6 runs, the row the cursor is on inside the card in every one");
}

/// **C2, H: rule 8 still holds when the cursor is what scrolls the card.**
///
/// The risk C2 brings is that a card could count as *read* because the window scrolled it, rather
/// than because a reader reached its end. It cannot: **the card's end is a sensor laid out past
/// its last line** (`card::view`), and [`crate::cursor::keep_in_view`] produces no message of its
/// own — its outcome is `Chain` or `None`, never `Some` — so the latch is still fed by what the
/// drawing shows and by nothing else.
///
/// **The two halves are measured at different levels, because no one level holds both:** a
/// `Screen` is where the sensors report (a `Simulator` keeps the messages a draw makes, an
/// emulator does not), and the emulator is where the scroll happens. Here, on the `Screen`: the
/// cursor walks the whole palette, the end never comes into view, and the card is never read —
/// then one reading that says *at the end* reads it. The other half, both together in a running
/// window, is §4 of this handoff's request.
#[test]
fn a_cursor_walking_a_card_never_marks_it_read() {
    let mut screen = harness::Screen::opened_knowing(
        harness::on_palette(),
        &harness::drawing(Preset::DarkAaa),
        harness::logical(harness::WINDOW, 1.5),
        crate::theme::Desktop::dark(),
    );
    let surface = screen
        .stikk()
        .app()
        .top_card()
        .map(|(_, surface)| surface)
        .expect("the palette is open");
    for _ in 0..40 {
        screen.key(iced::keyboard::Key::Named(
            iced::keyboard::key::Named::ArrowDown,
        ));
    }
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "the cursor walked the palette and no drawing ever showed its end: {}",
        screen.stikk().state_line()
    );
    screen.stikk_mut().offer_reading(stikk_app::Reading {
        surface,
        more_above: true,
        at_end: true,
    });
    assert!(
        screen.stikk().app().seen_whole_card(),
        "and a drawing that shows the end is what reads it: {}",
        screen.stikk().state_line()
    );
    println!("C2: rule 8 holds — a cursor moving is not a reading");
}

/// **C3, H: the chooser is reachable — *Use high contrast* found in the palette, typed, chosen,
/// drawn and written.**
///
/// This is the whole wire the question was about: the window hands its own entries to the
/// program at launch, the program lists and filters them beside the catalog's, and `Enter` hands
/// the id back as `Effect::FrontEnd` for the one place that knows what it means.
///
/// **The run that fails it** is the window of Handoff D, which gave the program nothing: the
/// filter *"high contrast"* matched no row at all, so there was nothing to press. The first
/// assertion here is that run.
#[test]
fn the_theme_is_chosen_from_the_palette() {
    let (path, settings) = remembering("palette-theme", "# mine\n");
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    assert_eq!(
        screen.stikk().preset(),
        Preset::LightAaa,
        "the window starts on the preset its configuration asked for"
    );

    screen.press(stikk_core::Key::Palette);
    screen.filter("high contrast");
    let rows = screen
        .stikk()
        .app()
        .palette_matching("high contrast")
        .iter()
        .map(|action| action.name)
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        vec!["Use high contrast"],
        "the palette has the window's own entry to offer"
    );

    screen.press(stikk_core::Key::Enter);
    screen.draw();
    assert_eq!(
        screen.stikk().preset(),
        Preset::HcLight,
        "the preset is drawn at once: {}",
        screen.stikk().state_line()
    );
    assert_eq!(
        screen.stikk().notice(),
        None,
        "and nothing had to be said about remembering it"
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("read it back"),
        "# mine\ntheme = high-contrast\n",
        "the file the terminal reads next time says the same"
    );
    println!("C3: Use high contrast, found by name in the palette and carried out");
}

/// **C4, H: an Escape that arrives during a composition is not acted on** (rule 6).
///
/// **What the window receives.** winit's `Ime::Preedit` becomes
/// `iced::Event::InputMethod(Preedit(content, range))`
/// (`iced_winit-0.14.1/src/conversion.rs:320-328`), and a non-empty content is a composition in
/// progress — an empty one is iced's own *"preedit was cleared"*, issued immediately before a
/// `Commit` (`iced_core-0.14.0/src/input_method.rs:167-179`). The window's subscription reads the
/// raw stream, so it sees these whether or not a widget takes them; `text_input` keeps the same
/// pre-edit in its own state (`iced_widget-0.14.2/src/text_input.rs:1267-1290`), but that state
/// is the widget's and the window cannot ask it.
///
/// **Whether the key arrives at all is the platform's business**, and it differs: under Wayland's
/// `text-input-v3` the input method takes the key and the window is sent no key event, while
/// Windows sends it as the `Process` key (`VK_PROCESSKEY`, `iced_core-0.14.0/src/keyboard/key.rs:326`).
/// This guard is for the platform that sends the real key anyway — the window must not act on it
/// either way.
///
/// **The run that fails it:** the same two events through the window of `668692f`, which acted on
/// a captured Escape with nothing to tell it a composition was in progress. Here that is the same
/// press with no pre-edit standing — and it closes the card.
#[test]
fn an_escape_during_a_composition_is_left_to_the_composition() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let escape = iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape);

    // Composing: the card stays open, and the key belongs to the input method.
    let mut screen = Screen::opened_knowing(
        harness::on_palette(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    screen.composing(true);
    screen.key(escape.clone());
    assert!(
        matches!(
            screen.stikk().app().top_card(),
            Some((stikk_app::Overlay::Palette { .. }, _))
        ),
        "the palette is still open: {}",
        screen.stikk().state_line()
    );

    // The composition ends — an empty pre-edit, which is what arrives before a commit — and the
    // very same key is the reader's again.
    screen.composing(false);
    screen.key(escape);
    assert!(
        screen.stikk().app().top_card().is_none(),
        "and now Escape closes the card: {}",
        screen.stikk().state_line()
    );
    println!(
        "C4: Escape during a pre-edit belongs to the input method, and after it to the reader"
    );
}

/// **C4, H: what the window makes of the raw stream**, event by event.
///
/// The subscription's own decision, now a named function: which keys it takes, which it leaves to
/// the widget that captured them, and which pre-edits mean *a composition is in progress*.
#[test]
fn the_raw_stream_is_read_the_way_rule_6_asks() {
    use iced::event::Status;
    use iced::keyboard::key::Named;
    let pressed = |named: Named| {
        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
            key: iced::keyboard::Key::Named(named),
            modified_key: iced::keyboard::Key::Named(named),
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: iced::keyboard::Location::Standard,
            modifiers: iced::keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        })
    };
    let preedit = |content: &str| {
        iced::Event::InputMethod(iced::advanced::input_method::Event::Preedit(
            content.to_string(),
            None,
        ))
    };

    // A key no widget took is the reader's.
    assert!(matches!(
        crate::from_event(&pressed(Named::ArrowDown), Status::Ignored),
        Some(crate::Message::Key(..))
    ));
    // A key a widget took is that widget's — unless it is Escape, which is the way out of a card.
    assert!(crate::from_event(&pressed(Named::Backspace), Status::Captured).is_none());
    assert!(matches!(
        crate::from_event(&pressed(Named::Escape), Status::Captured),
        Some(crate::Message::Key(..))
    ));

    // A pre-edit with text in it is a composition; an empty one is the cleared pre-edit that
    // arrives before a commit, and the two ends of a composition are not compositions either.
    assert!(matches!(
        crate::from_event(&preedit("に"), Status::Ignored),
        Some(crate::Message::Composing(true))
    ));
    assert!(matches!(
        crate::from_event(&preedit(""), Status::Ignored),
        Some(crate::Message::Composing(false))
    ));
    for event in [
        iced::advanced::input_method::Event::Opened,
        iced::advanced::input_method::Event::Closed,
        iced::advanced::input_method::Event::Commit("日".to_string()),
    ] {
        assert!(
            matches!(
                crate::from_event(&iced::Event::InputMethod(event.clone()), Status::Ignored),
                Some(crate::Message::Composing(false))
            ),
            "{event:?} is not a composition in progress"
        );
    }
    println!("C4: the raw stream read — keys, the one captured key, and the pre-edits");
}

/// **C2, H: a list is walked and a text is read**, and the window answers the program the way the
/// terminal does.
///
/// `↓` on a card is the program's decision and it turns on what the front end reported: a card
/// whose end has not been in view is scrolled, and only then does its selection move (RFC 060
/// decision 3). **The terminal reports nothing for a card that is a list** — `render_palette` and
/// its five neighbours take no `Scroll` — so the program keeps its defaults there and `↓` walks
/// the rows from the first press. The window measured every card alike, so the same palette
/// behaved differently in the two front ends.
///
/// **The run that fails it:** the window as C2 first left it. Measured in the real window
/// (`r9-the-cards-again-b`): thirty `↓` scrolled the palette without moving its cursor, the
/// thirty-first moved it to row 1 and the card followed, and every press after that scrolled
/// again — `cursor 1 of 45` four presses running.
#[test]
fn a_card_that_is_a_list_is_walked_from_the_first_press() {
    let settings = harness::drawing(Preset::DarkAaa);
    let size = harness::logical(harness::WINDOW, 1.5);
    let mut screen = Screen::opened_knowing(
        harness::on_palette(),
        &settings,
        size,
        crate::theme::Desktop::dark(),
    );
    // The palette is far longer than the card at this size, and the window says so — the hint
    // under it reads *more below*. What changed is not what the window reports but what the
    // program does with it: a list is walked whatever the report says.
    assert!(
        !screen.stikk().app().at_end(),
        "the palette is longer than the card at 150 %: {}",
        screen.stikk().state_line()
    );
    for step in 1..=3_usize {
        screen.key(iced::keyboard::Key::Named(
            iced::keyboard::key::Named::ArrowDown,
        ));
        assert!(
            screen
                .stikk()
                .state_line()
                .contains(&format!("cursor {step} of")),
            "press {step} walks the list: {}",
            screen.stikk().state_line()
        );
    }

    // And a card that is a text is still read before its selection moves.
    let mut reading = Screen::opened_knowing(
        harness::on_history(),
        &settings,
        size,
        crate::theme::Desktop::dark(),
    );
    reading.press(stikk_core::Key::Help);
    assert!(
        !reading.stikk().app().at_end(),
        "the Glossary is longer than the window: {}",
        reading.stikk().state_line()
    );
    for press in 1..=3 {
        reading.key(iced::keyboard::Key::Named(
            iced::keyboard::key::Named::ArrowDown,
        ));
        assert!(
            reading.stikk().app().top_card().is_some(),
            "press {press} scrolls the Glossary and opens nothing"
        );
    }
    assert!(
        !reading.stikk().app().seen_whole_card(),
        "a text is still read before anything is chosen from it: {}",
        reading.stikk().state_line()
    );
    println!("C2: the palette is walked, the Glossary is read");
}

/// **C2, H: a card says `↓ scrolls` only where `↓` scrolls.**
///
/// The sentence is a claim about what stikk does with a key. On a card that is a list `↓` walks
/// the rows, so the claim would be false — and the real window's capture of the palette at 150 %
/// (`r9`, `c2-cursor-on-the-twenty-fifth-row.png`) showed it being made under a list the window
/// had just walked.
///
/// **The run that fails it**, measured: with the condition removed, *"the palette is a list and
/// says `↓ scrolls — there is more below`, which is not what `↓` does on it"*.
#[test]
fn only_a_card_that_scrolls_says_that_it_scrolls() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.5);
    let scrolls = crate::words::Say::CardMoreBelow.fill(&[]);
    for (name, fixture, open) in cards() {
        let mut screen =
            Screen::opened_knowing(fixture(), &settings, size, crate::theme::Desktop::light());
        if let Some(key) = open {
            screen.press(key);
        }
        let (overlay, _) = screen.stikk().app().top_card().expect("a card is open");
        let said = screen
            .survey()
            .texts
            .iter()
            .any(|text| text.content.contains(&scrolls));
        assert!(
            !(said && overlay.is_a_list()),
            "{name} is a list and says {scrolls:?}, which is not what `↓` does on it"
        );
    }
    println!("C2: no list claims to scroll");
}

/// **C5, H: a card with no cursor is a text, and `↓` reads it.**
///
/// *Loading* and the background operations are lists to look at and have no cursor to walk, so
/// `↓` has a text's work to do on them: it scrolls, and the card is read when its end has been in
/// view (RFC 060 decision 3, rule 8).
///
/// **The run that fails it is review v2's own classification**, which named those two lists: `↓`
/// then did nothing at all on them, and a keyboard reader had no way left to read a long
/// operations card — the wheel is not their tool. Measured, with those two named lists again:
/// *"`↓` on a card with no cursor asks the front end to scroll it, and answered None"*.
#[test]
fn a_card_with_no_cursor_is_read_by_the_down_key() {
    let settings = harness::drawing(Preset::DarkAaa);
    let size = harness::logical(harness::WINDOW, 1.5);
    let mut screen = Screen::opened_knowing(
        harness::on_many_operations(),
        &settings,
        size,
        crate::theme::Desktop::dark(),
    );
    let surface = screen
        .stikk()
        .app()
        .top_card()
        .map(|(_, surface)| surface)
        .expect("the operations card is open");
    assert!(
        !screen.stikk().app().at_end(),
        "two dozen operations do not fit the card: {}",
        screen.stikk().state_line()
    );

    // **`↓` asks for a scroll**, which is what a text's `↓` does, and the card is not read yet.
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "nothing has shown the card's end"
    );
    let effect = screen.stikk_mut().app_mut_for_test().nav_down();
    assert!(
        matches!(
            effect,
            stikk_app::Effect::Scroll {
                direction: stikk_app::Direction::Down,
                ..
            }
        ),
        "`↓` on a card with no cursor asks the front end to scroll it, and answered {effect:?}"
    );
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "and it is not read until a drawing shows its end: {}",
        screen.stikk().state_line()
    );

    // And when one does, it is.
    screen.stikk_mut().offer_reading(stikk_app::Reading {
        surface,
        more_above: true,
        at_end: true,
    });
    assert!(
        screen.stikk().app().seen_whole_card(),
        "the end was in view: {}",
        screen.stikk().state_line()
    );
    println!("C5: the operations card is a text — `↓` reads it, and its end is what reads it");
}

/// **RFC 076 decision 3, H: the window says what prikk attached to a sound verdict.**
///
/// prikk 0.60 stopped failing a verdict over received history signed by a key this repository has
/// not adopted: it exits 0 and lists that history instead. A screen that drew only the verdict
/// and the conditions would say *"prikk reports this repository sound"* and *"prikk reported no
/// failed condition."* over history **nothing has verified** — both true, and together
/// misleading.
///
/// **The run that fails it:** today's Verify, with `Attached` drawn as nothing. The same report
/// then draws the verdict and B1's sentence and says nothing about the history, which the second
/// half of this guard is.
#[test]
fn verify_says_what_prikk_attached_to_a_sound_verdict() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_verify_with_received_history(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| text.content.clone())
        .collect();
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));

    assert!(
        said("prikk reports this repository sound"),
        "prikk's verdict is still what it is: {drawn:?}"
    );
    assert!(
        said("1 object(s) of received history"),
        "a count heads the rows: {drawn:?}"
    );
    assert!(
        said("not verified"),
        "and says what is true of them: {drawn:?}"
    );
    assert!(
        said("received history signed by ed25519-0f1e2d3c4b5a6978, which this"),
        "prikk's own sentence, verbatim: {drawn:?}"
    );
    assert!(
        said("1 ref publication(s) still in flight"),
        "the publication in flight, with its count: {drawn:?}"
    );
    assert!(
        said("publication of heads/main is still in flight"),
        "and prikk's sentence for it: {drawn:?}"
    );
    assert!(
        said("prikk reported no failed condition."),
        "B1's sentence stays true, and is never shown alone over such history: {drawn:?}"
    );
    println!("RFC 076 §3: the window says what prikk attached to a sound verdict");
}

/// **RFC 077 decision 2, H: the window says when prikk marks a trusted key.**
///
/// prikk 0.61 refuses an adoption under an id that is not the key's own, and marks the ones an
/// earlier prikk stored. A screen drawing the id and the public key alone would list such a key
/// beside the sound ones with nothing said -- and a reader may take that id for a fingerprint of
/// the key beside it, which is exactly what prikk's own sentence warns about.
///
/// **The run that fails it:** today's Trust screen, with the soundness arm drawn as nothing. The
/// same list then draws both keys and says nothing, which the `said` assertions here are.
#[test]
fn trust_says_when_prikk_marks_a_key_as_defective() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_trust_with_a_defect(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| text.content.clone())
        .collect();
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));

    // **The key is not hidden**: prikk still trusts it, and hiding it would be a second untruth.
    assert!(
        said("ed25519-d7835618377a6b6b"),
        "the marked key is still listed: {drawn:?}"
    );
    // **prikk's own sentence, verbatim** -- not a summary, and not stikk's own wording.
    assert!(
        said(harness::PRIKKS_DEFECT),
        "prikk's words, whole: {drawn:?}"
    );
    // The sound key above it is still drawn, and says nothing of the kind.
    assert!(
        said("the-maintainer-whose-id-is-long"),
        "the sound key is untouched: {drawn:?}"
    );
    assert_eq!(
        drawn
            .iter()
            .filter(|text| text.contains("has the shape of a fingerprint"))
            .count(),
        1,
        "said once, under the key it is about: {drawn:?}"
    );
    println!("RFC 077 §2: the window says when prikk marks a trusted key as defective");
}

/// **RFC 077 decision 3, H: the window says what else prikk warned about.**
///
/// prikk 0.61 reports the temporary files an interrupted write left and **leaves the verdict
/// sound**. A screen drawing the verdict and the conditions alone would say *"prikk reports this
/// repository sound"* and *"prikk reported no failed condition."* over three files prikk had just
/// named -- RFC 076's F2 again, smaller.
///
/// **The run that fails it:** today's Verify, with the temporary-file block drawn as nothing. The
/// same report then draws the verdict and B1's sentence and nothing else, which every assertion
/// after the first two here is.
#[test]
fn verify_says_what_else_prikk_warned_about() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_verify_with_temp_files(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| text.content.clone())
        .collect();
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));

    assert!(
        said("prikk reports this repository sound"),
        "prikk's verdict is still what it is: {drawn:?}"
    );
    assert!(
        said("prikk reported no failed condition."),
        "B1's sentence stays true, and is never shown alone over these warnings: {drawn:?}"
    );
    // The two counts, each of its own kind, in one sentence -- and the reader's first question
    // answered where it is asked.
    assert!(
        said(
            "1 temporary file(s) left by a writer that is gone, and 2 whose writer cannot be \
              judged"
        ),
        "both counts: {drawn:?}"
    );
    assert!(said("nothing is lost"), "{drawn:?}");
    // prikk's paths, and why prikk could not judge the two.
    for path in [
        ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6",
        ".prikk/FORMAT.tmp.999999.1234567890abcdef",
        ".prikk/containers/index.container.tmp.424242",
    ] {
        assert!(said(path), "prikk's path {path}: {drawn:?}");
    }
    assert!(
        said("its name says another machine, or another pid namespace, wrote it"),
        "{drawn:?}"
    );
    assert!(
        said("its name does not say which machine wrote it"),
        "{drawn:?}"
    );
    // **prikk's way out, as words, planned first** -- and no action offered anywhere on screen.
    assert!(
        said("prikk doctor --remove-stale-temps --plan-only"),
        "prikk's command, planned first: {drawn:?}"
    );
    assert!(
        !drawn
            .iter()
            .any(|text| text.to_lowercase().contains("remove them now")),
        "**stikk offers no action**: {drawn:?}"
    );
    println!("RFC 077 §3: the window says what else prikk warned about");
}

/// **RFC 078 decision 2, H: the lead-in over a stopped run fits the number of routes.**
///
/// prikk 0.63 made `interrupted_materialization.routes` hold the one command the marker names,
/// where it held two. *"… then run one of:"* above a single command asks the reader to choose
/// between one thing -- and the reader of this screen is being told to run exactly that command.
///
/// **Core decides the lead-in and this screen words nothing** (RFC 070 Handoff C's rule): the
/// assertions below are about what core chose, drawn whole.
///
/// **The run that fails it:** with one constant for both forms, the second assertion failed --
/// the screen said *"run one of:"* above prikk's single route.
#[test]
fn the_lead_in_over_a_stopped_run_fits_one_route() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let drawn_in = |app| {
        let screen = Screen::opened_knowing(app, &settings, size, crate::theme::Desktop::light());
        screen
            .survey()
            .texts
            .iter()
            .map(|text| text.content.clone())
            .collect::<Vec<String>>()
    };

    // **One route: `run:`**, and prikk's command beneath it, whole.
    let drawn = drawn_in(harness::on_orientation_one_route());
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));
    assert!(
        said(
            "A checkout or branch switch stopped part-way. Move aside any file it named, then \
              run:"
        ),
        "one route, one command to run: {drawn:?}"
    );
    assert!(
        !said("run one of:"),
        "**never *one of* over a single command**: {drawn:?}"
    );
    assert!(
        said("prikk branch switch heads/main"),
        "prikk's own route, verbatim: {drawn:?}"
    );

    // **Two routes: `run one of:`** -- the other half of the same decision, still drawn.
    let longest = drawn_in(harness::on_orientation_at_its_longest());
    let said_in_longest = |needle: &str| longest.iter().any(|text| text.contains(needle));
    assert!(
        said_in_longest("then run one of:"),
        "two routes keep the plural form: {longest:?}"
    );
    println!("RFC 078 §2: the window's lead-in fits the number of prikk's routes");
}

/// **RFC 078 decision 4, H: the window says how many warnings prikk printed that it does not
/// draw.**
///
/// prikk 0.63 counts 21 kinds in `warning_counts` and leaves the verdict **sound**, so this screen
/// said *"prikk reports this repository sound"* and *"prikk reported no failed condition."* over
/// 19 kinds of warning it never mentioned -- RFC 076's F2 and RFC 077's a third time, and this
/// time for every kind at once.
///
/// **The count is prikk's and the claim is core's**, and the two kinds stikk draws itself are not
/// counted twice: the reader must not be told *"3 other warnings"* about the temporary files
/// listed directly above.
///
/// **The run that fails it:** today's Verify over the same report draws the verdict, the
/// conditions and the temporary files, and says nothing about the other three warnings.
#[test]
fn verify_says_how_many_warnings_it_does_not_draw() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_verify_with_other_warnings(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| text.content.clone())
        .collect();
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));

    // prikk's verdict and B1's sentence are still what they are, and are never shown alone.
    assert!(said("prikk reports this repository sound"), "{drawn:?}");
    assert!(said("prikk reported no failed condition."), "{drawn:?}");
    // **3 = 1 anchor + 2 signature envelopes.** The 3 temporaries prikk counted are drawn above,
    // in prikk's words, and are not in this number.
    assert!(
        said("prikk printed 3 other warning(s) that stikk doesn't show"),
        "prikk's number, less the kinds stikk draws itself: {drawn:?}"
    );
    assert!(
        said("prikk verify"),
        "prikk's own command for seeing them: {drawn:?}"
    );
    // **The heading names it for what it is**, beside the temporary files' own heading.
    assert!(said("other warnings"), "{drawn:?}");
    // **No kind is named by stikk**: prikk's JSON carries no sentence for most of them, and
    // stikk is not the author of prikk's findings.
    for kind in ["anchor_not_read", "signature_envelope", "anchor"] {
        assert!(
            !said(kind),
            "stikk words no kind of prikk's: {kind} in {drawn:?}"
        );
    }
    println!("RFC 078 §4: the window says how many of prikk's warnings it does not draw");
}

/// **RFC 077 §4, H: the window says what prikk found wrong with publication trust** (finding
/// F-A).
///
/// prikk's own condition for a damaged trust chain says *"repository has publication-trust
/// issues"* and nothing else; the chain, and the way out of it, are named only in
/// `publication_trust_issues[]`.
///
/// **The run that fails it:** today's Verify, with the rows drawn as nothing. The screen then
/// says a condition failed and not what failed, which the last two assertions here are.
#[test]
fn verify_says_what_prikk_found_wrong_with_publication_trust() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_verify_with_a_publication_trust_failure(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| text.content.clone())
        .collect();
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));

    assert!(
        said("repository has publication-trust issues"),
        "prikk's condition, as before: {drawn:?}"
    );
    assert!(
        said("PRIKK-TRUST-CHAIN-BROKEN"),
        "and prikk's code for what it is: {drawn:?}"
    );
    assert!(
        said("the trust chain is damaged (the chain holds 0 record(s)"),
        "prikk's own sentence, verbatim: {drawn:?}"
    );
    println!("RFC 077 §4: the window says what prikk found wrong with publication trust");
}

// ---------------------------------------------------------------------------------------------
// RFC 079 decision 2 — a card not drawn is never read
// ---------------------------------------------------------------------------------------------

/// **Whether a request writes** — every one of them is a `*ConfirmExecute` (`stikk_app::worker`).
///
/// Read from the request's own name rather than matched variant by variant, so a writing request
/// added after this was written is still a write here. A preview reads and is not one.
fn is_a_write(request: &stikk_app::Request) -> bool {
    format!("{:?}", request.kind).contains("ConfirmExecute")
}

/// Every request that reached the channel, named.
fn requests_on(channel: &std::sync::mpsc::Receiver<stikk_app::Request>) -> Vec<String> {
    let mut seen = Vec::new();
    while let Ok(request) = channel.try_recv() {
        let name = format!("{:?}", request.kind);
        let head = name
            .split_once(' ')
            .map_or(name.clone(), |(w, _)| w.to_string());
        seen.push(format!(
            "{head}{}",
            if is_a_write(&request) {
                " (a write)"
            } else {
                ""
            }
        ));
    }
    seen
}

// **Decision 2's two runs are gone with the last card that was not drawn** (RFC 079 Handoff C
// §2).
//
// They were `no_card_drawn_as_not_drawn_yet_is_taken_as_read` and
// `a_press_on_a_card_not_drawn_sends_no_write_request`, and they held one claim: a card whose
// body was one sentence had no reading sensors, so the program could not take it as read and no
// key on it could start a write. **Both iterated `harness::cards_not_drawn_yet`, which is empty
// now** — every `Overlay` is drawn (§1), so a run over that list would assert nothing at all,
// which is worse than no run.
//
// **What replaced their guarantee is the compiler.** `card::body` and `card::entry_of` match
// `Overlay` with no `_` arm, so a variant added with no drawing is a build error rather than a
// card that draws one sentence and quietly reports itself read. The reading gate itself is held
// by `writing::the_gate_holds_until_the_card_is_read`, both halves, on the cards that have one;
// the nine prompts have no gate to hold, because a prompt confirms nothing — `writing`'s rule 6
// runs measure what each of them does with `Enter`, `Escape` and a letter instead.

// ============================================================ RFC 083 decisions 2 and 3

/// **RFC 083's two new sentences, drawn whole in the window, at every preset and two sizes.**
///
/// The adopt card's corrected consequence (decision 2) and a closed branch's refusal
/// (decision 3). **Both are text a reader has to act on**: one is the grant they are agreeing
/// to, the other the reason an action is unavailable and the way out of it.
///
/// **Why a rule of its own.** The adopt card is not in `harness::writing_cards`, because the
/// rules over that list each ask a card a question the adopt card does not answer -- a result
/// card's verbatim lines, a prompt's text field, an entry that returns focus. Adding it there
/// made five of those rules fail on a card they were never about. A blocked preview, likewise,
/// is a **banner** and not a card at all.
///
/// **What this measures:** every word of each sentence is somewhere in the drawing, and no text
/// of it is laid out at no role's height -- `role_sizes`, the same check the rest of the matrix
/// uses, which is what catches a sentence squeezed to nothing rather than merely absent.
/// One sentence of RFC 083's two, with the fixture that opens the screen it is drawn on.
struct Sentence {
    /// How a finding names it.
    name: &'static str,
    /// The program with that screen open.
    fixture: fn() -> App,
    /// The words, taken from core rather than retyped here.
    words: String,
}

#[test]
fn rfc083s_sentences_are_drawn_whole_in_the_window() {
    drawn_whole(
        "RFC 083",
        vec![
            Sentence {
                name: "the adopt card",
                fixture: harness::on_the_adopt_card,
                words: stikk_core::ADOPT_CONSEQUENCE.to_string(),
            },
            Sentence {
                name: "a closed branch's refusal",
                fixture: harness::on_a_closed_branch_block,
                words: stikk_core::no_write_onto_a_closed_branch(
                    "heads/main",
                    stikk_prikk::BRANCH_REOPEN_FROM_MINOR,
                ),
            },
        ],
    );
}

/// **RFC 084's four new sentences, in the same cells** (decisions 4, 5 and 7).
///
/// What a removal does from prikk 0.66 -- that every writer will refuse to build on history the
/// removed key signed -- the heading over the records prikk set aside on closed branches, and
/// **decision 5's two, added when the decision was amended**: the same consequence narrowed to the
/// id where this repository holds the key twice, and the notice naming the id that stays trusted.
/// Each is text a reader acts on: two are the consequence they are agreeing to, one says that a
/// *sound* verdict has records under it that were not counted, and one is the whole of what keeps a
/// reader from believing a key they still trust is gone.
///
/// **Why these two and not decision 6's refusal**: that one is a blocked preview, which the window
/// draws as a banner and not a card, as this rule's neighbour above records.
///
/// **The run that fails it** is the same one as RFC 083's: a sentence that fits the window as it
/// opens and not the tightest cell of the matrix, in either font. `fonts.sh` runs this rule in
/// DejaVu Sans and in Noto Sans, because CI's Linux runner resolves `sans-serif` to the first
/// where this machine resolves the second.
#[test]
fn rfc084_sentences_are_drawn_whole_in_the_window() {
    drawn_whole(
        "RFC 084",
        vec![
            Sentence {
                name: "what a removal does from 0.66",
                fixture: harness::on_the_remove_key_confirmation_with_a_plan,
                words: stikk_core::REMOVE_REFUSES_HISTORY.to_string(),
            },
            Sentence {
                name: "what a removal of one of two ids does from 0.66",
                fixture: harness::on_the_remove_key_confirmation_with_two_ids,
                words: stikk_core::REMOVE_REFUSES_HISTORY_THIS_ID.to_string(),
            },
            Sentence {
                name: "the id that stays, on the card",
                fixture: harness::on_the_remove_key_confirmation_with_two_ids,
                words: stikk_core::stays_trusted_as("someone-else-again"),
            },
            Sentence {
                name: "the set-aside heading",
                fixture: harness::on_verify_with_a_set_aside_record,
                words: {
                    let stikk_core::VerifyView::Checked(checked) =
                        harness::verify_view_with_a_set_aside_record()
                    else {
                        panic!("the fixture is a run prikk answered");
                    };
                    checked
                        .set_aside_claim()
                        .expect("the fixture sets one record aside")
                },
            },
        ],
    );
}

/// **RFC 089's three new sentences, in the same cells** (decision 3).
///
/// The heading over the blocks prikk noted, and stikk's own sentence for each of the two answers
/// prikk gives to *what reaches it*. Each is text a reader acts on: the heading says that a
/// **sound** verdict has blocks under it that prikk did not count, and each sentence is the whole
/// of what tells a reader which block and how far the damage reaches -- prikk writes no sentence
/// for a note, so if stikk's is cut, nothing says it.
///
/// **The words are core's, taken from the view the fixture answers with**, not retyped here: the
/// window draws its own catalog, and `the_windows_words_for_a_note_are_cores_own_words` is what
/// holds the two together. This rule is about whether the words reach the reader whole.
///
/// **The run that fails it** is RFC 083's and RFC 084's: a sentence that fits the window as it
/// opens and not the tightest cell of the matrix, in either font. `fonts.sh` runs this rule in
/// DejaVu Sans and in Noto Sans.
#[test]
fn rfc089_sentences_are_drawn_whole_in_the_window() {
    let stikk_core::VerifyView::Checked(checked) = harness::verify_view_with_notes() else {
        panic!("the fixture is a run prikk answered");
    };
    drawn_whole(
        "RFC 089",
        vec![
            Sentence {
                name: "the heading over what prikk noted",
                fixture: harness::on_verify_with_notes,
                words: checked
                    .not_replayed_claim()
                    .expect("the fixture carries two notes"),
            },
            Sentence {
                name: "a block only received history reaches",
                fixture: harness::on_verify_with_notes,
                words: checked.not_replayed[0].claim(),
            },
            Sentence {
                name: "a block nothing reaches",
                fixture: harness::on_verify_with_notes,
                words: checked.not_replayed[1].claim(),
            },
        ],
    );
}

/// The cells, the words and the findings, for one rule's worth of sentences.
fn drawn_whole(label: &str, sentences: Vec<Sentence>) {
    let how_many = sentences.len();
    let mut findings: Vec<String> = Vec::new();
    let mut checked = 0;
    for Sentence {
        name,
        fixture,
        words: sentence,
    } in sentences
    {
        let words: Vec<String> = sentence
            .split_whitespace()
            .map(|word| {
                word.trim_matches(|c: char| !c.is_alphanumeric() && c != '`' && c != '/')
                    .to_string()
            })
            .filter(|word| word.len() >= 4)
            .collect();
        // **What this is for: a caller that passes an empty or one-word `words`**, which would
        // make the loop below measure nothing and report green. **Six, not nine** (RFC 089 §3.5):
        // *"Block <short id> doesn't replay. Nothing reaches it."* is a whole sentence of stikk's
        // own and counts six words of four characters or more, because the short words a sentence
        // needs -- *it*, *has*, *no* -- are filtered out before this. RFC 083's and RFC 084's
        // sentences are three to five times longer and pass either bound.
        assert!(words.len() >= 6, "{name}: a sentence, not a word");
        for preset in Preset::every() {
            // **The window as it opens, and the tightest cell the matrix uses**: a sentence that
            // fits one and not the other is the defect this is for.
            for (zoom, window) in [
                (1.0_f32, harness::WINDOW),
                (1.5, iced::Size::new(800.0, 600.0)),
            ] {
                let at = Cell {
                    name,
                    preset,
                    zoom,
                    window,
                };
                let screen = scene(fixture, None, preset, zoom, window);
                let survey = screen.survey();
                role_sizes(&at, &survey, &mut findings, &app_tokens(preset));
                let drawn: String = survey
                    .texts
                    .iter()
                    .map(|text| text.content.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                for word in &words {
                    if !drawn.contains(word.as_str()) {
                        findings.push(format!(
                            "{name}, {preset:?} at {}x{} zoom {zoom}: {word:?} of the sentence is \
                             nowhere in the drawing",
                            window.width, window.height
                        ));
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(
        findings.is_empty(),
        "{} finding(s):\n{}",
        findings.len(),
        findings.join("\n")
    );
    println!("{label}: {how_many} sentence(s) drawn whole in {checked} cells");
}

// ============================================================ RFC 082: what a commit records

/// **One case of the commit card**, with the records the card must draw.
struct CommitCase {
    /// How a finding names it.
    name: &'static str,
    /// What core says the commit records.
    records: stikk_core::RecordedChanges,
    /// The message the card restates (decision 6).
    message: &'static str,
    /// The declaration notices the preview carried, which RFC 082 moved out of the counts block.
    notices: Vec<String>,
    /// Words that must all be drawn somewhere in the card, across its scroll positions.
    must_say: Vec<String>,
}

/// The records for one case, built the way core builds them: from a worktree report.
fn commit_case_records(entries: &[(&str, &str)]) -> stikk_core::RecordedChanges {
    let view = stikk_core::changes_view(
        &harness::records_backend(entries),
        harness::writing_repo(),
        "heads/main",
    )
    .expect("the fixture reads")
    .view;
    stikk_core::what_a_commit_records(&view)
}

/// **RFC 082 §7 in the window: the commit card, across the theme × size matrix.**
///
/// One change, many, a rename, each labelled list and a long message -- and every word of each
/// drawn somewhere in the card, at every preset and every size. **Across scroll positions**, as
/// the TUI's own matrix does: a list taller than the card is not clipped (decision 5), it scrolls,
/// and the reading gate holds Confirm until the last row has been seen -- so a word that no
/// scroll position ever shows is the defect, and a word below the fold is not.
///
/// **Why its own rule, and not `harness::writing_cards`.** The rules over that list each ask a
/// card a question the commit card does not answer, and its confirmation entry is a *switch*
/// preview. Adding a second shape there broke five of them when RFC 083 tried it.
#[test]
fn rfc082s_commit_card_says_what_it_records_in_the_window() {
    let cases = vec![
        CommitCase {
            name: "one change",
            records: commit_case_records(&[("modified", "notes.txt")]),
            message: "a first note",
            notices: Vec::new(),
            must_say: vec![
                "Records".into(),
                "change".into(),
                "changed".into(),
                "notes.txt".into(),
            ],
        },
        CommitCase {
            name: "many changes, a rename among them",
            records: commit_case_records(&[
                ("modified", "notes.txt"),
                ("untracked", "added.txt"),
                ("missing", "gone.txt"),
            ]),
            message: "several at once",
            notices: Vec::new(),
            must_say: vec![
                "Records".into(),
                "changed".into(),
                "new".into(),
                "deleted".into(),
                "added.txt".into(),
                "gone.txt".into(),
            ],
        },
        CommitCase {
            name: "a declared rename",
            records: stikk_core::RecordedChanges {
                changes: vec![stikk_core::RecordedChange::Renamed {
                    from: "old/name.txt".into(),
                    to: "new/name.txt".into(),
                    // **Nothing else**, so the row is the move alone -- the case below carries
                    // the content words.
                    also: stikk_core::RenameAlso::Nothing,
                }],
                ..stikk_core::RecordedChanges::default()
            },
            message: "moved it",
            notices: Vec::new(),
            must_say: vec![
                "renamed".into(),
                "old/name.txt".into(),
                "new/name.txt".into(),
            ],
        },
        // **What the rename also does, on its row** (review §2.2). The longest of the three
        // sentences, because it is the one most likely to wrap away from its paths -- and the
        // matrix asks for every word in some scroll position of every theme and size.
        CommitCase {
            name: "a declared rename whose content and mode changed",
            records: stikk_core::RecordedChanges {
                changes: vec![stikk_core::RecordedChange::Renamed {
                    from: "old/name.txt".into(),
                    to: "new/name.txt".into(),
                    also: stikk_core::RenameAlso::ContentAndMode,
                }],
                ..stikk_core::RecordedChanges::default()
            },
            message: "moved it and edited it",
            notices: Vec::new(),
            must_say: vec![
                "renamed".into(),
                "old/name.txt".into(),
                "new/name.txt".into(),
                "its content and mode changed too".into(),
            ],
        },
        // **All three of the card's labelled lists, drawn together** (RFC 086 Handoff A review
        // §2.2). The third one was added by RFC 086 decision 8 and, until this case carried an
        // entry, no rule of this matrix drew it at any preset or size: every `RecordedChanges` the
        // window builds left `left_out` empty, so the row at `card.rs` could have been deleted and
        // the whole window suite would still have passed. The rows come from
        // `stikk_core::left_out_by_prikk`, the one builder the Changes screen and the terminal's
        // card use, over prikk 0.70's own shape -- a repository made inside the worktree.
        CommitCase {
            name: "the three labelled lists",
            records: stikk_core::RecordedChanges {
                changes: vec![stikk_core::RecordedChange::Changed("notes.txt".into())],
                not_recorded: vec![stikk_core::UnrecordedPath {
                    kind: "unsupported-path".into(),
                    path: "odd/name.txt".into(),
                    detail: "worktree path is not representable".into(),
                }],
                unmeasured: vec![stikk_core::UnrecordedPath {
                    kind: "typechange".into(),
                    path: "link".into(),
                    detail: String::new(),
                }],
                left_out: stikk_core::left_out_by_prikk(&[stikk_prikk::SkippedPath {
                    path: "sub/.prikk".into(),
                    kind: "nested-repository".into(),
                    detail: "a nested repository's own `.prikk`: it is not part of this \
                             repository, and commit never reads it"
                        .into(),
                }]),
            },
            message: "one of each",
            notices: Vec::new(),
            must_say: vec![
                "Not recorded:".into(),
                "measured".into(),
                "typechange".into(),
                "odd/name.txt".into(),
                "Left out by prikk:".into(),
                "sub/.prikk".into(),
            ],
        },
        CommitCase {
            // **A notice, which is its own group now** (RFC 082 §5): it was drawn inside the
            // counts block, and a commit fills no counts -- so without this case the window would
            // have drawn no notice at all and nothing here would have failed.
            name: "a declared rename prikk will not author",
            records: commit_case_records(&[("missing", "old.txt")]),
            message: "moved it, or so I thought",
            notices: vec![
                "declared rename old.txt → new.txt: prikk's report does not list new.txt, so \
                 prikk will not author it as a rename"
                    .to_string(),
            ],
            must_say: vec![
                "declared rename".into(),
                "will not author".into(),
                "new.txt".into(),
            ],
        },
        CommitCase {
            name: "a long message",
            records: commit_case_records(&[("modified", "notes.txt")]),
            message: "設定ファイルを3つ直しました。and then a much longer tail, long enough to \
                      need wrapping in every size this matrix draws",
            notices: Vec::new(),
            must_say: vec!["設定ファイルを3つ直しました。".into(), "wrapping".into()],
        },
    ];

    let mut findings: Vec<String> = Vec::new();
    let mut checked = 0;
    for case in &cases {
        for preset in Preset::every() {
            for (zoom, window) in [
                (1.0_f32, harness::WINDOW),
                (1.5, iced::Size::new(800.0, 600.0)),
            ] {
                let at = Cell {
                    name: case.name,
                    preset,
                    zoom,
                    window,
                };
                // **Built here rather than through `scene`**, which takes a plain `fn` pointer
                // and so cannot carry this case's records.
                let mut screen = harness::Screen::opened_knowing(
                    harness::on_a_commit_card(
                        case.records.clone(),
                        case.message,
                        case.notices.clone(),
                    ),
                    &harness::drawing(preset),
                    harness::logical(window, zoom),
                    harness::desktop_of(preset),
                );
                let survey = screen.survey();
                role_sizes(&at, &survey, &mut findings, &app_tokens(preset));

                // **Every scroll position**, so a row below the fold counts as drawn -- and
                // **only when there is one**. A survey lays the whole tree out, so walking a card
                // that fits is fifty cells of wasted layout: the first run of this rule took the
                // best part of an hour on its own.
                let said = |survey: &harness::Survey| -> String {
                    survey
                        .texts
                        .iter()
                        .map(|text| text.content.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                let mut drawn = said(&survey);
                // **The card's own area, by name** (RFC 087 §3): the screen behind the card has
                // one and so does the dialog holding it, and neither says whether *this card* has
                // rows below its fold.
                if survey
                    .scroll_area(crate::CARD_SCROLL)
                    .is_some_and(harness::ScrollBox::scrolls)
                {
                    let mut last = drawn.clone();
                    for _ in 0..30 {
                        screen.key(iced::keyboard::Key::Named(
                            iced::keyboard::key::Named::ArrowDown,
                        ));
                        let here = said(&screen.survey());
                        drawn.push(' ');
                        drawn.push_str(&here);
                        if here == last {
                            break;
                        }
                        last = here;
                    }
                }
                for word in &case.must_say {
                    if !drawn.contains(word.as_str()) {
                        findings.push(format!(
                            "{}, {preset:?} at {}x{} zoom {zoom}: {word:?} is in no scroll \
                             position of the card",
                            case.name, window.width, window.height
                        ));
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(
        findings.is_empty(),
        "{} finding(s):\n{}",
        findings.len(),
        findings.join("\n")
    );
    println!("RFC 082: the commit card's words are drawn in {checked} cells");
}

/// **RFC 082 decision 5 at scale, in the window: ten thousand changes** (§3).
///
/// **The numbers are printed, not asserted**: the time to build the facts, the time to open and
/// draw the card, and what two hundred `↓` presses cost. From the last of those comes the finding
/// this test exists to record -- **the window's `↓` scrolls one line and the window binds no page
/// or end key** (`keys.rs`: `ArrowDown` is the only one that reaches a card's text), so a keyboard
/// reader needs about ten thousand presses to satisfy rule 8's gate and reach Confirm. A pointer
/// reaches the end in one drag of the bar; a keyboard does not.
///
/// **What is asserted** is that the list is whole: the total says ten thousand, a row is drawn,
/// the card scrolls rather than clipping, and it is not counted as read before anyone has seen its
/// end.
#[test]
fn ten_thousand_recorded_changes_are_reachable_in_the_window() {
    let built = std::time::Instant::now();
    let records = stikk_core::RecordedChanges {
        changes: (0..10_000)
            .map(|n| stikk_core::RecordedChange::Changed(format!("build/out/{n:05}.o")))
            .collect(),
        not_recorded: Vec::new(),
        unmeasured: Vec::new(),
        left_out: Vec::new(),
    };
    let build = built.elapsed();

    let drawn = std::time::Instant::now();
    let mut screen = harness::Screen::opened_knowing(
        harness::on_a_commit_card(records, "the build folder, by accident", Vec::new()),
        &harness::drawing(Preset::DarkAaa),
        harness::logical(harness::WINDOW, 1.0),
        crate::theme::Desktop::dark(),
    );
    let draw = drawn.elapsed();

    let survey = screen.survey();
    let said: String = survey
        .texts
        .iter()
        .map(|text| text.content.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        said.contains("Records 10000 changes:"),
        "the total is said first: {said:.400}"
    );
    assert!(
        said.contains("build/out/00000.o"),
        "and the rows begin at the top: {said:.400}"
    );
    assert!(
        survey
            .scroll_area(crate::CARD_SCROLL)
            .is_some_and(harness::ScrollBox::scrolls),
        "a list this long scrolls rather than being clipped, in the card's own area: {:?}",
        survey.scrollables
    );
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "and it is not read before anybody has reached its end: {}",
        screen.stikk().state_line()
    );

    // **Two hundred presses**, to measure what one costs. The whole walk is not run: at the cost
    // measured here it is minutes, which is the finding and not a test anybody should wait for.
    let walked = std::time::Instant::now();
    for _ in 0..200 {
        screen.key(iced::keyboard::Key::Named(
            iced::keyboard::key::Named::ArrowDown,
        ));
    }
    let walk = walked.elapsed();
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "two hundred presses are nowhere near the end of ten thousand rows: {}",
        screen.stikk().state_line()
    );
    println!(
        "RFC 082 §3 RECORD  window, 10000 changes  build={build:?}  \
         open+draw(1280x720)={draw:?}  200-presses={walk:?}  \
         presses-to-the-end: a line per press by ↓ alone, and 1 by End since RFC 082 Handoff \
         B §4"
    );
}

/// **Where the window's second per keypress goes** (RFC 082 Handoff B §1), measured before
/// anything is built.
///
/// Handoff A recorded 0.97 s for one `↓` on a ten-thousand-row commit card and left §4's bound of
/// 100 ms per event to this handoff. **A bound cannot be met by guessing which part is slow**, so
/// this test splits one event into the parts the app does in order -- the program's own answer,
/// `view`, the layout, the redraw pass that runs the card's sensors, and applying what they
/// reported -- and prints them.
///
/// **It also prints the harness's own floor**, which is the renderer `iced_test` builds for every
/// draw and a real window never builds at all ([`harness::EventCost`]). Without that line a
/// reviewer cannot tell the app's cost from the instrument's.
///
/// **Three scenes, because the question is what the rows cost**: the same card with twenty rows
/// and with ten thousand, and one wheel step on the long one -- the event a pointer sends, which
/// §4 adds to the harness and §5's bound covers too.
///
/// **Nothing here is asserted but the measurement's own soundness.** The comparison this records
/// is what §5 is meant to change, so a test that asserted it would have to be deleted by the
/// work it exists to inform.
#[test]
fn rfc082b_where_the_windows_time_goes_on_one_event() {
    fn card(rows: usize) -> Screen {
        let records = stikk_core::RecordedChanges {
            changes: (0..rows)
                .map(|n| stikk_core::RecordedChange::Changed(format!("build/out/{n:05}.o")))
                .collect(),
            not_recorded: Vec::new(),
            unmeasured: Vec::new(),
            left_out: Vec::new(),
        };
        Screen::opened_knowing(
            harness::on_a_commit_card(records, "the build folder, by accident", Vec::new()),
            &harness::drawing(Preset::DarkAaa),
            harness::logical(harness::WINDOW, 1.0),
            crate::theme::Desktop::dark(),
        )
    }
    // **The mean of five presses, after one that is thrown away**: the first press of a run pays
    // for whatever the process has not done yet, and a reader's thousandth press does not.
    fn five_presses(screen: &mut Screen) -> harness::EventCost {
        screen.key(iced::keyboard::Key::Named(
            iced::keyboard::key::Named::ArrowDown,
        ));
        let mut costs = Vec::new();
        for _ in 0..5 {
            costs.push(screen.key_cost(iced::keyboard::Key::Named(
                iced::keyboard::key::Named::ArrowDown,
            )));
        }
        let mean = |pick: fn(&harness::EventCost) -> std::time::Duration| {
            costs.iter().map(pick).sum::<std::time::Duration>() / 5
        };
        harness::EventCost {
            handled: mean(|c| c.handled),
            built: mean(|c| c.built),
            renderer_and_layout: mean(|c| c.renderer_and_layout),
            renderer_floor: mean(|c| c.renderer_floor),
            redrawn: mean(|c| c.redrawn),
            reported: mean(|c| c.reported),
        }
    }

    let mut small = card(20);
    let short = five_presses(&mut small);
    let mut long = card(10_000);
    let down = five_presses(&mut long);
    let wheel = long.wheel(3.0);

    for cost in [&short, &down, &wheel] {
        assert!(
            cost.window() > std::time::Duration::ZERO,
            "an event costs something: {cost}"
        );
        assert!(
            cost.renderer_floor < cost.measured(),
            "the harness's own floor is part of what it measured, not all of it: {cost}"
        );
    }
    println!("RFC 082 Handoff B §1 RECORD  window, one event, 1280x720, debug build");
    // **The columns are the formatter's, not the literal's**: a run of four spaces inside a string
    // is what a lost `\` line-continuation leaves behind, and `literal_guard` reads one as that.
    println!("  {:<20}{short}", "↓ on 20 rows");
    println!("  {:<20}{down}", "↓ on 10000 rows");
    println!("  {:<20}{wheel}", "wheel, 3 lines");

    // **One layout of the same card from a tree that survived the step**
    // ([`harness::warm_tree_costs`]). A `Screen` throws its widget state away after every draw, so
    // every figure above shaped all ten thousand texts from nothing; a real window keeps that
    // cache, and the emulator is the only level in this crate that keeps it too. **Which of the
    // two §5 has to beat is the first thing this table has to settle.**
    //
    // **The key here is `F6`, not `↓`.** At the emulator level a card's own sensor reports are
    // thrown away (this crate's harness header, and `emulator.rs:465`), so the program is never
    // told the card is short of its end, `App::at_end` answers its documented default -- *"no
    // report means at the end"* -- and `↓` asks the runtime for nothing at all. A focus operation
    // does, and **any** widget operation makes the emulator build the tree from the kept cache and
    // lay it out, which is the cost being measured. What triggers the layout is not the point;
    // what one layout of ten thousand rows costs is.
    //
    // **It was `Tab` until 0.77** (RFC 087 decision 11, §10.3). `render` answers Tab inside the
    // view now, so the window asks the runtime for nothing when one is pressed and this test would
    // have measured no layout at all. `F6` is the key stikk still answers with an operation of its
    // own (`snora::keyboard::cycle_zones`, then `focus_zone`, in `Stikk::key`), and it moves focus
    // between the frame's zones -- so it is the same kind of event as before: one key, one focus
    // operation, one layout of the kept tree. **The figures mean what they meant**: they are the
    // cost of laying ten thousand rows out again from the cache, not the cost of the key.
    fn rows_fixture<const N: usize>() -> App {
        let records = stikk_core::RecordedChanges {
            changes: (0..N)
                .map(|n| stikk_core::RecordedChange::Changed(format!("build/out/{n:05}.o")))
                .collect(),
            not_recorded: Vec::new(),
            unmeasured: Vec::new(),
            left_out: Vec::new(),
        };
        harness::on_a_commit_card(records, "the build folder, by accident", Vec::new())
    }
    let zone_keys: Vec<crate::Message> = (0..4)
        .map(|_| {
            crate::Message::Key(
                iced::keyboard::Key::Named(iced::keyboard::key::Named::F6),
                iced::keyboard::Modifiers::empty(),
                false,
            )
        })
        .collect();
    let mut warm = Vec::new();
    for (rows, fixture) in [
        (20_usize, rows_fixture::<20> as fn() -> App),
        (10_000, rows_fixture::<10_000> as fn() -> App),
    ] {
        let steps = harness::warm_tree_costs(
            fixture,
            &harness::drawing(Preset::DarkAaa),
            harness::logical(harness::WINDOW, 1.0),
            crate::theme::Desktop::dark(),
            &zone_keys,
        );
        for (n, step) in steps.iter().enumerate() {
            println!(
                "  one layout, tree kept, {rows} rows, step {}  update={:.2}ms laid-out={:.2}ms \
                 ({} operation(s))",
                n + 1,
                step.updated.as_secs_f64() * 1000.0,
                step.actions.as_secs_f64() * 1000.0,
                step.performed,
            );
        }
        warm.extend(steps);
    }
    assert!(
        warm.iter().any(|step| step.performed > 0),
        "the window asked the runtime for an operation, which is what gets the tree laid out \
         from the kept cache: {warm:?}"
    );
}

/// **The four keys move the window's card, and say what they moved it by** (RFC 082 Handoff B §4,
/// §6).
///
/// **At the emulator level, because that is where the window's own tasks are performed.** A
/// `Screen` hands the program a key and draws it, but drops the `Task` the window answers with —
/// so a scroll the window asked for never happens there. The emulator runs it, which is the only
/// level in this crate where `cursor::move_through` actually reaches a scrollable (this crate's
/// harness header, and RFC 070 Handoff D's review C2, which measured the same thing for the
/// cursor).
///
/// **What is asserted is the measurement the operation made**, from the layout that moved the
/// card: a page is what the reader sees less one line; `End` leaves the card at its end; `Home`
/// brings it back to the start.
///
/// **Four cells, not sixteen**: each run pumps a real emulator, and what varies here is the
/// viewport's height and the line height — a preset's colours cannot change where a card stands.
/// So: both window sizes, and both zooms, which are the two things that do.
///
/// **The run that fails it:** a page of the whole viewport height. `by()` is then the viewport,
/// the assertion's one-line tolerance is exceeded in every cell, and the reader loses a row on
/// every press.
#[test]
fn rfc082b_a_page_and_the_ends_move_the_windows_card() {
    let mut measured = 0;
    for (zoom, window) in [
        (1.0_f32, harness::WINDOW),
        (1.0, harness::SMALL),
        (1.5, harness::WINDOW),
        (1.5, harness::SMALL),
    ] {
        let settings = harness::drawing(Preset::DarkAaa);
        let size = harness::logical(window, zoom);
        let line = crate::line_height(&stikk_gui_design::tokens(
            Preset::DarkAaa,
            settings.overrides,
        ));
        let named = |key| {
            crate::Message::Key(
                iced::keyboard::Key::Named(key),
                iced::keyboard::Modifiers::empty(),
                false,
            )
        };
        let at = format!("{}x{} at {zoom}x", window.width, window.height);

        // A page down: as much as the reader can see, less one line.
        let (_, stikk) = harness::picture_and_state_after(
            harness::on_a_commit_card_past_the_fold,
            &settings,
            size,
            crate::theme::Desktop::dark(),
            None,
            &[named(iced::keyboard::key::Named::PageDown)],
        );
        let moved = stikk
            .moved()
            .unwrap_or_else(|| panic!("{at}: Page Down moved nothing at all"));
        // **The rule in this test's own words, not a call to the function under test.**
        // `fails-without.sh` reverted `cursor::a_page` to the whole viewport and this run stayed
        // green: the assertion had called `a_page` for the expected value, so the revert moved
        // both sides of it at once. A test that cannot fail when the rule it names is broken
        // measures nothing, and the script's verdict is what said so.
        //
        // The floor (`.max(line_height)`, for a card shorter than one line) is the unit test's
        // business; here the card is a hundred and twenty rows and the viewport is many lines.
        let page = moved.viewport.height - line;
        assert!(
            (moved.by() - page).abs() < 1.0,
            "{at}: a page moved {:.1}, and a page is {page:.1} \
             (a viewport {:.1} tall, less a {line:.1} line)",
            moved.by(),
            moved.viewport.height
        );
        assert!(
            !moved.at_the_end(),
            "{at}: one page is not the end of a hundred and twenty rows"
        );

        // End: the end of the text, in one press.
        let (_, stikk) = harness::picture_and_state_after(
            harness::on_a_commit_card_past_the_fold,
            &settings,
            size,
            crate::theme::Desktop::dark(),
            None,
            &[named(iced::keyboard::key::Named::End)],
        );
        let moved = stikk
            .moved()
            .unwrap_or_else(|| panic!("{at}: End moved nothing at all"));
        assert!(
            moved.at_the_end(),
            "{at}: End left the card at {:.1} of {:.1}",
            moved.offset.y,
            moved.furthest()
        );

        // And Home comes back, from there.
        let (_, stikk) = harness::picture_and_state_after(
            harness::on_a_commit_card_past_the_fold,
            &settings,
            size,
            crate::theme::Desktop::dark(),
            None,
            &[
                named(iced::keyboard::key::Named::End),
                named(iced::keyboard::key::Named::Home),
            ],
        );
        let moved = stikk
            .moved()
            .unwrap_or_else(|| panic!("{at}: Home moved nothing at all"));
        assert!(
            moved.at_the_start(),
            "{at}: Home left the card at {:.1}",
            moved.offset.y
        );
        measured += 3;
    }
    assert_eq!(measured, 12);
    println!(
        "RFC 082 Handoff B §4: 12 runs, a page and both ends measured from the layout that moved \
         the card"
    );
}

/// **A card that is a list is walked, not paged** (§3), in the window.
///
/// The palette's rows are chosen from; there is nothing to read past them. So the four keys ask
/// for nothing, and — the half that matters — **the card does not move**: a reader whose selection
/// is on row three does not find the list scrolled away under it.
///
/// **The run that fails it:** `text_scrolls_here` answering `true` for every card. The palette
/// then pages, and the cursor stays where it was while the rows move.
#[test]
fn rfc082b_the_windows_list_cards_do_not_page() {
    let settings = harness::drawing(Preset::DarkAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let named = |key| {
        crate::Message::Key(
            iced::keyboard::Key::Named(key),
            iced::keyboard::Modifiers::empty(),
            false,
        )
    };
    let (_, stikk) = harness::picture_and_state_after(
        harness::on_palette,
        &settings,
        size,
        crate::theme::Desktop::dark(),
        None,
        &[
            named(iced::keyboard::key::Named::PageDown),
            named(iced::keyboard::key::Named::End),
            named(iced::keyboard::key::Named::Home),
        ],
    );
    assert!(
        stikk.moved().is_none(),
        "no page key moved the palette: {:?}",
        stikk.moved()
    );
    // **The palette's own cursor**, read from the card the program holds -- not from the pixels,
    // which cannot tell a selection that stayed from one that moved and came back.
    match stikk.app().top_card() {
        Some((stikk_app::Overlay::Palette { cursor, .. }, _)) => assert_eq!(
            *cursor, 0,
            "and the selection is where it was, after four keys that do not belong to a list"
        ),
        other => panic!("the palette is the card on top: {other:?}"),
    }
}

/// **§5's bound: every event on a ten-thousand-row card answered within 100 ms** (RFC 082
/// Handoff B §5).
///
/// **Measured where a window's cost can be read, which §1 had to establish first.** A [`Screen`]
/// builds a fresh widget state tree for every draw, with an empty `user_interface::Cache`, so it
/// shapes all ten thousand texts again on every event — 0.78 s a press, which is the figure
/// Handoff A recorded and the figure §4's bound was proposed against. **A real window keeps that
/// cache**, and so does the emulator (`iced_test-0.14.0/src/emulator.rs:186-207`). With the tree
/// kept, one layout of the same card costs about 18 ms.
///
/// So the bound is asserted on the warm path, which is the one a reader is on: the first press of
/// a session pays for shaping the card once, and the second and every one after it do not.
///
/// **What is asserted** is the warm per-event cost of `End` and `Page Down` — the two keys this
/// handoff adds, on the card §3 of the RFC names. **The first step is excluded by name**: it is
/// the one that shapes ten thousand paragraphs, and the handoff's bound is about answering a
/// reader's keypress, not about opening the card (which §5 asks for separately and does not bind).
///
/// **The run that fails it:** the bound set to the `Screen` figure. It would then be unmeetable
/// without changing how the card is built, which §1's table says is the instrument's cost and not
/// the app's.
///
/// **`#[ignore]`d, and run by `records-at-scale.sh`** (review v1 §2.7). A wall-clock assertion in
/// the ordinary suite is a test CI can fail with nothing wrong: three shared runners, a debug
/// build, and a machine whose load this test cannot see. The figure is still asserted — by the
/// script that records it, where a failure is read by whoever ran it — and the suite keeps
/// [`rfc082b_a_warm_event_costs_a_fraction_of_the_cold_one`], which holds the same claim in a
/// shape no busy machine can move.
#[test]
#[ignore = "a wall-clock bound: run by records-at-scale.sh, which records what it measured"]
fn rfc082b_each_event_on_ten_thousand_rows_is_within_the_bound() {
    let settings = harness::drawing(Preset::DarkAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let named = |key| {
        crate::Message::Key(
            iced::keyboard::Key::Named(key),
            iced::keyboard::Modifiers::empty(),
            false,
        )
    };
    // End, then a page back, then End again: three events, the first of which is the cold one.
    let keys = [
        named(iced::keyboard::key::Named::End),
        named(iced::keyboard::key::Named::PageUp),
        named(iced::keyboard::key::Named::End),
        named(iced::keyboard::key::Named::PageUp),
    ];
    let steps = harness::warm_tree_costs(
        harness::on_ten_thousand_recorded_changes,
        &settings,
        size,
        crate::theme::Desktop::dark(),
        &keys,
    );
    assert_eq!(steps.len(), 4);
    for (n, step) in steps.iter().enumerate() {
        assert!(
            step.performed > 0,
            "press {}: the window asked for no operation at all, so nothing was measured: \
             {step:?}",
            n + 1
        );
    }
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    for (n, step) in steps.iter().enumerate().skip(1) {
        let whole = ms(step.updated) + ms(step.actions);
        assert!(
            whole <= 100.0,
            "press {}: {whole:.1} ms, over the 100 ms bound (update {:.2} ms, layout {:.1} ms)",
            n + 1,
            ms(step.updated),
            ms(step.actions)
        );
    }
    // **And the wheel, which §5's bound also names** (*every key or scroll event*). It is
    // measured on [`harness::Reader`] because that is the only level that can: the emulator has
    // no wheel interaction, and a `Screen` re-shapes every text per draw.
    //
    // **Both turns are warm, and the measurement says so**: opening a `Reader` draws once, and
    // that draw is what shapes the ten thousand paragraphs -- so the shaping is paid before the
    // first turn rather than by it. That is also what a reader's first wheel event costs in a
    // real window, where the card was drawn before their finger moved.
    let mut reader =
        harness::Reader::open(harness::on_ten_thousand_recorded_changes(), &settings, size);
    let first_turn = reader.wheel(3.0);
    let second_turn = reader.wheel(3.0);
    assert!(
        ms(second_turn) <= 100.0 && ms(first_turn) <= 100.0,
        "a turn of the wheel on ten thousand rows: {:.1} ms then {:.1} ms, over the 100 ms bound",
        ms(first_turn),
        ms(second_turn)
    );
    println!(
        "RFC 082 Handoff B §5 RECORD  window, 10000 changes, one event, tree kept, bound 100ms"
    );
    for (n, step) in steps.iter().enumerate() {
        println!(
            "  [within_the_bound] press {} ({}){}  update={:.2}ms laid-out={:.1}ms  total={:.1}ms",
            n + 1,
            if n % 2 == 0 { "End" } else { "Page Up" },
            if n == 0 { ", the cold one" } else { "" },
            ms(step.updated),
            ms(step.actions),
            ms(step.updated) + ms(step.actions),
        );
    }
    println!(
        "  [within_the_bound] the wheel, 3 lines (both warm: opening the card paid the shaping)  \
         first={:.1}ms  second={:.1}ms",
        ms(first_turn),
        ms(second_turn)
    );
}

/// **§6, H: one press of `End` reads a card to its end, and *Confirm* follows** — across the
/// theme × size matrix (RFC 082 Handoff B §6).
///
/// **The whole wire, in one run.** The window's dispatch turns the key into an `Intent`; the
/// program answers `Effect::Scroll { by: Step::Edge }`; `act_on` sends the task; the task's
/// operation runs against the live widget tree, where **iced's own `snap_to`** moves the card;
/// the next redraw publishes the scrollable's position, as iced publishes it after an operation
/// (`iced_widget-0.14.2/src/scrollable.rs:1083`); the program's latch takes that report; and
/// `card.rs:1571` and `app.rs:3745` — the window's Confirm control and the program's refusal —
/// both read that latch. **So this asserts the latch**: it is the one fact both sides of the gate
/// consult, and neither computes anything of its own.
///
/// **Why this needs [`harness::Reader`]**: a `Screen` throws the scroll position away between
/// draws, and `iced_test`'s emulator throws the redraw's messages away. The level's own doc
/// records both, with the lines.
///
/// **The run that fails it** is the one this handoff replaces: `End` carried out as one row. A
/// card 120 rows long is then 119 rows from its end, the latch stays shut, and *Confirm* stays
/// unavailable to a reader who pressed the key that should have taken them there.
/// `fails-without.sh` reverts it in `cursor.rs` and runs this test.
#[test]
fn rfc082b_one_press_of_end_reads_the_card_and_confirm_follows() {
    let named = |key| iced::keyboard::Key::Named(key);
    let mut measured = 0;
    let mut said: Option<String> = None;
    for preset in [Preset::DarkAaa, Preset::LightAaa] {
        for zoom in [1.0, 1.25] {
            let settings = harness::drawing(preset);
            let size = harness::logical(harness::WINDOW, zoom);
            let mut reader =
                harness::Reader::open(harness::on_a_commit_card_past_the_fold(), &settings, size);
            assert!(
                !reader.stikk().app().seen_whole_card(),
                "{} {zoom}x: the card opens unread, and nothing but a drawing can read it: {}",
                preset.name(),
                reader.stikk().state_line()
            );

            reader.key(named(iced::keyboard::key::Named::End));

            let moved = reader.stikk().moved().unwrap_or_else(|| {
                panic!(
                    "{} {zoom}x: End moved nothing at all: {}",
                    preset.name(),
                    reader.stikk().state_line()
                )
            });
            assert!(
                moved.at_the_end(),
                "{} {zoom}x: End left the card at {:.0} of {:.0}, not at its end",
                preset.name(),
                moved.offset.y,
                moved.furthest()
            );
            assert!(
                reader.stikk().app().seen_whole_card(),
                "{} {zoom}x: the card is at its end and the gate is still shut: {}",
                preset.name(),
                reader.stikk().state_line()
            );

            // **And back**, so the press is a place and not a one-way door.
            reader.key(named(iced::keyboard::key::Named::Home));
            let home = reader.stikk().moved().expect("Home moved the card back");
            assert!(
                home.at_the_start(),
                "{} {zoom}x: Home left the card at {:.0}, not at its start",
                preset.name(),
                home.offset.y
            );
            // **The latch does not open and shut**: rule 8 asks whether the reader has seen the
            // whole card, not whether they are still looking at its end (RFC 060 decision 3).
            assert!(
                reader.stikk().app().seen_whole_card(),
                "{} {zoom}x: a card read once stays read: {}",
                preset.name(),
                reader.stikk().state_line()
            );
            // **The log's own sentence about the press**, recorded rather than described: a
            // reader's report of a key that seemed to do nothing is answered from this line.
            if measured == 0 {
                said = Some(crate::log::label(
                    &crate::Message::CardMoved(moved),
                    preset,
                    std::time::Duration::ZERO,
                ));
            }
            measured += 1;
        }
    }
    assert_eq!(measured, 4);
    println!(
        "RFC 082 Handoff B §6: 4 runs (2 themes x 2 sizes), one press of End reads the card and \
         the gate opens in every one"
    );
    // **Each line says whose it is** (review v1 §2.7): two tests printing into one record left
    // this card's sentence under the ten-thousand-row heading, where it read as that card's.
    println!(
        "  [one_press_of_end] a card past the fold, not the ten-thousand-row one \u{2014} the state \
         log's own words for the first press: {}",
        said.expect("a press was measured")
    );
}

/// **Nothing the window offers by name is an entry a name cannot carry out** (review v1 §2.2).
///
/// The window adds entries of its own to the program's palette (`window_entries`), and it had been
/// leaving `window.zones` out by a filter of its own: *the theme chooser has no key and no hint, so
/// the palette is the only way to it*. That filter happened to exclude the zone key; it did not
/// say why, and `window.zones` carried `by_name: true` while being unchoosable — Snora answers
/// `F6` before this app is asked.
///
/// So the catalog marks it (`Action::by_name` is false), and this holds the window's list to that
/// marking rather than to the coincidence: whatever `window_entries` comes to filter on, it may
/// never offer a row that would do nothing when a reader chooses it.
///
/// **The run that fails it:** `by_name: true` back on `window.zones` **and** `window_entries`
/// filtering on something that admits it (its `hint.is_none()`, say) — or, more simply, this list
/// gaining an entry the catalog says is taught and not offered.
#[test]
fn no_entry_the_window_offers_is_one_a_name_cannot_carry_out() {
    for action in crate::window_entries() {
        assert!(
            action.by_name,
            "{}: the window offers it by name, and the catalog says a name cannot carry it out",
            action.id
        );
    }
    // **And the one this is about is still in the catalog**, taught by the shortcuts sheet: the
    // rule is *not offered*, never *not there*.
    let zones = stikk_core::actions::desktops_own()
        .iter()
        .find(|action| action.id == "window.zones")
        .expect("the desktop's own table still teaches the zone key");
    assert!(!zones.by_name, "and it is marked as taught, not offered");
    assert!(
        !crate::window_entries().iter().any(|a| a.id == zones.id),
        "so the window does not offer it"
    );
}

/// **On a typed confirmation, `Home` is the field's and `Page Down` is the card's** (§3.3, and
/// review v1 §2.4, which asked for this at H level rather than composed from unit tests).
///
/// **What this adds over the two dispatch tests.** Those drive `keys::dispatch` with the flag set;
/// this drives the real window with a real typed confirmation on top, so the flag itself comes
/// from `Stikk::wants_text_input` through `update`'s own call, and iced's `text_input` is the
/// widget that actually receives the key. The widget's half had been read in iced's source
/// (`text_input.rs:1119,1139` capture `Home` and `End`) and never run.
///
/// **Why the card may not move on `Home`.** A reader typing a branch name into a card longer than
/// the window would have the text jump under their hand, and the caret they were steering would be
/// somewhere else. The page keys still move the card, because a reader agreeing to something long
/// must be able to read it while they type.
///
/// **The run that fails it:** `keys::dispatch`'s `text_focus` arm answering `Intent::Edge` for
/// `Home`, or `lib.rs`'s `update` passing `false` where it passes `self.app.wants_text_input()`.
#[test]
fn rfc082b_a_typed_confirmations_field_keeps_home_while_the_card_keeps_page_down() {
    let named = |key| iced::keyboard::Key::Named(key);
    for preset in [Preset::DarkAaa, Preset::LightAaa] {
        let settings = harness::drawing(preset);
        // **The smaller of the matrix's two sizes**, so the adopt card is longer than the window
        // and there is something for a page key to move.
        let size = harness::logical(harness::SMALL, 1.0);
        let mut reader = harness::Reader::open(harness::on_the_adopt_card(), &settings, size);
        let at = preset.name();
        assert!(
            reader.stikk().app().wants_text_input(),
            "{at}: a typed confirmation is a card with a field"
        );

        reader.key(named(iced::keyboard::key::Named::Home));
        assert!(
            reader.stikk().moved().is_none(),
            "{at}: Home belongs to the field, and the card moved: {}",
            reader.stikk().state_line()
        );
        reader.key(named(iced::keyboard::key::Named::End));
        assert!(
            reader.stikk().moved().is_none(),
            "{at}: End belongs to the field too: {}",
            reader.stikk().state_line()
        );

        reader.key(named(iced::keyboard::key::Named::PageDown));
        let moved = reader.stikk().moved().unwrap_or_else(|| {
            panic!(
                "{at}: Page Down still moves the card a reader is typing under: {}",
                reader.stikk().state_line()
            )
        });
        assert!(
            moved.by() > 0.0,
            "{at}: and it moved forwards, by {:.0}",
            moved.by()
        );
    }
}

/// **The window reaches the end of seventy thousand changes, and the gate opens** (review v1
/// §2.1's last item).
///
/// **Why the window is asked the terminal's question.** The terminal confirmed a commit over
/// 70,000 files whose last 4,460 rows it had never drawn: its offsets were `u16`, so its *"at the
/// end"* saturated. The window's offsets are `f32` pixels and its rows are laid out by iced, so
/// the same card should behave exactly as the ten-thousand one does — **which is a claim, and a
/// claim about a reader's safety is not left as one.**
///
/// **It is `#[ignore]`d and run by `records-at-scale.sh`** (review v1 §2.7's shape): laying out
/// seventy thousand paragraphs takes seconds, and this is a measurement of a card nobody but a
/// script opens. It prints what it cost, so the report carries the figure §2.1 asks for.
///
/// **The run that fails it:** `Step::Edge` carried out as one row (`cursor::move_through`
/// returning `Task::none()` for it), the same revert the ten-thousand rule names.
#[test]
#[ignore = "seventy thousand paragraphs: run by records-at-scale.sh, which records what it cost"]
fn rfc082b_the_window_reaches_the_end_of_seventy_thousand_changes() {
    let settings = harness::drawing(Preset::DarkAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let built = std::time::Instant::now();
    let app = harness::on_seventy_thousand_recorded_changes();
    let build = built.elapsed();
    let opened = std::time::Instant::now();
    let mut reader = harness::Reader::open(app, &settings, size);
    let open = opened.elapsed();
    assert!(
        !reader.stikk().app().seen_whole_card(),
        "the card opens unread: {}",
        reader.stikk().state_line()
    );

    let pressed = std::time::Instant::now();
    reader.key(iced::keyboard::Key::Named(iced::keyboard::key::Named::End));
    let one_press = pressed.elapsed();
    let moved = reader
        .stikk()
        .moved()
        .unwrap_or_else(|| panic!("End moved nothing: {}", reader.stikk().state_line()));
    assert!(
        moved.at_the_end(),
        "one press of End reaches the end of seventy thousand changes: {:.0} of {:.0}",
        moved.offset.y,
        moved.furthest()
    );
    assert!(
        reader.stikk().app().seen_whole_card(),
        "and the gate rule 8 keeps is open: {}",
        reader.stikk().state_line()
    );
    println!(
        "RFC 082 Handoff B review v1 §2.1 RECORD  window, 70000 changes  build={build:?}  \
         open+draw(1280x720)={open:?}  End(press-and-draw)={one_press:?}  \
         at_the_end=true  seen_whole_card=true"
    );
}

/// **A warm event on ten thousand rows costs a fraction of the first one** (review v1 §2.7) —
/// §5's claim, in the one shape a busy machine cannot move.
///
/// **Why this one is in the suite and the millisecond bound is not.** §5 asks for 100 ms an event,
/// and the window answers in about 20 ms — on *this* machine, in a debug build, with the load it
/// had. CI runs the same assertion on three shared runners, where a figure four times larger means
/// nothing is wrong. So the suite asserts what the window actually does differently: **it keeps
/// the widget tree, so the shaping of ten thousand paragraphs is paid once.** A ratio between two
/// events of the same run cancels the machine out.
///
/// **A fifth is the threshold, and the margin is wide on purpose**: measured, warm presses are
/// about a fortieth of the cold one (0.87 s against 18–22 ms). A fifth fails the moment the first
/// press's work is paid again — which is the regression this guards — and survives a runner that
/// is busy in the middle of the run.
///
/// **The run that fails it:** `harness::warm_tree_costs` building a fresh `emulator::Emulator` per
/// step, so each press shapes the card again: measured, 802 ms against 845 ms, the 1 : 1 the
/// review read in [`Screen`]'s column and what made Handoff A's 0.97 s figure. It is a case in
/// `fails-without.sh`.
///
/// **It is the emulator's tree that matters, not the `Reader`'s `Cache`.** Building a fresh
/// `user_interface::Cache` in `Reader` on every event — what this doc named before review v2
/// §2.5 asked for the run — **does not fail this test**: the cost the first press pays is the
/// shaping of ten thousand paragraphs on the emulator's own tree, and that is what the second
/// press does not pay again.
#[test]
fn rfc082b_a_warm_event_costs_a_fraction_of_the_cold_one() {
    let settings = harness::drawing(Preset::DarkAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let named = |key| {
        crate::Message::Key(
            iced::keyboard::Key::Named(key),
            iced::keyboard::Modifiers::empty(),
            false,
        )
    };
    let keys = [
        named(iced::keyboard::key::Named::End),
        named(iced::keyboard::key::Named::PageUp),
        named(iced::keyboard::key::Named::End),
    ];
    let steps = harness::warm_tree_costs(
        harness::on_ten_thousand_recorded_changes,
        &settings,
        size,
        crate::theme::Desktop::dark(),
        &keys,
    );
    assert_eq!(steps.len(), 3);
    let cost = |step: &harness::WarmStep| step.updated + step.actions;
    let cold = cost(&steps[0]);
    for (n, step) in steps.iter().enumerate().skip(1) {
        let warm = cost(step);
        assert!(
            warm * 5 < cold,
            "press {}: {:.1} ms against a first press of {:.1} ms \u{2014} the widget tree is not \
             being kept, or the card is being shaped again",
            n + 1,
            warm.as_secs_f64() * 1000.0,
            cold.as_secs_f64() * 1000.0
        );
    }
}

// ------------------------------------- RFC 084 decision 2: the current branch, closed

/// **The window names a closed current branch and says it is closed, with core's sentence under
/// it** (RFC 084 decision 2).
///
/// The window has no status bar to put the word beside the name in -- its header names the screen
/// and the repository, and the key line is below -- so Orientation's own branch row is where it
/// says it, in the catalog's words, with core's sentence under the row. That sentence is the one
/// Commit, Seal and Undo answer with, so a reader meets one wording for one fact in either front
/// end. **No second sentence of the view's own.**
///
/// **The run that fails it:** the arm that drew `Closed` through `Branch`, which named the branch
/// and said nothing at all -- the window's half of F1.
#[test]
fn rfc084_a_closed_current_branch_is_named_and_said_to_be_closed() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut view = harness::orientation_view();
    view.prikk_minor = 67;
    view.current_branch = stikk_model::CurrentBranch::Closed(
        stikk_model::RefName::parse("heads/main").expect("a ref name"),
    );
    let (tx, _rx) = std::sync::mpsc::channel();
    let app = stikk_app::App::from_state("/repo", stikk_app::OrientationState::Loaded(view), tx);
    let screen = Screen::open(app, &settings, size);
    let drawn: Vec<String> = screen
        .texts()
        .into_iter()
        .map(|text| text.content)
        .collect();
    let joined = drawn.join("\n");
    assert!(
        joined.contains("\u{2066}heads/main\u{2069}"),
        "the branch is named, between the isolates:\n{joined}"
    );
    assert!(
        joined.contains("prikk's current branch, closed"),
        "the catalog's words say it is closed:\n{joined}"
    );
    assert!(
        joined.contains("heads/main is closed, and stikk writes nothing onto a closed branch"),
        "core's sentence is under the row:\n{joined}"
    );
    assert!(
        joined.contains("prikk branch reopen heads/main"),
        "the reopen clause this prikk can honour:\n{joined}"
    );
    println!("RFC 084 §2: the window says the branch you are on is closed");
}

/// **RFC 084 decision 7, H: the window says what prikk set aside.**
///
/// From prikk 0.66 a record only closed branches reach, signed by a key that does not count here,
/// is reported and the verdict stays sound. A screen that drew only the verdict would say
/// *"prikk reports this repository sound"* over records prikk had just named -- true, and together
/// misleading, which is RFC 076 decision 3's lesson applied to a new array.
///
/// **The verdict is prikk's, unchanged**, and this guard asserts that too: the list is information,
/// not a finding of stikk's.
///
/// **The run that fails it:** the same report before the reader read the array, where
/// `checked.set_aside` is empty and the screen draws the verdict alone.
#[test]
fn rfc084_verify_says_what_prikk_set_aside() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_verify_with_a_set_aside_record(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| text.content.clone())
        .collect();
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));

    assert!(
        said("prikk reports this repository sound"),
        "the verdict is prikk's, unchanged: {drawn:?}"
    );
    assert!(
        said("1 record(s) only closed branches reach"),
        "a count heads the rows: {drawn:?}"
    );
    assert!(
        said("set aside, still readable"),
        "and says what the list is: {drawn:?}"
    );
    assert!(
        said("heads/old"),
        "the closed branch that reaches it: {drawn:?}"
    );
    assert!(
        said("ed25519-0f1e2d3c4b5a6978"),
        "the key that signed it: {drawn:?}"
    );
    assert!(
        said("prikk extract --ref heads/old"),
        "prikk's own sentence, whole: {drawn:?}"
    );
    println!("RFC 084 §7: the window says what prikk set aside, and leaves the verdict alone");
}

/// **RFC 089 decision 3, H: the window says what prikk noted, in two voices.**
///
/// From prikk 0.71 a block whose state root its patches do not produce, and which nothing local
/// reaches, is noted and the repository **passes**. A screen that drew only the verdict would say
/// *"prikk reports this repository sound"* over the one thing prikk said about that block -- RFC
/// 076 decision 3's lesson again, on a third array.
///
/// **prikk writes no sentence for a note** (RFC 089 F1), so stikk has one of its own here. That is
/// exactly the shape `ER-02` is about: stikk's sentence is drawn as the window's own words, and
/// **prikk's reason under `Label::PrikkReported`**, never the other way round. This guard reads the
/// order of the texts, which is what says which label each is under.
///
/// **The verdict is prikk's, unchanged**, and this guard asserts that too.
///
/// **The run that fails it:** stikk's sentence drawn under prikk's label (`fails-without.sh`, §3's
/// window case), and the same report before the reader read the array, where `not_replayed` is
/// empty and the screen draws the verdict alone.
#[test]
fn rfc089_verify_says_what_prikk_noted_in_two_voices() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_verify_with_notes(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    // **The drawing, with its wrap collapsed.** A text's content carries the layout's own line
    // breaks as runs of spaces, so a needle of more than one word is a needle about where this
    // font happened to break -- which is not what this rule is about (the terminal's own tests
    // read a frame the same way, through `prose`). `drawn_whole` is where every word's presence is
    // measured cell by cell.
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| {
            text.content
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));
    let at = |needle: &str| {
        drawn
            .iter()
            .position(|text| text.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is drawn; the screen says:\n{drawn:#?}"))
    };

    assert!(
        said("prikk reports this repository sound"),
        "the verdict is prikk's, unchanged: {drawn:?}"
    );
    assert!(
        said("2 block(s) that don't replay"),
        "a count heads the rows: {drawn:?}"
    );
    assert!(
        said("prikk notes them and doesn't count them against the verdict."),
        "and says what prikk did with them: {drawn:?}"
    );
    assert!(
        said("Only received history reaches it."),
        "stikk's sentence for a received block: {drawn:?}"
    );
    assert!(
        said("Nothing reaches it."),
        "and for one nothing reaches: {drawn:?}"
    );
    assert!(
        said("state root does not match authoritative replay"),
        "prikk's reason, to its last word: {drawn:?}"
    );
    // **Whose words are whose**: stikk's sentence is above the label, prikk's reason below it.
    let claim = at("Only received history reaches it.");
    // **The label itself, as its own text** -- not `prikk reported no failed condition.`, which is
    // drawn above it and which a substring search finds first (measured, 2026-12-28).
    let label = drawn
        .iter()
        .position(|text| text == crate::words::Label::PrikkReported.word())
        .unwrap_or_else(|| panic!("prikk's label is drawn; the screen says:\n{drawn:#?}"));
    let reason = at("state root does not match authoritative replay");
    assert!(
        claim < label,
        "stikk's sentence is not under prikk's label: {drawn:#?}"
    );
    assert!(label < reason, "and prikk's reason is: {drawn:#?}");
    // **And never joined**: no one text holds both voices.
    assert!(
        !drawn
            .iter()
            .any(|text| text.contains("doesn't replay") && text.contains("integrity error")),
        "the two voices are two texts: {drawn:#?}"
    );
    println!("RFC 089 §3: the window says what prikk noted, each voice under its own label");
}

/// **RFC 089 decision 3, H: a failed verdict keeps its notes in the window too.**
///
/// prikk can note a block while failing the verdict for another reason. **The run that fails it**
/// is a screen that drew the notes only under a sound verdict, which is the same defect in the
/// other direction (`Checked::attached`'s rule).
#[test]
fn rfc089_a_failed_verdict_keeps_its_notes_in_the_window() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_verify_failed_with_a_note(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    // The wrap collapsed, as in the rule above.
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| {
            text.content
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let said = |needle: &str| drawn.iter().any(|text| text.contains(needle));
    assert!(
        said("prikk reports 2 problem(s)"),
        "the verdict is prikk's: {drawn:?}"
    );
    assert!(
        said("1 block(s) that don't replay"),
        "and the note is still drawn: {drawn:?}"
    );
    assert!(said("Nothing reaches it."), "with its sentence: {drawn:?}");
    println!("RFC 089 §3: a failed verdict keeps the notes prikk attached to it");
}

/// **RFC 084 decision 4, H: the window shows prikk's own removal plan.**
///
/// Before the card asks, stikk runs `trust maintainer remove --plan-only`, which writes nothing, and
/// draws what prikk printed: how many objects would stop verifying and of what kind, the refs that
/// hold them, and -- from prikk 0.66 -- which branches writers will then refuse to build on. **Every
/// line, whole**, and stikk's old *if* is not drawn beside them.
///
/// **The run that fails it:** the same card at prikk 0.59, which is `the remove-key confirmation`
/// among the card scenes: the hedge, and no plan.
#[test]
fn rfc084_the_remove_card_draws_prikks_own_plan() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let screen = Screen::opened_knowing(
        harness::on_the_remove_key_confirmation_with_a_plan(),
        &settings,
        size,
        crate::theme::Desktop::light(),
    );
    let drawn: Vec<String> = screen
        .survey()
        .texts
        .iter()
        .map(|text| text.content.clone())
        .collect();
    let joined = drawn.join("\n").replace('\n', " ");
    let said = |needle: &str| joined.contains(needle);

    assert!(
        said("What prikk says this would stop"),
        "stikk's label over prikk's prose: {drawn:?}"
    );
    assert!(
        said("stops 3 object(s) verifying"),
        "prikk's own count: {drawn:?}"
    );
    assert!(
        said("writers will then refuse to build on"),
        "and what 0.66 added to it: {drawn:?}"
    );
    assert!(
        said("nothing was written"),
        "prikk's own last line: {drawn:?}"
    );
    assert!(
        said("will refuse to build on history it signed"),
        "the consequence this version's removal really has: {drawn:?}"
    );
    assert!(
        !said("If this key sealed blocks in this repository"),
        "no hedge beside a count: {drawn:?}"
    );
    println!("RFC 084 §4: the window shows prikk's removal plan, and drops stikk's if");
}

// =============================================================================================
// RFC 085 §2 — what Snora 0.72 draws differently
// =============================================================================================

/// **Whether two pictures of the same scene differ at this pixel**, beyond what a renderer's own
/// rounding moves.
///
/// Eight of 255 on any channel: the two pictures are the same tree drawn twice by the same
/// renderer, so anything that differs at all differs because something was drawn there. The
/// threshold is for the antialiasing at a rounded corner, which can land a channel or two apart
/// between two passes.
fn differs_at(before: &harness::Picture, after: &harness::Picture, x: u32, y: u32) -> bool {
    match (before.at(x, y), after.at(x, y)) {
        (Some(a), Some(b)) => {
            let off = |p: f32, q: f32| (p - q).abs() > 8.0 / 255.0;
            off(a.r, b.r) || off(a.g, b.g) || off(a.b, b.b)
        }
        _ => false,
    }
}

/// **The run of pixels that focus added along one row**, between `from` and `to` — the first and
/// the last, as distances from `edge`.
///
/// `step` is `-1` to walk left or up from the control's edge and `1` to walk right or down, so the
/// answer is always *(nearest, furthest) from the control*, whichever side is measured.
fn focus_ink_on_a_line(
    before: &harness::Picture,
    after: &harness::Picture,
    line: impl Iterator<Item = (u32, u32)>,
) -> Option<(usize, usize)> {
    let mut first = None;
    let mut last = 0;
    for (step, (x, y)) in line.enumerate() {
        if differs_at(before, after, x, y) {
            first.get_or_insert(step);
            last = step;
        }
    }
    first.map(|first| (first, last))
}

/// **Snora 0.68's focus ring, measured in the window** (RFC 085 §2): it is drawn on all four sides
/// of the control that has focus, **clear of the control itself**, and it reaches no neighbour and
/// no edge of the card it is in.
///
/// **What 0.68 changed.** Every preset's ring used to be drawn `2` logical pixels outside the
/// control, whatever its width (`snora-design-0.65.0/src/presets.rs:15`,
/// `FocusTokens::new(ring_width, 2.0, …)`), and a ring is stroked **inward** from that rectangle:
/// the 2 px rings of the four presets this app draws therefore ended exactly on the control's own
/// edge, and the 3 px rings of the high-contrast pair were drawn a pixel *into* it. From 0.68 the
/// offset is the width plus a constant band (`snora-design-0.72.0/src/presets.rs:28`,
/// `ring_width + FOCUS_GAP`), so the ring sits **4** px out at the two AAA presets and **5** at
/// the two high-contrast ones, and the surface shows between the control and its ring.
///
/// **No golden picture of this app held it.** stikk's own rule over the ring is rule 3's mark
/// floor, which measures the ring's **colour** from the tokens (`marks_below_their_floor`), and no
/// rule measured where it is drawn — so this change could move the drawing of every control in
/// the app without one test saying anything. That is the finding; this is the measurement.
///
/// **How the ring is found: by what focus added.** The same scene is drawn twice, once with focus
/// nowhere and once with focus on the consent's checkbox, and the pixels that differ are the ring
/// — there is nothing else, because a control's own fill does not change with focus (iced 0.14's
/// `button::Status` has no focused variant, which is why Snora draws a ring at all). That needs no
/// knowledge of the ring's colour, which Snora may replace with black or white where the preset's
/// own `focus` does not read against the page (`snora-0.72.0/src/control.rs:34`, unchanged since
/// 0.65), and no font: it is the difference between two drawings of one tree.
#[test]
fn rfc085_the_focus_ring_is_drawn_whole_and_clear_of_what_is_near_it() {
    let mut findings: Vec<String> = Vec::new();
    let mut clipped_sides: Vec<String> = Vec::new();
    for preset in Preset::every() {
        for window in [harness::WINDOW, harness::SMALL] {
            let settings = harness::drawing(preset);
            let size = harness::logical(window, 1.0);
            let at = format!("{} at {}x{}", preset.name(), size.width, size.height);
            let mut reader = harness::Reader::open(harness::on_the_seal_consent(), &settings, size);
            reader.desktop_says(harness::desktop_of(preset));
            // **The consent's own entry is its text** (RFC 079 Q1), so the card opens with focus
            // on no control at all — which is what makes the first picture one without a ring.
            let before = reader.picture();
            assert!(
                reader
                    .survey()
                    .controls
                    .iter()
                    .all(|control| !control.focused),
                "{at}: the consent opens with focus on none of its controls, or the picture \
                 before focus already holds a ring"
            );
            reader.focus_on(crate::CARD_CONSENT);
            let after = reader.picture();
            let survey = reader.survey();
            let control = survey
                .named(crate::CARD_CONSENT)
                .unwrap_or_else(|| panic!("{at}: the consent draws its checkbox"))
                .bounds;
            let tokens = stikk_gui_design::tokens(preset, harness::stikk_overrides());
            let offset = tokens.focus.ring_offset;
            let width = tokens.focus.ring_width;
            let reach = offset.ceil() as u32 + 2;

            // **What would cut the ring off: the card's own scrolling area.** The ring is drawn
            // in a layer of its own, but `with_layer` takes the viewport the parent gave the
            // control (`snora-interaction-0.72.0/src/control.rs:1091`), so a ring that reaches
            // past the scrollable the control is in is not drawn there at all. The innermost
            // scrollable that holds the control is the one that clips it.
            let clip = survey
                .scrollables
                .iter()
                .map(|box_| box_.bounds)
                .filter(|bounds| covers(*bounds, control))
                .min_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)));

            // **Each side, walking out of the control**: the nearest pixel focus changed and the
            // furthest. The nearest is the ring's inner edge, the furthest its outer edge.
            let mid_y = control.center_y().round() as u32;
            let mid_x = control.center_x().round() as u32;
            let left = control.x.round() as u32;
            let right = (control.x + control.width).round() as u32;
            let top = control.y.round() as u32;
            let bottom = (control.y + control.height).round() as u32;
            let room = |side: &str| -> f32 {
                let Some(clip) = clip else {
                    return f32::INFINITY;
                };
                match side {
                    "left" => control.x - clip.x,
                    "right" => (clip.x + clip.width) - (control.x + control.width),
                    "top" => control.y - clip.y,
                    _ => (clip.y + clip.height) - (control.y + control.height),
                }
            };
            let sides: [(&str, Option<(usize, usize)>); 4] = [
                (
                    "left",
                    focus_ink_on_a_line(
                        &before,
                        &after,
                        (0..reach).map(|d| (left.saturating_sub(d), mid_y)),
                    ),
                ),
                (
                    "right",
                    focus_ink_on_a_line(&before, &after, (0..reach).map(|d| (right + d, mid_y))),
                ),
                (
                    "top",
                    focus_ink_on_a_line(
                        &before,
                        &after,
                        (0..reach).map(|d| (mid_x, top.saturating_sub(d))),
                    ),
                ),
                (
                    "bottom",
                    focus_ink_on_a_line(&before, &after, (0..reach).map(|d| (mid_x, bottom + d))),
                ),
            ];
            let mut measured = Vec::new();
            for (side, run) in sides {
                let room = room(side);
                let Some((inner, outer)) = run else {
                    // **A side the card itself cuts off** is recorded, not asserted: nothing in
                    // `stikk-gui-design` or in Snora can draw a ring in pixels the card's own
                    // scrolling area clips away, and the card is not this handoff's to change.
                    if room + 0.5 < offset {
                        clipped_sides.push(format!(
                            "{at}: the {side} of the ring is clipped — the control sits {room} px \
                             from the {side} edge of the card's scrolling area, and the ring is \
                             drawn {offset} px out"
                        ));
                        measured.push(format!("{side} clipped at {room} px"));
                    } else {
                        findings.push(format!(
                            "{at}: no ring on the {side} of the consent's checkbox, with {room} px \
                             of room for one"
                        ));
                    }
                    continue;
                };
                measured.push(format!("{side} {inner}..{outer}"));
                // **The band 0.68 added**: the ring's inner edge stands off the control, so the
                // surface shows between them. One pixel is the floor; the tokens ask for
                // `offset - width`, which is 2 in every preset.
                if inner < 1 {
                    findings.push(format!(
                        "{at}: the ring touches the {side} edge of the control it marks \
                         (nearest changed pixel {inner} out, offset {offset}, width {width})"
                    ));
                }
                let want = offset.round() as usize;
                if outer + 1 < want || outer > want + 1 {
                    findings.push(format!(
                        "{at}: the ring's {side} outer edge is {outer} px out, and the preset's \
                         own offset is {offset}"
                    ));
                }
            }

            // **Clear of the card's edge**, which is what a ring drawn further out can reach.
            let ring = Rectangle {
                x: control.x - offset,
                y: control.y - offset,
                width: control.width + 2.0 * offset,
                height: control.height + 2.0 * offset,
            };
            if let Some(frame) = survey.card_frame
                && !covers(frame, ring)
            {
                findings.push(format!(
                    "{at}: the ring {ring:?} is not inside the card's own frame {frame:?}"
                ));
            }
            // **And of its neighbours**: the ring is drawn in a layer above every sibling, so a
            // neighbour it reaches is not painted over it — it is drawn on the neighbour.
            for other in &survey.controls {
                if other.id.as_ref() == Some(&iced::widget::Id::from(crate::CARD_CONSENT)) {
                    continue;
                }
                if other.bounds.intersects(&ring) {
                    findings.push(format!(
                        "{at}: the ring reaches another control: {:?} at {:?}",
                        other.id, other.bounds
                    ));
                }
            }
            for other in &survey.unavailable {
                if other.intersects(&ring) {
                    findings.push(format!(
                        "{at}: the ring reaches an unavailable control at {other:?}"
                    ));
                }
            }
            println!(
                "RFC 085 §2: {at}: ring_width {width}, ring_offset {offset}; measured {}",
                measured.join(", ")
            );
        }
    }
    for clipped in &clipped_sides {
        println!("RFC 085 §2 FINDING: {clipped}");
    }
    // **Three sides of four, in every cell, and the fourth named.** A ring that stopped being
    // drawn would leave `clipped_sides` holding every side of every cell, and this is what says
    // so: the consent's checkbox is flush with the start edge of the card's scrolling area and
    // with nothing else.
    assert!(
        clipped_sides.len() == 8,
        "one side of the ring is clipped in each of the matrix's eight cells, and no more: \
         {clipped_sides:#?}"
    );
    assert!(
        findings.is_empty(),
        "Snora 0.72's focus ring, in the window: {findings:#?}"
    );
}

/// Whether two colours are the same to within what a renderer's rounding moves (4 of 255).
fn same_colour(a: snora::design::Color, b: snora::design::Color) -> bool {
    let off = |p: f32, q: f32| (p - q).abs() > 4.0 / 255.0;
    !(off(a.r, b.r) || off(a.g, b.g) || off(a.b, b.b))
}

/// **The box around every pixel of `colour` in `area`**, and how many there were.
fn ink_of(
    picture: &harness::Picture,
    area: Rectangle,
    colour: snora::design::Color,
) -> Option<(Rectangle, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0_u32, 0_u32);
    let mut found = 0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (from_x, from_y) = (area.x.max(0.0) as u32, area.y.max(0.0) as u32);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (to_x, to_y) = (
        (area.x + area.width).ceil() as u32,
        (area.y + area.height).ceil() as u32,
    );
    for y in from_y..to_y.min(picture.height) {
        for x in from_x..to_x.min(picture.width) {
            if picture.at(x, y).is_some_and(|at| same_colour(at, colour)) {
                found += 1;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    (found > 0).then(|| {
        (
            Rectangle {
                x: x0 as f32,
                y: y0 as f32,
                width: (x1 - x0 + 1) as f32,
                height: (y1 - y0 + 1) as f32,
            },
            found,
        )
    })
}

/// **Snora 0.69's checkbox tick, measured in the window** (RFC 085 §2): the consent's box, given,
/// draws its tick inside its own square, in the colour the preset names for it — and it is drawn
/// from **Snora's own font**, so it is the same mark in every font the window may be drawn in.
///
/// **What 0.69 changed.** The tick used to be the text `U+2713` in whatever font the window draws
/// with, and from 0.69 it is `U+10FD00` from `snora-marks`, a font that travels inside
/// `snora-interaction` and is loaded into iced's font system when the first mark is built
/// (`snora-interaction-0.72.0/src/em.rs:187-247`). What operations are told is still `U+2713`, so
/// a selector that looked for the old character still finds it.
///
/// **No golden picture of this app had ever drawn a tick.** Every rule over the cards draws the
/// consent as a reader first meets it — `acknowledged: false`, and an unchecked box draws a space
/// — so the one mark this change is about was in no measurement of stikk at all. That is why
/// [`harness::on_the_seal_consent_given`] exists.
///
/// **Run this in both fonts** (`fonts.sh`): the figures it prints are the tick's own box inside
/// the mark's square, and a mark drawn from Snora's font is the same box in DejaVu Sans and in
/// Noto Sans. The test asserts what holds in any font — the tick is drawn, it is inside its
/// square, and it is the square's own ink — and prints what makes the two runs comparable.
#[test]
fn rfc085_the_consents_tick_is_drawn_inside_its_own_square() {
    let mut findings: Vec<String> = Vec::new();
    for preset in Preset::every() {
        for window in [harness::WINDOW, harness::SMALL] {
            let settings = harness::drawing(preset);
            let size = harness::logical(window, 1.0);
            let at = format!("{} at {}x{}", preset.name(), size.width, size.height);
            let tokens = stikk_gui_design::tokens(preset, harness::stikk_overrides());
            // **The two colours the skin draws a given box in** (the design path's own:
            // `snora-widgets-0.72.0/src/form.rs`, `Skin::colors`): the square is filled with
            // `accent` and the tick is drawn on it in `accent_text`.
            let accent = tokens.palette.accent;
            let on_accent = tokens.palette.accent_text;

            let mode = harness::desktop_of(preset);
            let given = harness::picture(
                harness::on_the_seal_consent_given,
                &settings,
                size,
                mode,
                None,
            );
            let screen =
                Screen::opened_knowing(harness::on_the_seal_consent_given(), &settings, size, mode);
            let control = screen
                .survey()
                .named(crate::CARD_CONSENT)
                .unwrap_or_else(|| panic!("{at}: the consent draws its checkbox"))
                .bounds;

            // **The square is the accent-filled box at the start of the control**, and the tick is
            // the `accent_text` ink inside it.
            let Some((square, filled)) = ink_of(&given, control, accent) else {
                findings.push(format!(
                    "{at}: no part of the consent's control is filled with the preset's accent, \
                     so the box does not draw as given at all"
                ));
                continue;
            };
            // **The tick is everything inside the square that is not the fill.** A glyph is drawn
            // with antialiasing, so only its core carries the tick's own colour exactly and the
            // rest is the blend between it and the fill — counting the exact colour alone would
            // report a tick of seven pixels and call the mark a speck. The square's inside is a
            // flat fill and the glyph, so *not the fill* is the glyph.
            let inside = Rectangle {
                x: square.x + 3.0,
                y: square.y + 3.0,
                width: square.width - 6.0,
                height: square.height - 6.0,
            };
            let mut ink = 0;
            let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0_u32, 0_u32);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            for y in (inside.y as u32)..(inside.y + inside.height).ceil() as u32 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                for x in (inside.x as u32)..(inside.x + inside.width).ceil() as u32 {
                    if given.at(x, y).is_some_and(|at| !same_colour(at, accent)) {
                        ink += 1;
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x);
                        y1 = y1.max(y);
                    }
                }
            }
            if ink == 0 {
                findings.push(format!(
                    "{at}: the box is filled, and nothing is drawn on it: no tick in {square:?}"
                ));
                continue;
            }
            let tick = Rectangle {
                x: x0 as f32,
                y: y0 as f32,
                width: (x1 - x0 + 1) as f32,
                height: (y1 - y0 + 1) as f32,
            };
            // **The mark's own colour is in it**: the glyph's core is drawn in `accent_text`, and
            // a blur that held none of it would not be the preset's tick.
            if ink_of(&given, inside, on_accent).is_none() {
                findings.push(format!(
                    "{at}: nothing inside the box is the preset's own `accent_text`, so whatever \
                     is drawn there is not the tick"
                ));
            }
            // **A mark, not a speck and not the whole square**: the glyph covers part of its box.
            let share = (ink as f32) / (inside.width * inside.height);
            if !(0.15..0.80).contains(&share) {
                findings.push(format!(
                    "{at}: the tick covers {:.1} % of the inside of its square, which is no mark",
                    share * 100.0
                ));
            }
            // **And an unchecked box is not filled at all** — the same card, as every other rule
            // draws it, which is what makes the measurement above a measurement of the tick.
            let unchecked =
                harness::picture(harness::on_the_seal_consent, &settings, size, mode, None);
            // **In the square's own place**, because the accent is the colour this app's other
            // marks are drawn in too: a line 44 px wide under the control is drawn in it whether
            // the box is given or not, and a leg that looked at the whole control would read that
            // line as a fill.
            let still = ink_of(&unchecked, square, accent).map_or(0, |(_, n)| n);
            if still * 4 > filled {
                findings.push(format!(
                    "{at}: the consent not given fills {still} px of the square's own place with \
                     the accent, against {filled} px when it is given — a given box and a box not \
                     given cannot be told apart by it"
                ));
            }
            println!(
                "RFC 085 §2: {at}: the square {}x{} at ({}, {}), {filled} px of accent; the tick \
                 {}x{} at ({}, {}), {ink} px, {:.1} % of the square's inside",
                square.width,
                square.height,
                square.x,
                square.y,
                tick.width,
                tick.height,
                tick.x,
                tick.y,
                share * 100.0
            );
        }
    }
    assert!(
        findings.is_empty(),
        "Snora 0.72's checkbox tick, in the window: {findings:#?}"
    );
}

/// **What lets rule 2's check skip a mark**: this app writes none of its own, so a text that says
/// what Snora's tick says can only be Snora's tick.
///
/// [`role_sizes`] passes over a text whose content is [`SNORAS_TICK`], because a control's mark is
/// laid out by the mark font's own metrics and belongs to no role of this app. **A skip is only
/// honest while nothing of this app's own could land in it** -- so every word this app writes is
/// read here: the catalog's own labels and names, every sentence in [`crate::words`], and every
/// fact a screen or a card supplies.
///
/// **The run that fails it** is at the end: the same search over a string that does hold the mark
/// finds it, so a search that found nothing above was looking.
#[test]
fn no_words_of_this_apps_own_are_snoras_mark() {
    let marks: Vec<(char, &str)> = vec![
        ('\u{2713}', "the tick Snora announces"),
        ('\u{10fd00}', "the tick Snora draws"),
        ('\u{10fd01}', "the chevron"),
        ('\u{10fd02}', "the cross"),
        ('\u{10fd03}', "the slash"),
        ('\u{10fd04}', "the slash's gap"),
    ];
    let holds = |text: &str| -> Option<&'static str> {
        marks
            .iter()
            .find(|(mark, _)| text.contains(*mark))
            .map(|(_, name)| *name)
    };
    let mut words: Vec<(String, String)> = Vec::new();
    for say in crate::words::Say::every() {
        words.push((format!("{say:?}"), say.template().to_string()));
    }
    for action in stikk_core::actions::all() {
        words.push((
            format!("the catalog's {:?}", action.id),
            action.name.to_string(),
        ));
        if let Some(key) = action.key {
            words.push((
                format!("the catalog's key for {:?}", action.id),
                key.label(),
            ));
        }
    }
    for (name, _, _) in every_screen() {
        for fact in harness::facts_of(name) {
            words.push((format!("a fact of {name}"), fact));
        }
    }
    for (name, _, _) in cards() {
        for fact in harness::facts_of_card(name) {
            words.push((format!("a fact of {name}"), fact));
        }
    }
    let found: Vec<String> = words
        .iter()
        .filter_map(|(where_, text)| {
            holds(text).map(|mark| format!("{where_} holds {mark}: {text:?}"))
        })
        .collect();
    assert!(
        found.is_empty(),
        "this app writes a mark of Snora's own, which rule 2's check would then pass over: \
         {found:#?}"
    );
    // The run that fails it: a word that does hold the mark.
    assert_eq!(
        holds(&format!("read and understood {SNORAS_TICK}")),
        Some("the tick Snora announces"),
        "the search finds the mark when it is there"
    );
    assert!(words.len() > 500, "{} words were read", words.len());
}

// ---------------------------------------------------------------------------------------------
// RFC 085 §3 — who keeps a card's cursor in view, now that Snora brings its own
// ---------------------------------------------------------------------------------------------

/// **Which mechanism scrolls a card to its cursor** (RFC 085 §3): `cursor.rs`'s own operation, or
/// Snora 0.69's *focus moved without the pointer scrolls into view*, or both.
///
/// **Measured, and nothing changed.** The handoff's three outcomes are: only `cursor.rs` acts,
/// which this records; both act and agree, which is reported and stopped on; both act and differ,
/// which is reported with both numbers.
///
/// **How the two are told apart.** `cursor.rs` answers every scroll it asks for as a message
/// (`Message::CardFollowedCursor`), carrying the row it measured and the offset it put the card
/// at, so the window's own record says what it did. The card's offset after the key is read from
/// the live tree. **A second scroller would leave the tree somewhere that message does not name**,
/// so the two agreeing at every step of a walk down the list and back is the measurement.
///
/// **And the control that could be the second scroller is named.** On the action list and the ref
/// picker the card's entry is [`crate::CARD_ROW`] — the row the cursor is on, which *moves* when
/// the cursor does, so focus lands on a row further down and Snora's rule could bring it into
/// view. On the palette the entry is the field, which never moves. Each card is measured with
/// focus where the window itself puts it (`card::entry_of`), and the two row cards again with
/// focus nowhere at all: if both walks leave the card at the same offsets, nothing but `cursor.rs`
/// moved it.
///
/// **Only the cells where the card is longer than its room.** A card that fits has nothing for
/// either mechanism to do, and an assertion over it would pass on a window where the question was
/// never asked — so the four cells of the matrix are walked and the ones that scroll are measured,
/// with the rest named in the record.
#[test]
fn rfc085_one_mechanism_keeps_the_cursors_row_in_view() {
    let down = harness::named(iced::keyboard::key::Named::ArrowDown);
    let up = harness::named(iced::keyboard::key::Named::ArrowUp);
    let settings = harness::drawing(Preset::LightAaa);
    let mut rows: Vec<String> = Vec::new();
    let mut disagreed: Vec<String> = Vec::new();
    let mut fitted: Vec<String> = Vec::new();
    let mut never_scrolled: Vec<&'static str> = Vec::new();
    let mut walked: Vec<&'static str> = Vec::new();

    for (name, fixture) in [
        ("the action list", harness::on_action_list as fn() -> App),
        ("the palette", harness::on_palette),
        ("the ref picker", harness::on_a_long_ref_picker),
    ] {
        // **Where the window itself puts focus** when the card opens (rule 6) — asked of the
        // program, so this measures the app and not a rig.
        let entry = {
            let app = fixture();
            let (overlay, _) = app.top_card().expect("the fixture is on a card");
            crate::card::entry_of(overlay)
        };
        let mut scrolled_somewhere = false;
        for window in [harness::WINDOW, harness::SMALL] {
            for zoom in [1.0, 1.5] {
                let size = harness::logical(window, zoom);
                let cell = format!(
                    "{name} at {}x{} / {:.0}%",
                    window.width,
                    window.height,
                    zoom * 100.0
                );
                let mut walks: Vec<(bool, Vec<f32>)> = Vec::new();
                for with_focus in [true, false] {
                    // The palette's entry is its field, which cannot move: one run says all there
                    // is to say about it.
                    if !with_focus && entry != Some(crate::CARD_ROW) {
                        continue;
                    }
                    let at = if with_focus {
                        format!("{cell}, focus on {}", entry.unwrap_or("nothing"))
                    } else {
                        format!("{cell}, focus nowhere")
                    };
                    let mut reader = harness::Reader::open(fixture(), &settings, size);
                    if with_focus && let Some(entry) = entry {
                        reader.focus_on(entry);
                    }
                    let Some(card) = the_cards_own_scrollable(&reader.survey()) else {
                        if with_focus {
                            let frame = reader.survey().card_frame;
                            let boxes: Vec<String> = reader
                                .survey()
                                .scrollables
                                .iter()
                                .map(|box_| {
                                    format!(
                                        "{:.0} tall at y {:.0} holding {:.0}",
                                        box_.bounds.height, box_.bounds.y, box_.content.height
                                    )
                                })
                                .collect();
                            fitted.push(format!(
                                "{cell}: the card fits its room, so neither mechanism has \
                                 anything to do (the card's frame {frame:?}, the scrollables \
                                 {boxes:?})"
                            ));
                        }
                        continue;
                    };
                    assert!(
                        card.offset.y.abs() < 0.5,
                        "{at}: the card opens at its top, so every offset below is a key's doing"
                    );
                    scrolled_somewhere = true;
                    // **Down the list, past the fold, and back up past the top**: twelve presses
                    // down takes the cursor below the fold of each of these cards, and fourteen
                    // back up is two more than it takes to return — so the top is reached and
                    // pressed against.
                    let mut offsets: Vec<f32> = Vec::new();
                    for (step, (way, key)) in (0..12)
                        .map(|_| ("down", down.clone()))
                        .chain((0..14).map(|_| ("up", up.clone())))
                        .enumerate()
                    {
                        reader.key(key);
                        let survey = reader.survey();
                        let offset = the_cards_own_scrollable(&survey)
                            .map_or(f32::NAN, |card| card.offset.y);
                        offsets.push(offset);
                        let followed = reader.stikk().followed();
                        let said = followed.map(|follow| follow.offset.y);
                        let focused: Vec<String> = survey
                            .controls
                            .iter()
                            .filter(|control| control.focused)
                            .map(|control| format!("{:?}", control.id))
                            .collect();
                        rows.push(format!(
                            "| {at} | {step} {way} | {} | {} | {offset:.0} | {} |",
                            said.map_or("-".to_string(), |y| format!("{y:.0}")),
                            followed
                                .map_or("-".to_string(), |follow| format!("{:.0}", follow.row.y)),
                            if focused.is_empty() {
                                "nothing".to_string()
                            } else {
                                focused.join(", ")
                            }
                        ));
                        if let Some(said) = said
                            && (said - offset).abs() > 1.0
                        {
                            disagreed.push(format!(
                                "{at}, {step} {way}: `cursor.rs` answered {said:.0} and the card \
                                 stands at {offset:.0}"
                            ));
                        }
                    }
                    walks.push((with_focus, offsets));
                }
                // **The same walk with focus nowhere leaves the card in the same places**, which
                // is what says the focused walk had no second scroller in it.
                if let (Some((_, focused)), Some((_, nowhere))) = (
                    walks.iter().find(|(with_focus, _)| *with_focus),
                    walks.iter().find(|(with_focus, _)| !*with_focus),
                ) {
                    let differs: Vec<String> = focused
                        .iter()
                        .zip(nowhere)
                        .enumerate()
                        .filter(|(_, (focused, nowhere))| (*focused - *nowhere).abs() > 1.0)
                        .map(|(step, (focused, nowhere))| {
                            format!("step {step}: {focused:.0} with focus, {nowhere:.0} without")
                        })
                        .collect();
                    assert!(
                        differs.is_empty(),
                        "{cell}: focus on the cursor's own row changed where the card stands, so \
                         Snora's focus-into-view acted as well as `cursor.rs`: {differs:#?}"
                    );
                }
            }
        }
        if scrolled_somewhere {
            walked.push(name);
        } else {
            never_scrolled.push(name);
        }
    }

    println!(
        "RFC 085 §3 | the cell | key | cursor.rs answered | the row it measured | the card's \
         offset | focus |"
    );
    for row in &rows {
        println!("RFC 085 §3 {row}");
    }
    for row in &fitted {
        println!("RFC 085 §3 {row}");
    }
    for name in &never_scrolled {
        println!(
            "RFC 085 §3 {name} fits its room in every cell of the matrix, so §3's question could \
             not be put to it"
        );
    }
    // **The two cards the question was put to**, named rather than counted: the mechanism is one
    // call (`cursor::keep_in_view(CARD_ROW_BOX, CARD_SCROLL)`, `lib.rs`, run whenever the cursor
    // in a card has moved) and one shared row (`card::chosen_row`), so a card with a row cursor
    // and a card with a field answer for every card that has either. **The ref picker is the one
    // whose focus is on the moving row**, which is the only place Snora's rule could act.
    assert!(
        walked.contains(&"the palette") && walked.contains(&"the ref picker"),
        "the walk was made on the palette and on the ref picker; it was made on {walked:?}"
    );
    assert!(
        disagreed.is_empty(),
        "RFC 085 §3: the card is not where `cursor.rs`'s own message says it is, so something \
         besides it scrolled the card: {disagreed:#?}"
    );
    // **The walk has to have moved a card**, or every assertion above would hold of a list nobody
    // scrolled.
    assert!(
        rows.iter().any(|row| !row.contains("| 0 |")),
        "no walk moved any card, so nothing was measured"
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 085 §4 — what the absence of `snora::list` costs this window
// ---------------------------------------------------------------------------------------------

/// **What a reader had, when rows arrive under them** (RFC 085 §4, decision 5).
///
/// Snora 0.72 adds `snora::list`, a widget that keeps a selection as its rows change. stikk keeps
/// its selection in the program and draws rows itself, and this measures what that costs: for a
/// list whose rows change under a reader, **the cursor, the scroll offset and the focus, before
/// and after**.
///
/// **Three lists, each changed the way the app itself changes it.**
/// 1. **History, re-read** — the same key a reader presses after a seal (`view.refresh`, the
///    catalog's own *"Refresh (re-read from prikk)"*), answered with a block at the top of the
///    list, which is what a seal leaves behind.
/// 2. **Changes, re-read** — the same key, answered with one row fewer, which is what a save
///    leaves behind.
/// 3. **The palette** — a card list whose rows change as a reader types.
///
/// **Measured, not changed** (the handoff): if nothing a reader had is lost, `snora::list` is not
/// taken; if something is, it is reported and still nothing is changed here.
#[test]
fn rfc085_what_a_reader_had_when_rows_arrive_under_them() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let down = harness::named(iced::keyboard::key::Named::ArrowDown);
    let mut rows: Vec<String> = Vec::new();

    for (name, start, after) in [
        (
            "History, a block arriving at its top",
            stikk_app::ResponseKind::History(Ok(harness::history_view())),
            stikk_app::ResponseKind::History(Ok(history_view_one_block_longer())),
        ),
        (
            "Changes, a file saved out of its list",
            stikk_app::ResponseKind::Changes(Ok(stikk_core::ChangesRead {
                view: harness::changes_view(),
                history: stikk_core::RefHistory::Published,
            })),
            stikk_app::ResponseKind::Changes(Ok(stikk_core::ChangesRead {
                view: changes_view_one_row_shorter(),
                history: stikk_core::RefHistory::Published,
            })),
        ),
    ] {
        let (mut app, channel) = harness::loaded_for_test();
        match &start {
            stikk_app::ResponseKind::History(_) => app.open_history(),
            _ => app.open_changes(),
        }
        harness::answer(&mut app, &channel, start);
        let mut reader = harness::Reader::open(app, &settings, size);
        // **Down the list, so the cursor is not where a fresh read would put it** — a cursor at
        // the top cannot be seen to move.
        reader.key(down.clone());
        reader.key(down.clone());
        let before = state_of(&mut reader);
        // **The key a reader presses after a write** — the program re-reads, and the answer is a
        // list whose rows are not the ones that were drawn.
        reader.key(harness::character("r"));
        // **The request the key sent, not the first one waiting.** The fixture's own opening read
        // is still on the channel, and answering that one with this answer is a sequence the
        // program drops -- which is how the first run of this measurement reported a list that
        // never changed (`harness::answer_latest` says the same thing about the same mistake).
        let sent = harness::requests(&channel);
        assert!(
            !sent.is_empty(),
            "{name}: the refresh key sent a read for the program to answer"
        );
        harness::apply(reader.stikk_mut().app_mut_for_test(), &sent, after);
        reader.draw();
        let after = state_of(&mut reader);
        assert_ne!(
            rows_in(&before),
            rows_in(&after),
            "{name}: the list changed under the reader, which is what this measures"
        );
        if let (Some(before), Some(after)) = (offset_in(&before), offset_in(&after)) {
            assert!(
                (before - after).abs() < 1.0,
                "{name}: the screen stands where it stood -- {before:.0}, then {after:.0}"
            );
        }
        rows.push(format!("| {name} | before | {before} |"));
        rows.push(format!("| {name} | after | {after} |"));
    }

    // **A card list, changed as a reader types.**
    {
        let mut reader = harness::Reader::open(harness::on_palette(), &settings, size);
        reader.focus_on(crate::CARD_ROW);
        reader.key(down.clone());
        let before = state_of(&mut reader);
        reader.filter("se");
        let after = state_of(&mut reader);
        // **The row a reader stands on keeps focus while the list is filtered** -- the one thing
        // `snora::list` would keep for an application that let it, kept here by the id the view
        // gives the row.
        assert!(
            before.contains("card-row") && after.contains("card-row"),
            "the palette keeps focus on its row: {before} -> {after}"
        );
        rows.push(format!(
            "| the palette, filtered as a reader types | before | {before} |"
        ));
        rows.push(format!(
            "| the palette, filtered as a reader types | after | {after} |"
        ));
    }

    println!("RFC 085 §4 | the list | when | the program's state | focus | the card's offset |");
    for row in &rows {
        println!("RFC 085 §4 {row}");
    }
}

/// History's fixture with a newer block at the top of the list — what a seal leaves behind.
fn history_view_one_block_longer() -> stikk_core::HistoryView {
    let mut view = harness::history_view();
    let mut newer = view.blocks[0].clone();
    newer.block_id = "cccc777788889999".to_string();
    newer.ref_state_id = format!("{}-ref", newer.block_id);
    newer.update_seq += 1;
    newer.rollback_block = false;
    newer.required_attestations = 0;
    view.blocks.insert(0, newer);
    view
}

/// **The Changes fixture with the modified file gone** — what saving that file leaves behind.
///
/// The fixture's first entry is the one modified tracked file; saving it makes that file match the
/// baseline again, so the entry goes and the two counts move with it. The view stays one prikk
/// could have reported, which is what the screen draws its sentences from.
fn changes_view_one_row_shorter() -> stikk_core::ChangesView {
    let mut view = harness::changes_view();
    view.entries.remove(0);
    view.modified -= 1;
    view.unchanged += 1;
    view
}

/// How many rows a recorded state says the list held — the first field [`state_of`] writes.
fn rows_in(state: &str) -> &str {
    state.split('|').next().unwrap_or("").trim()
}

/// Where a recorded state says the screen stood, when something scrolled at all.
fn offset_in(state: &str) -> Option<f32> {
    state.rsplit('|').next()?.trim().parse().ok()
}

/// **The program's state, where focus is, and where the list stands** — the three things §4 asks
/// about, read from the live tree and the program itself.
fn state_of(reader: &mut harness::Reader) -> String {
    let survey = reader.survey();
    let focused: Vec<String> = survey
        .controls
        .iter()
        .filter(|control| control.focused)
        .map(|control| format!("{:?}", control.id))
        .collect();
    let offsets: Vec<String> = survey
        .scrollables
        .iter()
        .filter(|box_| box_.scrolls())
        .map(|box_| format!("{:.0}", box_.offset.y))
        .collect();
    // **How many rows the list holds**, so the record shows that the list did change under the
    // reader: the state line carries the cursor but not the length, and a measurement of what
    // survives a change has to show the change.
    let rows = match reader.stikk().app().focus() {
        stikk_app::Focus::History(view, _) => format!("{} blocks", view.blocks.len()),
        stikk_app::Focus::Changes(view, ..) => format!("{} entries", view.entries.len()),
        _ => "-".to_string(),
    };
    format!(
        "{rows} | {} | {} | {}",
        reader.stikk().state_line(),
        if focused.is_empty() {
            "focus nowhere".to_string()
        } else {
            focused.join(", ")
        },
        if offsets.is_empty() {
            "nothing scrolls".to_string()
        } else {
            offsets.join(", ")
        }
    )
}

// ---------------------------------------------------------------------------------------------
// RFC 085 §5 — the desktop's own contrast request, in the window
// ---------------------------------------------------------------------------------------------

/// **Orientation's own row says which preset is drawing and who decided it** (RFC 085 §5.6), for
/// each of the five answers rule 3 can give.
///
/// **Measured on the drawn tree**, not on the function: the row is one text, and what a reader
/// sees is what the view put in it.
///
/// **The fifth is RFC 092 decision 4's**: a desktop that asked for neither light nor dark decided
/// nothing, and the row says *because this desktop hasn't asked for light or dark* instead of
/// crediting it with a setting. **The run that fails it** is the row as it was: put
/// `Say::DrawingFollows` back for `Source::DesktopAskedForNeither` and this case fails on the one
/// capture RFC 087 A took of it -- a light window on a dark desktop, saying it followed that
/// desktop.
#[test]
fn rfc085_orientations_row_says_who_decided_and_what_the_desktop_asked_for() {
    use crate::theme::Desktop;
    use crate::words::Say;
    use stikk_state::config::Theme as Configured;

    let size = harness::logical(harness::WINDOW, 1.0);
    for (name, configured, desktop, preset, expected) in [
        (
            // **Renamed with RFC 092 §4**: this desktop answered *light*, and the case below it
            // is the one that asks for nothing. The old name said "asks for nothing" of a
            // desktop that had asked, which is the very confusion decision 4 is about -- and a
            // reader comparing the two lines of this record would have read the wrong one as the
            // new case.
            "nothing chosen, and a desktop that answered light",
            Configured::System,
            Desktop::light(),
            Preset::LightAaa,
            Say::DrawingFollows,
        ),
        (
            "nothing chosen, and a desktop that asks for more contrast",
            Configured::System,
            Desktop::light().with_more_contrast(),
            Preset::HcLight,
            Say::DrawingFollowsWithContrast,
        ),
        (
            "a preset chosen in stikk's own configuration",
            Configured::Dark,
            Desktop::light().with_more_contrast(),
            Preset::DarkAaa,
            Say::DrawingChosen,
        ),
        (
            "a level chosen in stikk's own configuration",
            Configured::HighContrast,
            Desktop::dark(),
            Preset::HcDark,
            Say::DrawingChosenLevel,
        ),
        // **The fifth answer, and the reason RFC 092 decision 4 exists.** With the portal
        // unreachable the window drew `light_aaa` and said it was *following this desktop's own
        // setting*, on a desktop that had asked for nothing and said nothing (RFC 087 A v5 §6.4).
        // `Desktop::no_preference()` is that answer: mundy's `NoPreference`, which is also what a
        // desktop reports when it cannot say or was never reached -- the three cannot be told
        // apart anywhere upstream, so one sentence has to be true of all three.
        (
            "nothing chosen, and a desktop that asked for neither",
            Configured::System,
            Desktop::no_preference(),
            Preset::LightAaa,
            Say::DrawingFollowsNothingAsked,
        ),
        // And a desktop that named no scheme but did ask for more contrast **has** asked for
        // something: the row names that, and does not say it asked for nothing.
        (
            "nothing chosen, and a desktop that asked only for more contrast",
            Configured::System,
            Desktop::no_preference().with_more_contrast(),
            Preset::HcLight,
            Say::DrawingFollowsWithContrast,
        ),
    ] {
        let settings = harness::configured(configured);
        let mut screen = Screen::open(harness::on_orientation(), &settings, size);
        screen.desktop_says(desktop);
        assert_eq!(
            screen.stikk().preset(),
            preset,
            "{name}: the preset rule 3 chose"
        );
        let row = Say::Drawing.fill(&[("preset", preset.name()), ("source", expected.template())]);
        let texts = texts_of(&screen);
        assert!(
            texts.iter().any(|text| text == &row),
            "{name}: Orientation draws {row:?}; it drew {texts:#?}"
        );
        println!("RFC 085 §5.6 {name}: {row}");
    }
}

/// **Rule 3's own floors, measured from the pixels of the window a desktop's contrast request
/// draws** (RFC 085 §5.8).
///
/// The thirty-row table is logic: it says `hc_light` is chosen. This says the window then drawn
/// **meets the floors from its own pixels** — which is the claim a reader who turned their whole
/// desktop to high contrast is making, and the one a table cannot make.
///
/// **Two subjects, because the floors differ.** Rule 3's content floor is 7 : 1 in every preset;
/// the floor that *rises* with the level is a label's — a text inside a control — from 4.5 : 1 to
/// 7 : 1 (`stikk_gui_design::label_floor`). Orientation draws no control at all, so it measures
/// the content floor; the seal's consent draws a Confirm that cannot be pressed yet, whose label
/// is held to 4.5 : 1 without the request and to **7 : 1 with it**.
///
/// **The run that fails it** is the same screen without the request, measured the same way: it
/// shows what the raise actually does to the pixels rather than asserting that it did something.
#[test]
fn rfc085_a_desktops_contrast_request_draws_a_window_that_meets_the_higher_floors() {
    use crate::theme::Desktop;
    use stikk_state::config::Theme as Configured;

    let window = harness::WINDOW;
    let size = harness::logical(window, 1.0);
    let settings = harness::configured(Configured::System);
    let mut measured = 0;
    let mut rows: Vec<String> = Vec::new();
    for (scene, fixture) in [
        ("Orientation", harness::on_orientation as fn() -> App),
        ("the seal's consent", harness::on_the_seal_consent),
    ] {
        for dark in [false, true] {
            let mut worst = [f32::INFINITY; 2];
            let mut label_floors = [0.0f32; 2];
            for (which, desktop) in [
                if dark {
                    Desktop::dark()
                } else {
                    Desktop::light()
                },
                if dark {
                    Desktop::dark().with_more_contrast()
                } else {
                    Desktop::light().with_more_contrast()
                },
            ]
            .into_iter()
            .enumerate()
            {
                let asked_for_more = desktop.more_contrast();
                let preset = Preset::of(asked_for_more, dark);
                let mut screen = Screen::open(fixture(), &settings, size);
                screen.desktop_says(desktop);
                assert_eq!(
                    screen.stikk().preset(),
                    preset,
                    "{scene}: the desktop's own answer chose the preset"
                );
                let picture = harness::picture(fixture, &settings, size, desktop, None);
                let survey = screen.survey();
                // **A card dims the page behind it** (rule 10's scrim), and a dimmed text is not
                // one a reader is meant to read, so it is held to no floor -- the same instrument
                // `every_text_meets_the_contrast_floor` uses, and for the same reason: which
                // texts fall under a card depends on the font, and asking the screen what it
                // drew without the card does not.
                let behind: Vec<(String, Rectangle)> = screen
                    .texts_drawn_with(crate::shell::Draws {
                        dialog: false,
                        ..crate::shell::Draws::shipped()
                    })
                    .into_iter()
                    .map(|text| (text.content, text.bounds))
                    .collect();
                let a_card_is_open = screen.stikk().app().top_card().is_some();
                label_floors[which] = floor_for(true, preset);
                for text in &survey.texts {
                    if text.content.trim().is_empty() || text.content.trim() == SNORAS_TICK {
                        continue;
                    }
                    let Some(area) = text.visible_bounds else {
                        continue;
                    };
                    if !covers(area, text.bounds) || picture.colours_in(area).len() <= 1 {
                        continue;
                    }
                    if a_card_is_open
                        && behind.iter().any(|(content, bounds)| {
                            content == &text.content && same_place(*bounds, text.bounds)
                        })
                    {
                        continue;
                    }
                    let floor = floor_in(text.bounds, &survey, preset);
                    let Some(ratio) = picture.contrast_in(area) else {
                        continue;
                    };
                    measured += 1;
                    assert!(
                        ratio >= floor,
                        "{scene} at {}: {:?} was drawn at {ratio:.2} : 1, below the {floor} : 1 \
                         this preset holds it to",
                        preset.name(),
                        text.content,
                    );
                    worst[which] = worst[which].min(ratio);
                }
            }
            rows.push(format!(
                "| {scene} | {} | {:.2} : 1, labels held to {} | {:.2} : 1, labels held to {} |",
                if dark { "dark" } else { "light" },
                worst[0],
                label_floors[0],
                worst[1],
                label_floors[1],
            ));
            // **The request never lowers anything.** It is a raise or it is nothing: a reader who
            // asked their desktop for more contrast must not be given less of it anywhere.
            assert!(
                worst[1] >= worst[0] - 0.01,
                "{scene}: the worst text fell from {:.2} : 1 to {:.2} : 1 when the desktop asked \
                 for more contrast",
                worst[0],
                worst[1]
            );
        }
    }
    println!("RFC 085 §5.8 | the drawing | scheme | without the request | with it |");
    for row in &rows {
        println!("RFC 085 §5.8 {row}");
    }
    println!(
        "RFC 085 §5.8: {measured} texts measured from the pixels, every one at or above the \
         floor its preset holds it to"
    );
    assert!(measured > 100, "{measured} texts were measured");
    // **The label floor did rise**, which is the one floor the level moves: a run in which it did
    // not would mean this measured the same thing twice.
    assert!(
        rows.iter()
            .any(|row| row.contains("labels held to 4.5") && row.contains("labels held to 7")),
        "the label floor rose from 4.5 : 1 to 7 : 1 with the request: {rows:#?}"
    );
}

/// **Snora's soft pair, measured against rule 3's own floor** (RFC 085 §5.7) — a measurement, and
/// nothing else: **the soft presets are not taken.**
///
/// Snora 0.69 added `Tokens::soft_light` and `soft_dark`, *"low glare, for readers whom brightness
/// or high contrast hurts"*, whose own promise is text at **AA, 4.5 : 1**, with body text held
/// **below 13 : 1** on purpose. Rule 3 asks 7 : 1 of every content text in this window. Those two
/// are not the same claim, and which of them a reader is better served by is not a question this
/// handoff answers — so this records what the soft pair would measure here, and decides nothing.
///
/// **Measured from the tokens**, because that is what a preset is: a choice of colours. What a
/// window drawn in them would measure from its pixels is a further question, and nobody has asked
/// it of a preset this app does not offer.
#[test]
fn rfc085_what_snoras_soft_pair_would_measure_against_rule_threes_floor() {
    let ratio = snora::design::contrast::contrast_ratio;
    let floor = stikk_gui_design::text_floor();
    let mut rows: Vec<String> = Vec::new();
    let mut below = 0;
    for (name, tokens) in [
        ("soft_light", snora::design::Tokens::soft_light()),
        ("soft_dark", snora::design::Tokens::soft_dark()),
    ] {
        let p = &tokens.palette;
        for (role, colour) in [
            ("text_primary", p.text_primary),
            ("text_secondary", p.text_secondary),
            ("text_muted", p.text_muted),
        ] {
            for (surface, where_) in [
                (p.background, "the page"),
                (p.surface, "a card"),
                (p.surface_raised, "a raised card"),
            ] {
                let measured = ratio(colour, surface);
                if measured < floor {
                    below += 1;
                }
                rows.push(format!(
                    "| {name} | {role} on {where_} | {measured:.2} : 1 | {} |",
                    if measured >= floor {
                        "at or above rule 3's 7 : 1"
                    } else {
                        "below rule 3's 7 : 1"
                    }
                ));
            }
        }
    }
    println!("RFC 085 §5.7 | the preset | the pair | measured | against rule 3 |");
    for row in &rows {
        println!("RFC 085 §5.7 {row}");
    }
    println!(
        "RFC 085 §5.7: {below} of {} pairs of Snora's soft presets are below rule 3's floor of \
         {floor} : 1. The soft pair is not taken; this is the figure the question would start from.",
        rows.len()
    );
    // **The measurement has to have measured something.** No assertion about the figures: this
    // app does not offer these presets, and a floor it holds its own drawings to is not a verdict
    // on a preset drawn by nobody.
    assert_eq!(
        rows.len(),
        18,
        "two presets, three text roles, three surfaces"
    );
}

/// **The scrolling area of the card on top, by the name the card gave it**
/// (`crate::CARD_SCROLL`): the screen behind a card can be longer than its window too, and from
/// Snora 0.77 the dialog holding the card has an area of its own at the frame's exact position, so
/// neither the first area found nor the first one inside the frame is this card's
/// (`writing::the_cards_scroll_area_is_named_not_guessed`).
///
/// **And only while it scrolls**, which is what every caller here is asking about: a card that
/// fits has nothing to offer a measurement of an offset.
fn the_cards_own_scrollable(survey: &harness::Survey) -> Option<harness::ScrollBox> {
    survey
        .scroll_area(crate::CARD_SCROLL)
        .filter(|box_| box_.scrolls())
        .cloned()
}

/// **The runs of colour along one row of a picture**, from `x0` to `x1`: each colour and how many
/// pixels in a row carried it.
fn runs_along(
    picture: &harness::Picture,
    y: u32,
    x0: u32,
    x1: u32,
) -> Vec<(snora::design::Color, usize)> {
    let mut runs: Vec<(snora::design::Color, usize)> = Vec::new();
    for x in x0..x1 {
        let Some(colour) = picture.at(x, y) else {
            continue;
        };
        match runs.last_mut() {
            Some((last, count)) if same_colour(*last, colour) => *count += 1,
            _ => runs.push((colour, 1)),
        }
    }
    runs
}

/// **Snora 0.69's shadow change, measured against the one card this app draws** (RFC 085 §2): the
/// card on the scrim stands apart **by its border**, and there is no shadow beside it to lose.
///
/// **What 0.69 changed, and what it did not.** From 0.69 the two high-contrast presets carry
/// `elevation.shadow_alpha` of 0, so `snora_style::container::card_raised` draws no shadow in them
/// (`snora-style-0.72.0/src/container.rs:110`, `raised_shadow`) and its border is the plain
/// `border` role rather than the role firmed against its own shadow. **stikk draws no raised
/// card.** Its one card is Snora's dialog, and `design::render` has always taken `card_raised`,
/// cleared its shadow and put the plain `border` role back
/// (`snora-0.72.0/src/design/render.rs:254-262`, the same five lines as `snora-0.65.0`'s
/// `:256-263`) — *border-defined, not shadow-defined*. So nothing of stikk's relied on a shadow,
/// at either version, and this is the measurement that says so rather than the reading of two
/// sources.
///
/// **Measured as runs of colour** on the row through the card's middle, from the window's edge to
/// the card's own frame: a shadow is a gradient, so it shows as a crowd of one-pixel runs beside
/// the card's edge, and its absence shows as one long flat run of the scrim. The border's own
/// contrast against that scrim is read from the same row.
///
/// **One correction this records.** `stikk-gui-design`'s `render` says it draws *"the one shadow
/// this app has"*; the dialog card has none, in this version or the pinned one before it. The
/// sentence is this handoff's finding, not a change: rule 10's own check is over the design
/// crate's token names (`the_design_crate_names_no_animation_or_extra_shadow_token`) and holds
/// either way.
#[test]
fn rfc085_the_card_on_the_scrim_stands_apart_by_its_border() {
    let mut findings: Vec<String> = Vec::new();
    let mut figures: Vec<String> = Vec::new();
    for preset in Preset::every() {
        let settings = harness::drawing(preset);
        let size = harness::logical(harness::WINDOW, 1.0);
        let at = preset.name();
        let tokens = stikk_gui_design::tokens(preset, harness::stikk_overrides());
        let mode = harness::desktop_of(preset);
        let picture = harness::picture(harness::on_the_seal_consent, &settings, size, mode, None);
        let screen = Screen::opened_knowing(harness::on_the_seal_consent(), &settings, size, mode);
        let frame = screen
            .survey()
            .card_frame
            .unwrap_or_else(|| panic!("{at}: the consent is a card, and a card has a frame"));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let row = frame.center_y().round() as u32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let to = (frame.x.round() as u32) + 2;
        let runs = runs_along(&picture, row, 0, to);
        let Some((scrim, _)) = runs.first().copied() else {
            findings.push(format!("{at}: nothing is drawn left of the card at all"));
            continue;
        };
        // **The flat scrim before the card's edge.** A shadow is a gradient, so it would break
        // this run into a crowd of one-pixel ones; its length is the measurement that there is
        // none.
        let flat = runs
            .iter()
            .take_while(|(colour, _)| same_colour(*colour, scrim))
            .map(|(_, count)| count)
            .sum::<usize>();
        if flat < 20 {
            findings.push(format!(
                "{at}: only {flat} px of flat scrim before the card's edge — something is \
                 graded beside it: {runs:?}"
            ));
        }
        // **What the card is: an edge and a fill.** The edge is the border role, one pixel wide;
        // the fill is `surface_raised`, which is the rest of the card.
        let after: Vec<(snora::design::Color, usize)> = runs
            .iter()
            .copied()
            .skip_while(|(colour, _)| same_colour(*colour, scrim))
            .collect();
        let ratio = snora::design::contrast::contrast_ratio;
        let Some((edge, _)) = after.first().copied() else {
            findings.push(format!(
                "{at}: the scrim runs right up to the card's frame with no edge drawn: {runs:?}"
            ));
            continue;
        };
        let Some((fill, fill_px)) = after.iter().copied().max_by_key(|(_, count)| *count) else {
            findings.push(format!("{at}: the card has an edge and no fill: {runs:?}"));
            continue;
        };
        // **The card is a different colour from the scrim**, which is what tells a reader there is
        // something above the screen at all. Nothing else here is held to a floor: rule 3's marks
        // are measured against the page and the card, never against the scrim, because *"the
        // scrim doing its job"* is not a mark anyone is meant to read
        // (`marks_below_their_floor`).
        if same_colour(fill, scrim) {
            findings.push(format!(
                "{at}: the card's own fill is the colour of the scrim beside it, so the card is \
                 not told apart from the screen at all"
            ));
        }
        if !same_colour(edge, tokens.palette.border) {
            figures.push(format!(
                "{at}: the pixel at the card's edge is {edge:?}, and the preset's `border` role \
                 is {:?} — the edge drawn there is not the role alone",
                tokens.palette.border
            ));
        }
        figures.push(format!(
            "{at}: the card's edge measures {:.2} : 1 against the scrim and its fill {:.2} : 1 \
             ({fill_px} px of fill on this row); the mark floor for a line is {} : 1",
            ratio(edge, scrim),
            ratio(fill, scrim),
            stikk_gui_design::mark_floor(preset.is_high_contrast())
        ));
        println!(
            "RFC 085 §2: {at}: {flat} px of flat scrim up to the card's edge; edge {:.2} : 1 and \
             fill {:.2} : 1 against it; the runs into the card are {:?}",
            ratio(edge, scrim),
            ratio(fill, scrim),
            after.iter().map(|(_, count)| *count).collect::<Vec<_>>()
        );
    }
    for figure in &figures {
        println!("RFC 085 §2 FIGURE: {figure}");
    }
    assert!(
        findings.is_empty(),
        "the card on the scrim, at Snora 0.72: {findings:#?}"
    );
}

/// **Snora 0.70's focus-by-id, measured on a card whose rows refresh** (RFC 085 §2): a control
/// with a stable id keeps focus while the list beside it is replaced.
///
/// **Why this is a rule and not a detail.** iced keeps a widget's state **by its position in the
/// tree** (`snora-0.72.0/tests/focus_after_removal.rs`, the characterisation Snora's RFC-120 kept:
/// *"in 6 of 12 removals focus went nowhere, and in the other 6 it landed on a control the user
/// never reached"*). From 0.70 a control that carries an id is found by its id instead, so rows
/// arriving or leaving around it do not take focus off it. Every control this app draws carries
/// one (`crate::CARD_EXIT`, `crate::CARD_ROW`, `crate::CARD_FILTER`, …), and this is the
/// measurement that the promise reaches them.
///
/// **The palette is the card whose rows really refresh**: a letter typed into its field filters
/// the catalog, and the list under the field is built again from what is left — a refresh a reader
/// performs, through the program's own message, not a fixture's rearrangement.
#[test]
fn rfc085_a_cards_control_keeps_focus_while_its_rows_refresh() {
    for preset in [Preset::LightAaa, Preset::HcDark] {
        let settings = harness::drawing(preset);
        let size = harness::logical(harness::WINDOW, 1.0);
        let at = preset.name();
        let mut reader = harness::Reader::open(harness::on_orientation(), &settings, size);
        reader.desktop_says(harness::desktop_of(preset));
        reader.press(stikk_core::Key::Palette);

        // **The way out is a button in the card**, and it is what focus is put on here: the
        // handoff asks for a button, and the field and the row are measured by the second case.
        reader.focus_on(crate::CARD_EXIT);
        // **The palette's own rows, in the card's own scroll area** (RFC 087 §3): the tallest
        // area in the drawing is not necessarily this card's, and from Snora 0.77 the dialog
        // holding the card has one of its own.
        let rows_of = |survey: &harness::Survey| -> f32 {
            survey
                .scroll_area(crate::CARD_SCROLL)
                .map_or(0.0, |box_| box_.content.height)
        };
        let rows_before = rows_of(&reader.survey());

        reader.filter("se");
        let after = reader.survey();
        let rows_after = rows_of(&after);
        assert!(
            (rows_before - rows_after).abs() > 1.0,
            "{at}: the filter did not change the palette's rows at all ({rows_before} px of \
             content before, {rows_after} after), so nothing refreshed around the focused control"
        );

        let focused: Vec<String> = after
            .controls
            .iter()
            .filter(|control| control.focused)
            .map(|control| format!("{:?}", control.id))
            .collect();
        assert!(
            focused
                == vec![format!(
                    "{:?}",
                    Some(iced::widget::Id::from(crate::CARD_EXIT))
                )],
            "{at}: the way out lost focus when the rows refreshed: {focused:?} of {:?}",
            after.control_ids()
        );
        println!(
            "RFC 085 §2: {at}: the palette's rows went from {rows_before} px to {rows_after} px of \
             content, and `{}` kept focus",
            crate::CARD_EXIT
        );
    }
}

/// **The same, with focus on the row the reader is standing on** (RFC 085 §2) — the control whose
/// *contents* the refresh replaces, not only its neighbours.
///
/// `crate::CARD_ROW` is one id for whichever row is selected (`lib.rs`: *"One id, because one row
/// is selected at a time"*), so after a filter it names a different action on a different line. It
/// is the hardest case for focus by id and the one a reader meets: they are standing on a row and
/// they type.
#[test]
fn rfc085_the_row_a_reader_stands_on_keeps_focus_while_the_list_is_filtered() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut reader = harness::Reader::open(harness::on_orientation(), &settings, size);
    reader.press(stikk_core::Key::Palette);
    reader.focus_on(crate::CARD_ROW);
    let before = reader.survey();
    let row_before = before
        .named(crate::CARD_ROW)
        .map(|control| control.bounds)
        .unwrap_or_else(|| panic!("the palette draws its selected row"));

    reader.filter("se");
    let after = reader.survey();
    let row_after = after
        .named(crate::CARD_ROW)
        .unwrap_or_else(|| panic!("the filtered palette still draws a selected row"));
    assert!(
        row_after.focused,
        "the selected row lost focus when the list was filtered: {:?} of {:?}",
        after
            .controls
            .iter()
            .filter(|control| control.focused)
            .map(|control| format!("{:?}", control.id))
            .collect::<Vec<_>>(),
        after.control_ids()
    );
    println!(
        "RFC 085 §2: the palette's selected row was at {row_before:?} and is at {:?} after the \
         filter, and it has focus",
        row_after.bounds
    );
}

/// **The run that fails focus by id** (RFC 085 §2): the same refresh, with the control's id made
/// fresh in `view` — focus lands on a row the reader never reached.
///
/// **What this measures, and why it is built here rather than in a view.** Snora 0.70 keeps focus
/// on a control **by its id**, and *"ids made in `view` count as none"*. Every control in
/// `stikk-gui` carries a `&'static str` id, so no view of this app can be made to fail — the
/// failing run has to build its own controls, and it does: three rows and a target, drawn with
/// `snora::control` exactly as `stikk-gui-design` draws one, laid out in the runtime's own
/// `UserInterface` (the method [`harness::on_focused`] records as Snora's).
///
/// **Three kinds of id, one method.** Focus is put on the target with `focus_next`, the same
/// number of presses in each, so the three runs differ in nothing but the id:
///
/// | the target's id | after two more rows arrive above it |
/// |---|---|
/// | `Id::from("target")`, a `&'static str` — what every control of this app has | focus is on the target |
/// | `Id::from(String::from("target"))`, *"made in `view`"* | focus is on the target |
/// | `Id::unique()`, made fresh on every build | focus is on a row |
///
/// **The middle row is this handoff's correction.** §2 asks for the failing run to be *"the
/// control's id made in `view` from a `String`"*, and that run does **not** fail: iced's `Id` holds
/// `Custom(Cow<'static, str>)` and compares by its text (`iced_core-0.14.0/src/widget/id.rs`), so
/// an owned `String` with the same text **is** the same id as the static one. What counts as none
/// is an id that is a different value on every build, which is `Id::unique()` — and that is the
/// run that fails, measured here beside the two that do not.
#[test]
fn rfc085_an_id_made_fresh_on_every_build_loses_focus_when_rows_arrive() {
    use iced::advanced::widget::{Id, Operation, operation};
    use iced_runtime::user_interface::{self, UserInterface};

    /// How the target control's id is made.
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Static,
        Owned,
        Fresh,
    }

    /// Rows, then the target — each a control, so each is a focus stop — **drawn through the page
    /// this app draws through**.
    ///
    /// `snora::design::render` is what keeps focus: Snora's own two suites are a pair, the raw one
    /// recording what iced does by itself (`focus_after_removal.rs`) and the corrected one running
    /// *"through the engine's page (`snora::render`, so with its `Inert` tracker and its keyed
    /// toast stack)"* (`focus_follows_removal.rs`). Measured here first without it, all three ids
    /// lost focus to the row that took the target's place — so a rig without the page measures
    /// iced and says nothing about Snora's promise or about this app, which never draws without
    /// it (`stikk_gui_design::render`).
    fn view(
        rows: usize,
        kind: Kind,
        tokens: &stikk_gui_design::Tokens,
    ) -> iced::Element<'static, (), iced::Theme, iced::Renderer> {
        let mut column = iced::widget::Column::new();
        for row in 0..rows {
            column = column.push(iced::Element::from(
                snora::control(
                    iced::widget::text(format!("row {row}")),
                    stikk_gui_design::direction(),
                )
                .on_press(()),
            ));
        }
        let target = snora::control(iced::widget::text("target"), stikk_gui_design::direction())
            .on_press(());
        let target = match kind {
            Kind::Static => target.id(Id::from("target")),
            Kind::Owned => target.id(Id::from(String::from("target"))),
            // **No id a caller can name**, which is what "made in `view`" comes to: a value made
            // on this build and on no other.
            Kind::Fresh => target.id(Id::unique()),
        };
        let content = column.push(iced::Element::from(target));
        stikk_gui_design::render(snora::AppLayout::new(content.into()), tokens)
    }

    /// Everything the tree holds: the focus stops in order, and the texts, so a focused control
    /// can be named by what is drawn inside it.
    #[derive(Default)]
    struct Read {
        controls: Vec<(Rectangle, bool)>,
        texts: Vec<(Rectangle, String)>,
    }

    impl Operation for Read {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn focusable(
            &mut self,
            _id: Option<&Id>,
            bounds: Rectangle,
            state: &mut dyn iced::advanced::widget::operation::Focusable,
        ) {
            self.controls.push((bounds, state.is_focused()));
        }

        fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
            self.texts.push((bounds, text.to_string()));
        }
    }

    let _one_at_a_time = harness::rendering_for_a_specimen();
    let built = iced::futures::executor::block_on(
        <iced::Renderer as iced::advanced::renderer::Headless>::new(
            stikk_gui_design::interface_font(),
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ),
    );
    let Some(mut renderer) = built else {
        panic!("a tiny-skia renderer needs no GPU, and this one was not built")
    };
    let theme = stikk_gui_design::theme(Preset::LightAaa, harness::stikk_overrides());
    let theme_tokens = stikk_gui_design::tokens(Preset::LightAaa, harness::stikk_overrides());
    let size = harness::logical(harness::WINDOW, 1.0);

    /// Run an operation to completion, as the window loop runs one.
    fn run<T: 'static>(
        ui: &mut UserInterface<'_, (), iced::Theme, iced::Renderer>,
        renderer: &iced::Renderer,
        operation: impl Operation<T> + 'static,
    ) -> Option<T> {
        let mut current: Box<dyn Operation<T>> = Box::new(operation);
        loop {
            ui.operate(renderer, &mut operation::black_box(current.as_mut()));
            match current.finish() {
                operation::Outcome::None => return None,
                operation::Outcome::Some(value) => return Some(value),
                operation::Outcome::Chain(next) => current = next,
            }
        }
    }

    let mut answers = Vec::new();
    for (name, kind) in [
        ("a &'static str", Kind::Static),
        ("a String made in view", Kind::Owned),
        ("Id::unique(), fresh on every build", Kind::Fresh),
    ] {
        // **One row above the target.** Focus is walked with Tab until it is on the target, by
        // the text drawn inside it — the same method in every kind, and the only one open to an
        // id no caller can name.
        let mut ui = UserInterface::build(
            view(1, kind, &theme_tokens),
            size,
            user_interface::Cache::default(),
            &mut renderer,
        );
        let named = |read: &Read| -> Option<String> {
            let (bounds, _) = *read.controls.iter().find(|(_, focused)| *focused)?;
            read.texts
                .iter()
                .find(|(at, _)| covers(bounds, *at))
                .map(|(_, text)| text.clone())
        };
        let mut before = Read::default();
        for _ in 0..12 {
            run::<()>(&mut ui, &renderer, operation::focusable::focus_next());
            before = Read::default();
            ui.operate(&renderer, &mut operation::black_box(&mut before));
            if named(&before).as_deref() == Some("target") {
                break;
            }
        }
        assert!(
            named(&before).as_deref() == Some("target"),
            "{name}: focus did not reach the target at all, and stopped on {:?}",
            named(&before)
        );

        // **The rows refresh**: two more arrive above the target, and the tree is built again
        // from the cache the focused one is in — the window's own order.
        let cache = ui.into_cache();
        let mut ui = UserInterface::build(view(3, kind, &theme_tokens), size, cache, &mut renderer);
        // A draw, as the window draws before anything reads focus again.
        ui.draw(
            &mut renderer,
            &theme,
            &iced::advanced::renderer::Style {
                text_color: iced::theme::Base::base(&theme).text_color,
            },
            iced::advanced::mouse::Cursor::Unavailable,
        );
        let mut after = Read::default();
        ui.operate(&renderer, &mut operation::black_box(&mut after));
        let landed = named(&after);
        println!("RFC 085 §2: an id that is {name}: focus is on {landed:?} after two rows arrive");
        answers.push((name, kind, landed));
        drop(ui.into_cache());
    }

    for (name, kind, landed) in answers {
        match kind {
            Kind::Static | Kind::Owned => assert!(
                landed.as_deref() == Some("target"),
                "{name}: a control with an id keeps focus when rows arrive around it, and this \
                 one is on {landed:?}"
            ),
            // **The run that fails it.** If this ever lands on the target, the measurement above
            // is no longer measuring focus by id: the engine would be keeping focus some other
            // way, and the two tests beside this one would pass for a reason they do not name.
            Kind::Fresh => assert!(
                landed.as_deref() != Some("target"),
                "{name}: focus stayed on a control whose id is a different value on every build, \
                 so nothing here depends on the id at all"
            ),
        }
    }
}

/// **Snora 0.71's form-control labels, measured at the smallest size in the matrix** (RFC 085 §2):
/// the consent's label is drawn whole, inside its own control, and the control inside the card.
///
/// **What 0.71 changed.** A form control's label is now `text(label).wrapping(WordOrGlyph)`
/// (`snora-widgets-0.72.0/src/form.rs:230`) where 0.65 took iced's default, `Word`
/// (`snora-widgets-0.65.0/src/form.rs:214`). The difference is one word longer than the line it is
/// on: `Word` lets it run past the edge, `WordOrGlyph` breaks it. **This app's one form-control
/// label is the catalog's own consent wording**, whose longest word is shorter than the room at
/// both sizes, so nothing of it moved — and that is measured here rather than assumed: the label's
/// own box, the room it has, and its longest word's width, in both of the matrix's sizes and in
/// every preset.
#[test]
fn rfc085_the_consents_label_is_drawn_inside_its_own_control() {
    let mut findings: Vec<String> = Vec::new();
    let wanted = stikk_core::actions::by_id("seal.consent")
        .map(|action| action.name.to_string())
        .unwrap_or_default();
    assert!(
        !wanted.is_empty(),
        "the catalog names the consent, and its name is the label"
    );
    for preset in Preset::every() {
        for window in [harness::WINDOW, harness::SMALL] {
            let settings = harness::drawing(preset);
            let size = harness::logical(window, 1.0);
            let at = format!("{} at {}x{}", preset.name(), size.width, size.height);
            let mode = harness::desktop_of(preset);
            let screen =
                Screen::opened_knowing(harness::on_the_seal_consent(), &settings, size, mode);
            let survey = screen.survey();
            let control = survey
                .named(crate::CARD_CONSENT)
                .unwrap_or_else(|| panic!("{at}: the consent draws its checkbox"))
                .bounds;
            let frame = survey
                .card_frame
                .unwrap_or_else(|| panic!("{at}: the consent is a card"));
            let drawn: Vec<&TextBox> = survey
                .texts
                .iter()
                .filter(|text| text.content == wanted)
                .collect();
            match drawn.as_slice() {
                [] => findings.push(format!(
                    "{at}: the consent's label is not drawn at all; the card's texts are {:?}",
                    survey.texts.iter().map(|t| &t.content).collect::<Vec<_>>()
                )),
                [label] => {
                    if !covers(control, label.bounds) {
                        findings.push(format!(
                            "{at}: the label {:?} is not inside its own control {control:?}",
                            label.bounds
                        ));
                    }
                    if !covers(frame, control) {
                        findings.push(format!(
                            "{at}: the control {control:?} is not inside the card {frame:?}"
                        ));
                    }
                    if label
                        .visible_bounds
                        .is_none_or(|seen| !covers(seen, label.bounds))
                    {
                        findings.push(format!(
                            "{at}: part of the label is off screen: {:?} of {:?}",
                            label.visible_bounds, label.bounds
                        ));
                    }
                    println!(
                        "RFC 085 §2: {at}: the label is {}x{} in a control {}x{} inside a card {} \
                         wide, on one line",
                        label.bounds.width,
                        label.bounds.height,
                        control.width,
                        control.height,
                        frame.width
                    );
                }
                many => findings.push(format!(
                    "{at}: the label is drawn {} times, which is not one line: {:?}",
                    many.len(),
                    many.iter().map(|text| text.bounds).collect::<Vec<_>>()
                )),
            }
        }
    }
    assert!(
        findings.is_empty(),
        "the consent's label at Snora 0.72: {findings:#?}"
    );
}
