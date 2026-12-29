//! The one catalog's own tests (design `TU-05`/`TU-06`/`TU-07`, `FR-125`; RFC 061 decision 1).
//!
//! **The availability tests are RFC 007's, moved, not rewritten** (RFC 061 Handoff A §1.1): the words
//! a disabled entry gives do not change because the list it lives in did.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use stikk_model::{Readiness, RoleReadiness, Tier};

use super::*;

fn readiness(author: bool, maintainer: bool, read_only: bool) -> Readiness {
    Readiness {
        author: if author {
            RoleReadiness::Unknown
        } else {
            RoleReadiness::NotReady
        },
        maintainer: if maintainer {
            RoleReadiness::Unknown
        } else {
            RoleReadiness::NotReady
        },
        read_only,
        author_retired: false,
    }
}

/// **A repository that can seal still cannot commit once its author key is retired** (RFC 090
/// decision 2, §2.5).
///
/// This is the case RFC 090 F3 measured: both keys `usable`, so `Capability::derive` makes the
/// session a **Maintainer** -- and a Maintainer may author. Every author-signed entry in the one
/// catalog is withheld anyway, because the catalog asks `capability_gate`, which asks the author
/// role itself.
#[test]
fn a_retired_author_key_withholds_the_authors_writes_from_a_maintainer_session() {
    let both_ready = readiness(true, true, false);
    let retired = Readiness {
        author_retired: true,
        ..both_ready
    };
    assert_eq!(
        stikk_model::Capability::derive(retired),
        stikk_model::Capability::Maintainer,
        "the measured case: the capability is unchanged by the retirement"
    );

    let commit = all()
        .into_iter()
        .find(|action| action.id == "op.commit")
        .expect("the catalog lists op.commit");
    // The run that fails the check: with the same readiness and nothing retired, it is offered.
    assert!(commit.available_to(both_ready));
    assert!(!commit.available_to(retired));
    let reason = commit.unmet_reason(retired).expect("a reason is given");
    assert!(reason.contains("retired the author key"), "{reason}");
    // **No key id, and no seed path**: this text is rendered as prose, and the sentence that names
    // the id is the signing line's (RFC 090 Handoff A §2.4).
    assert!(!reason.contains("ed25519-"), "{reason}");
    assert!(!reason.contains(".seed"), "{reason}");

    // Everything the maintainer signs is still offered: a retirement is the author's, not a
    // read-only session.
    let seal = all()
        .into_iter()
        .find(|action| action.id == "op.seal")
        .expect("the catalog lists op.seal");
    assert!(seal.available_to(retired), "the seal is the maintainer's");
}

#[test]
fn the_catalog_names_every_action_it_lists() {
    let all = all();
    assert!(all.iter().any(|a| a.id == "view.history"));
    assert!(all.iter().any(|a| a.id == "view.glossary"));
    assert!(all.iter().any(|a| a.id == "op.commit"));
    for action in all {
        assert!(!action.name.is_empty(), "{}", action.id);
        // A kebab-case, dotted id (RFC 002 rule 1), so a test or a key map can name it.
        assert!(
            action
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '.' || c == '-'),
            "{} is not a kebab-case id",
            action.id
        );
        assert!(!action.operation.is_empty(), "{}", action.id);
        assert!(!action.applies.is_empty(), "{} applies nowhere", action.id);
    }
}

/// **No two actions share a key, ignoring case** (RFC 061 decision 2) — which is what makes Caps
/// Lock harmless.
#[test]
fn no_two_actions_share_a_key_ignoring_case() {
    let mut seen: Vec<(String, &str)> = Vec::new();
    for action in all() {
        let Some(key) = action.key else { continue };
        let folded = match key {
            Key::Letter(c) => c.to_ascii_lowercase().to_string(),
            other => format!("{other:?}"),
        };
        if let Some((_, first)) = seen.iter().find(|(k, _)| *k == folded) {
            panic!("{folded:?} is bound by both {first} and {}", action.id);
        }
        seen.push((folded, action.id));
    }
    assert!(seen.len() > 15, "only {} keys are bound", seen.len());
}

