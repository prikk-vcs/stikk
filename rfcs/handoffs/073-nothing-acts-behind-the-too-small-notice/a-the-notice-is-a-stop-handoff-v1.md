# Handoff A — RFC 073: the notice is a stop (v1)

**Companion to:** [RFC 073](../../accepted/073-nothing-acts-behind-the-too-small-notice.md), accepted with Q1 B.
**Issued** 2026-12-02. **0.23.0's increment 6, one handoff.**

> **What this is.** While the terminal draws only the *"window too small"* notice:
> - no key acts, except quitting: `q` and Ctrl-C, and **only Ctrl-C while a text field is open**;
> - the notice says which.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step. No window is
> opened.
>
> **Sanctioned:**
> - `crates/stikk-tui`: the run loop, the key function, the shell's notice, and their tests and golden frames;
> - `CHANGELOG.md`;
> - the probe, copied into a new `.git-exclude/reports/073-the-notice-is-a-stop/`. **Don't change the 0.22.1 probe's
>   own files:** its records are evidence.
>
> **Not sanctioned:**
> - `stikk-app` (the program is unchanged: the terminal stops the key before the program sees it), `stikk-core` and
>   the GUI crates. **If it needs any of them, stop and ask;**
> - the minimum size (60 × 15) and the notice's existing three sentences.

## 0. Read first

- **RFC 073, whole.** F1 says where the size is known and where keys are read. Decisions 1–4 are what you build.
- **`stikk-tui/src/lib.rs`'s run loop** (draw, report, read a key, act), **`keys.rs`** (`dispatch` and
  `handle_key`), and **`shell.rs`'s notice** (`too_small`, `too_small_sentences`, `render_too_small`, which drops
  sentences from the last until what's left fits).
- **The 0.22.1 probe,** `.git-exclude/reports/reading-gate-2026-11-25/` (`probe.sh`, `drive.py`): a pseudo-terminal
  at a fixed size, keys sent, the screen read back.

## 1. The stop (decisions 1 and 2)

- **`shell::render` says whether it drew the notice.** The run loop keeps that answer from the frame just drawn, and
  hands it to `keys::handle_key` with the next key. **Don't ask the terminal's size a second time:** the frame the
  reader is looking at is the one that was drawn.
- **In `handle_key`, behind the notice:**
  - Ctrl-C → quit;
  - `q` or `Q` → **quit stikk** (not back), **unless a text field is open,** where it does nothing;
  - every other key → nothing. **The program isn't called,** so it can't change anything.
- **What isn't a key keeps running:** a resize, the worker's answers, `App::tick`'s change check, and focus returning.
  **Show by test** that a worker answer arriving behind the notice is applied, so that when the window grows back the
  data is fresh and the place is the same.

## 2. The notice says so (decision 3)

- **A fourth sentence, third in order:**
  - with no text field open: *"Until it is bigger, no key does anything here except `q` or Ctrl-C, which quit
    stikk."*
  - with a text field open: *"Until it is bigger, no key does anything here except Ctrl-C, which quits stikk."*
- **The keys in the sentence come from the function that decides them,** not from a second list. A test changes one
  and sees the other follow.
- **Order:** the size; what to do; the keys; the help link. Dropping from the last, the help link goes first, then
  the keys. At 20 × 5 the size sentence still stands (RFC 060 decision 6).

## 3. Tests (decision 4)

- **(unit, `handle_key`) behind the notice, no text field:**
  - every catalog letter, `Enter`, `→`, `←`, `↑`, `↓`, `Esc`, `?`, `:` and space change nothing in the program. Read
    back its focus, its overlay and its cursor;
  - `q`, `Q` and Ctrl-C quit.
  - **The run that fails it:** today's `handle_key`, where `c` opens the commit flow.
- **(unit) a text field open behind the notice** (the commit message):
  - `q`, other letters, `Enter` and `Backspace` change nothing, **and the typed text is the same afterwards;**
  - Ctrl-C quits.
  - **The run that fails it:** Q1's option A, under which `q` quits there.
- **(unit) at the minimum size and above,** every key does exactly what it did. **The stop is the notice's alone.**
- **(golden frames)** the notice at 59 × 15, 60 × 14, 40 × 10 and 20 × 5, **with and without a text field open.** Say
  which sentences stand at each. **No other golden frame changes:** name any that does, as a defect.

## 4. The real binary (decision 4's last test)

Copy the probe into `.git-exclude/reports/073-the-notice-is-a-stop/`, and extend `drive.py` to **resize the
pseudo-terminal** mid-session: `TIOCSWINSZ` on the master, which sends the child `SIGWINCH`. In a scratch repository
(isolated `HOME` and XDG, as the probe does), at the ceiling prikk (0.60):
1. **at 60 × 14:** `c`, type `stopped`, `Enter`, then `j`, `Enter`, `?` and `:`. Then **resize to 160 × 50**, and
   read the screen: the one stikk started on, with no card open. prikk's queue is empty (`prikk status`);
2. **at 60 × 14 with the commit message open** (open it at 160 × 50, then shrink): type `quit`, then resize back. The
   field still says `quit`;
3. **at 60 × 14,** `q`: the process ends, with exit 0.

**Run it once on today's binary first, for the record:** step 1 opens what it shouldn't. Then run it on yours.
**Both records are kept,** each in its own file.

## 5. Gates

- **All of them,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The suite at 0.28 and 0.60.**
- **`cargo public-api diff`** against 0.22.1 for `stikk-tui`, verbatim. If `handle_key`'s or `render`'s signature
  changes, it's a Breaking row: name it for the 0.23.0 proposal.
- **`CHANGELOG.md`:** RFC 073's *Changelog* line, in the house style.

## 6. Submit

`.git-exclude/review-request/073-nothing-acts-behind-the-too-small-notice-a/review-request-v1.md`:
- each test with its failing run;
- the golden frames, with the sentences at each size;
- §4's two records, before and after;
- the public-API diff;
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If your session refuses a push, say so, and don't commit on top of
it.
