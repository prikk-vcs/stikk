//! The interface font's name, resolved once.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{interface_font, interface_font_name};

/// **The name is resolved once and answers the same every time** — `iced::Font` borrows it for the
/// program's whole life, which is why it is leaked rather than cached per caller.
#[test]
fn the_interface_font_is_resolved_once() {
    let first = interface_font_name();
    let second = interface_font_name();
    assert_eq!(first, second);
    println!("the interface font on this platform: {first:?}");
}

/// **A name is only given to iced when the font database can honour it** (rule 2), and a platform
/// stikk cannot ask falls back to iced's own, saying nothing to the user: it is a rendering matter
/// and not theirs.
#[test]
fn an_unknown_font_falls_back_to_iceds_own() {
    let font = interface_font();
    match interface_font_name() {
        Some(_) => assert_ne!(
            font,
            iced::Font::DEFAULT,
            "a named font is not the generic family"
        ),
        None => assert_eq!(font, iced::Font::DEFAULT),
    }
}

/// **Windows is Segoe UI, by name** (rule 2) — asserted where it is compiled, so the Windows CI
/// job holds it.
#[cfg(target_os = "windows")]
#[test]
fn windows_names_segoe_ui() {
    assert_eq!(interface_font_name(), Some("Segoe UI"));
}

/// **macOS names whichever of its candidates the database honours**, and the record says which.
///
/// There is no Mac in this project, so this asserts the shape and prints the answer rather than
/// naming a face nobody here can check (rule 2's *unverified*). `None` is a legitimate outcome:
/// iced's own fallback then draws, which rule 2 allows.
#[cfg(target_os = "macos")]
#[test]
fn macos_names_a_font_the_database_honours() {
    let name = interface_font_name();
    println!("macOS resolved the interface font to {name:?}");
    if let Some(name) = name {
        assert!(
            super::MACOS_CANDIDATES.contains(&name),
            "{name:?} is one of the candidates"
        );
    }
}

/// **Linux is whatever fontconfig resolves for `sans-serif`** — the user's own choice, which is
/// why no name is written here. The assertion is that something was learned, since a Linux desktop
/// that draws at all has fontconfig.
#[cfg(target_os = "linux")]
#[test]
fn linux_takes_fontconfigs_own_answer() {
    let name = interface_font_name();
    assert!(
        name.is_some(),
        "fc-match answered nothing; iced's fallback would draw, and rule 2 allows that — but on a \
         machine with fontconfig this is a finding worth seeing"
    );
}

/// **Rule 2's macOS question, asked of the database rather than assumed** (RFC 070 Handoff B
/// §1.4).
///
/// Handoff A measured `.AppleSystemUIFont` resolving to **nothing** on GitHub's macOS runner, so
/// the app fell through to Helvetica Neue — a real face, but not the system's own. The question
/// the review carried into this handoff is whether the system UI font is in that database under
/// **another** name.
///
/// This prints the answer and asserts nothing about it: every family the database lists whose name
/// carries `SF` or `System`, whether each is honoured **by that name** (a query that answers some
/// other family is a fallback, not an answer), and the same for each of [`super::MACOS_CANDIDATES`]
/// — on every platform, because the same question is worth a record on all three and the shape of
/// the answer is what decides the list.
#[test]
fn the_system_families_this_database_lists() {
    let mut families: Vec<String> = Vec::new();
    {
        let Ok(mut system) = iced_graphics::text::font_system().write() else {
            println!("the font database could not be read; nothing to report");
            return;
        };
        for face in system.raw().db().faces() {
            for (family, _) in &face.families {
                let upper = family.to_uppercase();
                if upper.contains("SF") || upper.contains("SYSTEM") {
                    families.push(family.clone());
                }
            }
        }
    }
    families.sort_unstable();
    families.dedup();
    println!(
        "rule 2 §1.4: {} family name(s) in this database carry `SF` or `System`",
        families.len()
    );
    for family in &families {
        println!(
            "  {family:?} honoured by that name: {}",
            super::honoured(family)
        );
    }
    println!("rule 2 §1.4: the macOS candidates, in order, against this database:");
    for candidate in super::MACOS_CANDIDATES {
        println!("  {candidate:?} honoured: {}", super::honoured(candidate));
    }
    println!(
        "rule 2 §1.4: this platform names the interface font {:?}",
        interface_font_name()
    );
}