/// **Every letter the catalog binds is lower case**, so `by_letter`'s fold always finds it.
#[test]
fn every_bound_letter_is_lower_case() {
    for action in all() {
        if let Some(Key::Letter(c)) = action.key {
            assert!(
                c.is_ascii_lowercase(),
                "{} binds {c:?}, which the fold could not match",
                action.id
            );
        }
    }
}

/// **A letter finds its action in either case** (decision 2's whole point).
#[test]
fn a_letter_finds_the_same_action_in_either_case() {
    for action in all() {
        let Some(Key::Letter(c)) = action.key else {
            continue;
        };
        let lower = by_letter(c).expect("the letter is bound");
        let upper = by_letter(c.to_ascii_uppercase()).expect("and so is its upper case");
        assert_eq!(lower.id, action.id);
        assert_eq!(upper.id, action.id, "Caps Lock changed {c:?}'s meaning");
    }
}

/// **The key line's entries are the ones with a hint and a key**, and every one of them ranks.
#[test]
fn every_key_line_entry_has_a_key_and_a_rank() {
    for action in all() {
        if action.hint.is_some() {
            assert!(action.key.is_some(), "{} hints with no key", action.id);
            assert!(action.rank > 0, "{} hints with no rank", action.id);
            assert!(
                !action.applies_to(Where::Card),
                "{} is a card's own key, which the key line never shows",
                action.id
            );
        }
        if action.rank > 0 {
            assert!(action.hint.is_some(), "{} ranks with no hint", action.id);
        }
    }
}

/// **`? help` and `q back` are never dropped** (decision 5), which is rank 255.
#[test]
fn help_and_back_never_drop() {
    for id in ["view.glossary", "app.back"] {
        assert_eq!(by_id(id).expect(id).rank, 255, "{id}");
    }
    // And `Enter actions` drops last of the rest.
    let first = by_id("row.actions").expect("row.actions");
    assert_eq!(first.rank, 254);
    for action in all() {
        if !["view.glossary", "app.back", "row.actions"].contains(&action.id) {
            assert!(
                action.rank < first.rank,
                "{} outranks `Enter actions`",
                action.id
            );
        }
    }
}

/// **A row's actions, in the order a reader meets them** (decision 3).
#[test]
fn each_row_kind_offers_what_rfc_061_lists() {
    let ids = |kind: RowKind| -> Vec<&'static str> {
        applying_to(Where::Row(kind))
            .into_iter()
            .map(|action| action.id)
            .collect()
    };
    assert_eq!(
        ids(RowKind::Ref),
        vec![
            "ref.open-history",
            "ref.switch",
            "ref.merge-plan",
            "ref.branch",
            "ref.tag",
            "ref.close",
            "ref.export",
            "block.mark",
        ]
    );
    assert_eq!(
        ids(RowKind::Block),
        vec![
            "block.open",
            "block.mark",
            "op.compare",
            "block.undo",
            "block.tag"
        ]
    );
    assert_eq!(ids(RowKind::File), vec!["file.save", "file.save-all"]);
    // **A block's patch row opens the patch**, which is what Enter did there before.
    assert_eq!(ids(RowKind::BlockPatch), vec!["patch.open"]);
    assert_eq!(ids(RowKind::QueuedPatch), vec!["patch.open"]);
    assert_eq!(ids(RowKind::TrustKey), vec!["trust.remove"]);
    // **Changes has no selectable row** (decision 3): what `d` compares is the whole worktree, so
    // Enter there answers with the screen's own actions.
    let changes: Vec<&str> = applying_to(Where::Screen(ScreenKind::Changes))
        .into_iter()
        .map(|action| action.id)
        .collect();
    assert_eq!(
        changes,
        vec!["op.commit", "op.compare", "changes.untracked"]
    );
}

#[test]
fn a_viewer_may_run_every_tier_one_action() {
    let viewer = readiness(false, false, false);
    for action in all().iter().filter(|a| a.tier() == Tier::One) {
        assert!(action.available_to(viewer), "{}", action.id);
    }
}

