//! **One setting written back, and the user's file otherwise untouched** (RFC 070 Handoff B §3).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::{Setting, remember_in, with_setting};
use crate::config::{Config, Theme, Zoom};

/// A user's file with everything the parser promises to keep in it: a comment, blank lines, odd
/// spacing, a key only a newer stikk will know, and no trailing newline.
const USERS_FILE: &str = "\
# my stikk
theme   =   dark

locale = ja
# the next release will know this one
telemetry = off
advanced_mode = true";

/// A scratch directory of this test's own, named for the test.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("stikk-remember-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    dir
}

/// **The round trip keeps the file byte for byte, apart from the one line.**
#[test]
fn one_line_changes_and_every_other_byte_is_the_users() {
    let after = with_setting(USERS_FILE, Setting::Theme(Theme::Light));
    assert_eq!(
        after,
        "\
# my stikk
theme   =   light

locale = ja
# the next release will know this one
telemetry = off
advanced_mode = true",
        "the comment, the blank line, the spacing, the unknown key and the missing final newline \
         are all the user's"
    );
    // And the parser reads back what was written, with the unknown key still preserved.
    let config = Config::parse(&after);
    assert_eq!(config.theme, Theme::Light);
    assert_eq!(
        config.unknown.get("telemetry").map(String::as_str),
        Some("off")
    );
}

/// **The run that fails it:** a rewrite built from the parsed [`Config`], which is what a
/// serializer would be.
///
/// It loses the comments, the user's spacing and the unknown key — the three things the parser
/// exists to keep (INV-4). This is why §3's writer edits one line of the file on disk instead.
#[test]
fn a_rewrite_from_the_parsed_config_loses_the_users_file() {
    let config = Config::parse(USERS_FILE);
    // The naive writer: every key stikk knows, rendered in stikk's own spelling.
    let naive = format!(
        "theme = {}\nlocale = {}\nadvanced_mode = {}\nzoom = {}\n",
        Setting::Theme(Theme::Light).value(),
        "ja",
        config.advanced_mode,
        config.zoom.percent(),
    );
    assert!(
        !naive.contains("# my stikk"),
        "the comment is gone: {naive:?}"
    );
    assert!(
        !naive.contains("telemetry"),
        "the key a newer stikk would know is gone: {naive:?}"
    );
    assert!(
        !naive.contains("theme   ="),
        "the user's own spacing is gone: {naive:?}"
    );
    // And what §3's writer does with the same file keeps all three.
    let kept = with_setting(USERS_FILE, Setting::Theme(Theme::Light));
    assert!(kept.contains("# my stikk"));
    assert!(kept.contains("telemetry = off"));
    assert!(kept.contains("theme   =   light"));
}

/// **A missing key is appended**, with a newline first when the file has none.
#[test]
fn a_missing_key_is_appended() {
    let after = with_setting(USERS_FILE, Setting::Zoom(Zoom::OneThirty));
    assert!(
        after.starts_with(USERS_FILE),
        "every byte the file had is still there, in order: {after:?}"
    );
    assert!(
        after.ends_with("\nzoom = 130\n"),
        "and the new line is its own: {after:?}"
    );
    assert_eq!(Config::parse(&after).zoom, Zoom::OneThirty);
}

/// **An empty file gains that one line and nothing else.**
#[test]
fn an_empty_file_gains_one_line() {
    assert_eq!(
        with_setting("", Setting::Zoom(Zoom::OneFifty)),
        "zoom = 150\n"
    );
}

/// **Windows line endings survive**, both on the line that changes and on one that is appended.
#[test]
fn the_files_own_line_endings_survive() {
    let crlf = "# mine\r\ntheme = dark\r\n";
    let themed = with_setting(crlf, Setting::Theme(Theme::Plain));
    assert_eq!(themed, "# mine\r\ntheme = plain\r\n");
    let zoomed = with_setting(crlf, Setting::Zoom(Zoom::OneFifteen));
    assert_eq!(zoomed, "# mine\r\ntheme = dark\r\nzoom = 115\r\n");
}

/// **A commented-out key is a comment**, not a setting — so it is never the line that is rewritten.
#[test]
fn a_commented_out_key_is_left_alone_and_the_setting_is_appended() {
    let after = with_setting("# zoom = 150\n", Setting::Zoom(Zoom::OneThirty));
    assert_eq!(after, "# zoom = 150\nzoom = 130\n");
}