#[test]
fn commit_is_visible_but_disabled_for_a_viewer_and_enabled_for_author() {
    // RFC 014 §6: the first mutating command in the registry. Tier::Two ⟺ AUTHOR, the same ladder
    // `capability_gate` enforces.
    let commit = by_id("op.commit").expect("commit is in the catalog");
    assert!(!commit.available_to(readiness(false, false, false)));
    assert!(commit.available_to(readiness(true, false, false)));
    assert!(commit.available_to(readiness(true, true, false)));
    assert_eq!(
        commit
            .unmet_reason(readiness(false, false, false))
            .as_deref(),
        Some("commit needs AUTHOR signing readiness")
    );
    assert!(commit.unmet_reason(readiness(true, false, false)).is_none());
}

#[test]
fn read_only_disables_commit_even_with_author_keys_present() {
    // RFC 014 §6's whole point: the palette must agree with `confirm`, which read-only refuses
    // regardless of capability (NFR-S01) — a bare-`Capability` check could never see this.
    let commit = by_id("op.commit").expect("commit is in the catalog");
    assert!(!commit.available_to(readiness(true, false, true)));
    assert!(
        commit
            .unmet_reason(readiness(true, false, true))
            .as_deref()
            .is_some_and(|r| r.contains("read-only"))
    );
}

#[test]
fn the_capability_gate_disables_below_the_minimum() {
    // A synthetic tier-three (Maintainer-equivalent) command is visible-but-disabled for a Viewer
    // (FR-104), enabled for a Maintainer — the mechanism a future publication command registers behind.
    let seal = Action {
        id: "work.seal",
        name: "Seal…",
        hint: None,
        key: None,
        applies: &[Where::Everywhere],
        operation: "seal",
        category: Some(stikk_model::RequestCategory::Publication),
        needs_focused_ref: false,
        by_name: true,
        rank: 0,
    };
    assert!(!seal.available_to(readiness(false, false, false)));
    assert!(!seal.available_to(readiness(true, false, false)));
    assert!(seal.available_to(readiness(true, true, false)));
    // The disabled entry carries a reason (FR-104), and is None once available.
    assert_eq!(
        seal.unmet_reason(readiness(false, false, false)).as_deref(),
        Some("seal needs MAINTAINER signing readiness")
    );
    assert!(seal.unmet_reason(readiness(true, true, false)).is_none());
}

#[test]
fn matching_filters_by_name_and_keeps_order() {
    let hits = matching("Open History");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "view.history");
    // **An empty filter returns every action a reader can choose** (`FR-125`), which is what makes
    // the palette the catalog it is meant to be — all but a card's own key, and all but the three
    // that *are* keys (RFC 082 Handoff B §2, [`Action::by_name`]).
    let withheld = all()
        .iter()
        .filter(|action| action.applies_to(Where::Card) || !action.by_name)
        .count();
    assert_eq!(matching("").len(), all().len() - withheld);
    assert!(
        matching("").len() > 30,
        "the palette lists {} entries",
        matching("").len()
    );
    // A no-match filter returns nothing (but never errors).
    assert!(matching("zzzzz").is_empty());
}

/// **What a Changes row is offered, in the RFC's own order** (decision 3): the screen's own actions
/// before the one it shares with every screen, so `commit` is not what Enter, Enter would run.
#[test]
fn a_changes_row_reads_compare_untracked_commit() {
    let ids: Vec<&str> = here(None, Some(ScreenKind::Changes))
        .into_iter()
        .map(|action| action.id)
        .collect();
    assert_eq!(
        ids.get(..3),
        Some(&["op.compare", "changes.untracked", "op.commit"][..])
    );
    // Then what can be done anywhere, since no row is selected.
    assert!(ids.contains(&"ref.pick"), "{ids:?}");
}

/// **A screen with no row and no actions of its own answers with what applies everywhere**, less the
/// ways of moving around - never with an empty list.
#[test]
fn orientation_answers_with_the_actions_that_apply_everywhere() {
    let list = here(None, Some(ScreenKind::Orientation));
    assert!(list.len() > 8, "only {} entries", list.len());
    // **Its own first**: `Enter` on the root opened History before RFC 061, so Enter, Enter does.
    assert_eq!(list.first().map(|action| action.id), Some("view.history"));
    for action in &list {
        assert!(!action.is_navigation(), "{} is a way of moving", action.id);
    }
    for id in [
        "row.actions",
        "row.open",
        "app.back",
        "app.move",
        "app.quit",
    ] {
        assert!(
            !list.iter().any(|action| action.id == id),
            "{id} is in the list"
        );
    }
}

/// **A row's list is about the row**: with a row selected, the actions that apply everywhere are
/// left out, so the list does not bury five row actions under fifteen global ones.
#[test]
fn a_rows_list_leaves_out_what_applies_everywhere() {
    let list = here(Some(RowKind::Block), Some(ScreenKind::History));
    let ids: Vec<&str> = list.iter().map(|action| action.id).collect();
    assert_eq!(
        ids,
        vec![
            "block.open",
            "block.mark",
            "op.compare",
            "block.undo",
            "block.tag"
        ]
    );
}

/// **Every row kind's first entry is the one the right arrow runs** (decision 3).
#[test]
fn the_first_entry_of_each_row_kind_is_its_open_action() {
    for (kind, first) in [
        (RowKind::Ref, "ref.open-history"),
        (RowKind::Block, "block.open"),
        (RowKind::BlockPatch, "patch.open"),
        (RowKind::QueuedPatch, "patch.open"),
        (RowKind::TrustKey, "trust.remove"),
        (RowKind::File, "file.save"),
    ] {
        let list = here(Some(kind), None);
        assert_eq!(
            list.first().map(|action| action.id),
            Some(first),
            "{kind:?}"
        );
    }
}

/// **Every entry of every list is an action the catalog holds**, and no list is ever empty.
#[test]
fn every_list_holds_catalog_entries_only() {
    let kinds = [
        RowKind::Ref,
        RowKind::Block,
        RowKind::File,
        RowKind::BlockPatch,
        RowKind::QueuedPatch,
        RowKind::TrustKey,
    ];
    let screens = [
        ScreenKind::Orientation,
        ScreenKind::History,
        ScreenKind::BlockDetail,
        ScreenKind::Changes,
        ScreenKind::Queue,
        ScreenKind::PatchDetail,
        ScreenKind::Compare,
        ScreenKind::Verify,
        ScreenKind::Trust,
        ScreenKind::MergePlan,
        ScreenKind::Bundle,
    ];
    for screen in screens {
        for row in kinds.map(Some).into_iter().chain([None]) {
            let list = here(row, Some(screen));
            assert!(!list.is_empty(), "{row:?} on {screen:?} offers nothing");
            for action in list {
                assert!(by_id(action.id).is_some(), "{}", action.id);
            }
        }
    }
}

/// **An entry is withheld from the palette only because choosing it by name could not carry it
/// out** (RFC 082 Handoff B §2, [`Action::by_name`]; review v1 §2.2).
///
/// Both ways round, so neither half can drift:
/// - an entry a reader cannot choose by name is one whose **key** is the whole entry: the three
///   that are two keys each, where the name cannot say which way (`Key::Move`, `Key::Page`,
///   `Key::Ends`), and `Key::Zone`, which another program answers before stikk is asked. Nothing
///   else may be hidden from the palette, because everything else is something stikk does and the
///   palette is where an action is found by name;
/// - and each of the three in the shared table **is** withheld from [`matching`], so a new entry
///   bound to one of them cannot quietly become a palette row that does nothing when it is chosen.
///   `window.zones` is the desktop's own table, which [`matching`] never reads; the window's side
///   of it is `stikk_gui::no_entry_the_window_offers_is_one_a_name_cannot_carry_out`.
#[test]
fn only_a_key_that_carries_a_direction_is_kept_out_of_the_palette() {
    // **Both tables**, because the rule is the catalog's and not one list's: `window.zones` is
    // the desktop's own (review v1 §2.2), and the terminal's surfaces cannot see that table at
    // all.
    for action in all().iter().chain(desktops_own()) {
        let the_key_is_the_whole_entry = matches!(
            action.key,
            Some(Key::Move | Key::Page | Key::Ends | Key::Zone)
        );
        assert_eq!(
            action.by_name, !the_key_is_the_whole_entry,
            "{}: by_name is {}, and its key is {:?}",
            action.id, action.by_name, action.key
        );
    }
    let offered: Vec<&str> = matching("").iter().map(|action| action.id).collect();
    for id in ["app.move", "app.page", "app.ends"] {
        assert!(
            !offered.contains(&id),
            "{id} is a key, not a row the palette can offer: {offered:?}"
        );
    }
    // **And the palette still offers everything else.** Without this the filter could hide the
    // whole catalog and the half above would still pass.
    assert!(
        offered.len() + 3 == all().iter().filter(|a| !a.applies_to(Where::Card)).count(),
        "only those three of the shared table are withheld: {} offered of {}",
        offered.len(),
        all().len()
    );
}