/// **A key set twice: the line the parser obeys is the one rewritten**, and the earlier one is left
/// as the user wrote it.
///
/// `Config::parse` applies keys in file order, so the later line wins. Rewriting the first would
/// leave the file saying what was chosen and the app not doing it.
#[test]
fn the_line_the_parser_obeys_is_the_one_rewritten() {
    let twice = "zoom = 100\n# second thoughts\nzoom = 150\n";
    let after = with_setting(twice, Setting::Zoom(Zoom::OneThirty));
    assert_eq!(after, "zoom = 100\n# second thoughts\nzoom = 130\n");
    assert_eq!(Config::parse(&after).zoom, Zoom::OneThirty);
}

/// **Every value spelling round-trips through the parser**, which is the only thing that makes a
/// write worth anything.
#[test]
fn every_value_this_writer_can_spell_is_read_back_as_itself() {
    for theme in [
        Theme::System,
        Theme::Light,
        Theme::Dark,
        Theme::HighContrast,
        Theme::Plain,
    ] {
        let text = with_setting("", Setting::Theme(theme));
        let read = Config::parse(&text);
        assert_eq!(read.theme, theme, "{text:?}");
        assert!(
            read.warnings.is_empty(),
            "{text:?} warned: {:?}",
            read.warnings
        );
    }
    for zoom in Zoom::EVERY.iter().copied() {
        let text = with_setting("", Setting::Zoom(zoom));
        let read = Config::parse(&text);
        assert_eq!(read.zoom, zoom, "{text:?}");
        assert!(
            read.warnings.is_empty(),
            "{text:?} warned: {:?}",
            read.warnings
        );
    }
}

/// **A missing file is created**, and so is the directory it belongs in.
#[test]
fn a_missing_file_is_created() {
    let dir = scratch("missing-file");
    let path = dir.join("nested").join("config");
    remember_in(&path, Setting::Zoom(Zoom::OneFifty), None).expect("a missing file is created");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "zoom = 150\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// **An edit the user made while the app was open survives**, because the file is re-read
/// immediately before it is written.
#[test]
fn an_edit_between_the_launch_and_the_write_survives() {
    let dir = scratch("edit-between");
    let path = dir.join("config");
    std::fs::write(&path, "theme = dark\n").unwrap();
    // The app read the file at launch. Now the user edits it by hand, in another key.
    let read_at_launch = Config::parse(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(read_at_launch.theme, Theme::Dark);
    std::fs::write(&path, "theme = dark\nlocale = nb\n# and a note\n").unwrap();

    remember_in(&path, Setting::Zoom(Zoom::OneFifteen), None).expect("the write succeeds");

    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "theme = dark\nlocale = nb\n# and a note\nzoom = 115\n",
        "their locale and their note are still there"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A write that fails leaves the old file whole** — and leaves no temporary file behind either.
///
/// The failure is made by taking the directory's write permission away, which is the shape a
/// read-only configuration directory has. Unix only: the same test on Windows would need an ACL,
/// and the behaviour under test is the rename's, which is the same either way.
#[cfg(unix)]
#[test]
fn a_failed_write_leaves_the_old_file_whole() {
    use std::os::unix::fs::PermissionsExt;

    let dir = scratch("failed-write");
    let path = dir.join("config");
    let before = "# mine\ntheme = dark\n";
    std::fs::write(&path, before).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();

    let outcome = remember_in(&path, Setting::Zoom(Zoom::OneFifty), None);

    // Put the permission back before asserting, so a failed assertion still leaves a removable
    // directory behind.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let error = outcome.expect_err("a read-only directory cannot be written");
    assert_eq!(error.class(), "environment");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        before,
        "the old file is whole"
    );
    let left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        left,
        vec!["config".to_string()],
        "no temporary file is left"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// **A write that changes nothing writes nothing**, so the file's own timestamp stays the user's.
#[test]
fn a_write_that_changes_no_byte_does_not_touch_the_file() {
    let dir = scratch("no-change");
    let path = dir.join("config");
    std::fs::write(&path, "zoom = 150\n").unwrap();
    let before = std::fs::metadata(&path).unwrap().modified().unwrap();
    remember_in(&path, Setting::Zoom(Zoom::OneFifty), None).expect("the write succeeds");
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        before,
        "the file was not rewritten"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// **The set of keys is closed**, which is what makes *"it never writes an arbitrary key"* a fact
/// about the types: these are all of them, and each is a key `Config::parse` knows.
#[test]
fn the_writers_whole_vocabulary_is_two_known_keys() {
    for setting in [
        Setting::Theme(Theme::default()),
        Setting::Zoom(Zoom::default()),
    ] {
        let text = with_setting("", setting);
        assert!(
            Config::parse(&text).warnings.is_empty(),
            "{:?} is a key the parser knows: {text:?}",
            setting.key()
        );
    }
}