/// **Every key a reader is taught is one the catalog binds** — the two spellings of a key agree, so a
/// document built from either names the same keys (RFC 061 decision 6).
#[test]
fn a_keys_tokens_are_the_words_it_is_named_by() {
    for action in all() {
        let Some(key) = action.key else { continue };
        let every = key.every();
        let tokens = key.tokens();
        assert!(!tokens.is_empty(), "{}", action.id);
        for token in &tokens {
            assert!(
                every.contains(token.as_str()),
                "{}: {token:?} is not in {every:?}",
                action.id
            );
        }
        // The key line's label is one of the tokens, or — where one key is two arrows — made of them.
        let label = key.label();
        assert!(
            tokens.contains(&label) || label == format!("{}{}", tokens[0], tokens[1]),
            "{}: the label {label:?} is not among {tokens:?}",
            action.id
        );
    }
}

/// **The reason names the catalog's own name for the action, and no key** (RFC 061 review v1 C3).
///
/// It said *"Press b to pick one"*. `b` is a key like any other, and a sentence that spelled it
/// would have outlived it — which is what happened to seven other sentences of stikk's own.
#[test]
fn the_reason_names_the_catalogs_own_name_and_no_key() {
    let pick = by_id("ref.pick").expect("ref.pick is in the catalog");
    assert_eq!(
        no_focused_ref_reason(),
        format!("No ref focused. Pick one in {}.", pick.name)
    );
    // No key is named: not `b`, and not one of the named keys either.
    let reason = no_focused_ref_reason();
    for naming in ["Press", "press", "key", "`"] {
        assert!(
            !reason.contains(naming),
            "{reason:?} names a key: {naming:?}"
        );
    }
    for action in all() {
        if let Some(key) = action.key {
            for token in key.tokens() {
                assert!(
                    !reason.split_whitespace().any(|word| word == token),
                    "{reason:?} names the key {token:?}"
                );
            }
        }
    }
}

/// **And every action that needs a focused ref gives exactly that reason** — one sentence, from one
/// place (RFC 029 Handoff B §2, unchanged but for its words).
#[test]
fn every_focus_needing_action_gives_the_one_reason() {
    let ready = Readiness {
        author: RoleReadiness::Unknown,
        maintainer: RoleReadiness::Unknown,
        read_only: false,
        author_retired: false,
    };
    let mut needed = 0;
    for action in all() {
        if !action.needs_focused_ref {
            continue;
        }
        needed += 1;
        assert_eq!(
            action.unavailable_reason(ready, false),
            Some(no_focused_ref_reason()),
            "{}",
            action.id
        );
        assert_eq!(
            action.unavailable_reason(ready, true),
            None,
            "{}",
            action.id
        );
    }
    assert_eq!(needed, 5, "five actions act on the focused ref");
}

// =============================================================================================
// RFC 070 Handoff B §2 — the desktop's own entries, and the terminal that cannot see them
// =============================================================================================

/// **No terminal surface can show the desktop's own entries** (§2, the terminal's side).
///
/// Every list the terminal draws from — its key line ([`keys_here`]), its action lists
/// ([`here`], [`applying_to`]), its palette ([`matching`]) and its Glossary's *Keys* ([`all`]) —
/// reads `ACTIONS`, and the three zoom entries are not in it. This is that fact, asserted over
/// every screen and every row kind rather than argued.
#[test]
fn no_terminal_surface_lists_the_desktops_own_entries() {
    let desktops: Vec<&str> = desktops_own().iter().map(|action| action.id).collect();
    assert_eq!(
        desktops,
        [
            "window.zoom-in",
            "window.zoom-out",
            "window.zoom-reset",
            // RFC 070 Handoff D §2: the theme's chooser, and Snora's zone key.
            "window.theme-system",
            "window.theme-light",
            "window.theme-dark",
            "window.theme-high-contrast",
            "window.zones",
        ],
        "the whole of what the window adds"
    );
    let mut surfaces: Vec<(&str, Vec<&'static Action>)> = vec![
        ("the catalog the terminal draws", all().iter().collect()),
        ("the palette", matching("")),
        ("the palette, filtered by `text`", matching("text")),
        // **The filters a reader would type to find the window's own entries** (Handoff D §2):
        // each matches one or more of them, and the terminal's palette answers with none.
        ("the palette, filtered by `theme`", matching("theme")),
        ("the palette, filtered by `contrast`", matching("contrast")),
        ("the palette, filtered by `areas`", matching("areas")),
        ("everywhere", applying_to(Where::Everywhere)),
        ("a card", applying_to(Where::Card)),
    ];
    for screen in [
        ScreenKind::Orientation,
        ScreenKind::History,
        ScreenKind::BlockDetail,
        ScreenKind::Changes,
        ScreenKind::Queue,
        ScreenKind::PatchDetail,
        ScreenKind::Compare,
        ScreenKind::Verify,
        ScreenKind::Trust,
        ScreenKind::MergePlan,
        ScreenKind::Bundle,
    ] {
        surfaces.push(("an action list", here(None, Some(screen))));
        surfaces.push(("the key line", keys_here(None, Some(screen))));
    }
    for row in [
        RowKind::Ref,
        RowKind::Block,
        RowKind::File,
        RowKind::BlockPatch,
        RowKind::QueuedPatch,
        RowKind::TrustKey,
    ] {
        surfaces.push(("a row's action list", here(Some(row), None)));
        surfaces.push(("a row's key line", keys_here(Some(row), None)));
    }
    for (what, listed) in surfaces {
        for action in listed {
            assert!(
                !desktops.contains(&action.id),
                "{what} lists {}, which belongs to the window alone",
                action.id
            );
        }
    }
}

/// **And the window finds them**, by the key it presses and by id — which is the other side.
#[test]
fn the_window_finds_its_own_entries_by_key_and_by_id() {
    for (key, id, label) in [
        (Key::Zoom(ZoomKey::In), "window.zoom-in", "Ctrl +"),
        (Key::Zoom(ZoomKey::Out), "window.zoom-out", "Ctrl \u{2212}"),
        (Key::Zoom(ZoomKey::Reset), "window.zoom-reset", "Ctrl 0"),
    ] {
        let found = by_key(key).unwrap_or_else(|| panic!("{id} is found by its key"));
        assert_eq!(found.id, id);
        assert_eq!(by_id(id).map(|action| action.id), Some(id));
        assert_eq!(key.label(), label);
        assert!(
            found.hint.is_some(),
            "{id} has a key-line hint, so a window's key line shows it"
        );
        assert!(
            found.category.is_none(),
            "{id} asks prikk for nothing: a zoom is the window's"
        );
    }
    // `Ctrl+=` is a second key for the same action, not a second action.
    assert_eq!(
        Key::Zoom(ZoomKey::In).tokens(),
        ["Ctrl +".to_string(), "Ctrl =".to_string()]
    );
    assert_eq!(Key::Zoom(ZoomKey::In).every(), "Ctrl + or Ctrl =");
}

/// **The two tables hold nothing in common** — no id, no key, no name — so a lookup by any of them
/// is unambiguous and `by_key`/`by_id` searching both cannot shadow a shared entry.
#[test]
fn no_desktop_entry_collides_with_a_shared_one() {
    for desktop in desktops_own() {
        for shared in all() {
            assert_ne!(desktop.id, shared.id, "{} is in both tables", desktop.id);
            assert_ne!(desktop.name, shared.name, "{:?} is in both", desktop.name);
            // **Only a bound key can collide.** Four of the window's entries have no key at all
            // (Handoff D §2's chooser), and `None == None` is not a collision: it is two actions
            // a reader reaches by name.
            assert!(
                desktop.key.is_none() || desktop.key != shared.key,
                "{:?} is bound in both tables",
                desktop.key
            );
        }
    }
    // And no zoom key is a letter, so the terminal's letter map cannot reach one either.
    for desktop in desktops_own() {
        assert_eq!(desktop.key.and_then(Key::letter), None);
    }
    assert!(
        desktops_own().iter().all(|action| action.rank < 20),
        "they rank low, so a key line that is short drops them first"
    );
}
