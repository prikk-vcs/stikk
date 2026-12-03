# RFC 073 — Nothing acts behind the "window too small" notice

**Status.** **Done: implemented, ships in 0.23.0** (moved 2026-12-03, at the release prep's review). **Accepted by the project owner 2026-12-02** (*"Accepted with B."*), with **Q1 answered: B**: inside a
text field, only Ctrl-C quits. [Handoff A](../handoffs/073-nothing-acts-behind-the-too-small-notice/a-the-notice-is-a-stop-handoff-v1.md).
**Proposed 2026-12-02** by the architect, as 0.23.0's increment 6.
**Where the rule came from, corrected at acceptance:** decision point 5 of the 0.23.0 scope, revision 2, was **the
architect's recommendation**: *"Yes, and only quitting (`q` and Ctrl-C). … A user who resizes finds stikk exactly
where they left it."* The owner authorized that revision as a whole on 2026-11-25 (*"Yes."*). The proposal had quoted
it as the owner's own words. It wasn't.
**Measured** on `main` at `79c33c4`: `stikk-tui`'s run loop (`lib.rs:155-205`), its key function (`keys.rs:38-80`),
the notice (`shell.rs:20-31`, `:382-430`), and the 0.22.1 probe's records
(`.git-exclude/reports/reading-gate-2026-11-25/`).
**Tracks.**
- 0.23.0's scope, F5;
- RFC 060 decisions 3 and 6: the reading gate, and the notice that fits down to 20 × 5;
- 0.22.1 (RFC 067 Handoff C), which closed the confirmation behind the notice and left the rest.

**Touches.** `crates/stikk-tui` only: the run loop, the key function and the notice. `CHANGELOG.md`.

## Summary

**Below 60 × 15 the terminal draws only the notice, *"This window is too small for stikk …"*. Every key still acts.**
0.22.1 closed the worst case, a commit confirmed unseen. But `c` still opens the commit flow, `Enter` and `→` still
open screens, `j` and `k` still move the selection, and `:` and `?` still open cards, **all on screens nobody can
see.** When the window grows back, the reader finds stikk somewhere they didn't send it.

**This RFC makes the notice a stop:** while it's up, no key acts except the ones that quit, and the notice says so.

## Findings

### F1 — where the size is known, and where keys are read (measured)

- **The size is known only when drawing:** `shell::render` asks `too_small(frame.area())` and returns after drawing
  the notice (`shell.rs:90-91`).
- **Keys are read after the draw,** one per pass of the loop: draw, report, read a key, act (`lib.rs:155-190`). **The
  key function has no idea a notice was drawn:** `keys::handle_key(&mut app, key)` acts on the program as at any
  size.
- **So the right size to judge a key by is the last frame's,** the one the reader is looking at when they press it.
  A resize arrives as its own event, and the loop redraws before reading the next key.

### F2 — what still acts behind the notice at 0.22.1 (from the key function)

| Key | What it does behind the notice |
|---|---|
| `c`, then text, then `Enter` | opens the commit flow, takes the message, and previews. **The confirmation itself no longer accepts** (0.22.1) |
| `Enter`, `→` | opens the selected row's actions, or its screen |
| `↑` `↓` `j` `k` | moves the selection |
| `?`, `:` | opens help, or the palette |
| `Esc`, `←`, `q` | goes back, and at the root `q` and `Esc` quit |
| any catalog letter | runs its action |
| Ctrl-C | quits (`keys.rs:40-42`) |

### F3 — `q` means two things today

`q` is `Key::Back`: it goes back one level, and quits only at the root. **In a text field it's a letter**
(`dispatch`'s `text_entry` branch). The scope's decision 5 says `q` **quits** behind the notice, which is right: going
back one level would move the reader, and stikk wouldn't be where they left it. That leaves one case open, Q1.

### F4 — the desktop app has no such notice

Its window has a minimum size, and it lays out at every zoom inside it (RFC 069 rule 5, RFC 070 Handoff B). **This
RFC is the terminal's alone.**

## Decisions

### 1. The notice is a stop

**While the last frame drew the notice, a key press does nothing,** except:
- **Ctrl-C quits,** as it does everywhere;
- **`q` and `Q` quit stikk** (not *back*), **except while a text field is open,** where they do nothing like every
  other letter (Q1, B), and the field's text is kept;
- **a resize is not a key,** and the next frame decides afresh.

**Everything else that isn't a key keeps running:** the worker's answers, the five-second change check, and focus
returning. So when the window grows back, the screen is the one the reader left, **with fresh data and in the same
place.**

### 2. The front end decides it, from the last frame's size

- **`shell::render` reports whether it drew the notice.** The run loop keeps that answer, and hands it to the key
  function with the next key. **The size isn't asked a second time,** because what the reader saw is the frame that
  was drawn.
- **One function,** `keys::handle_key`, takes the answer and decides. It's the function the run loop and the tests
  already share (RFC 067 decision 1).
- **This is the terminal's own decision,** not a claim about the repository, so it stays in `stikk-tui` (RFC 070
  Handoff C's rule applies to claims).

### 3. The notice says so

The notice gains one sentence, third of four:
> *"Until it is bigger, no key does anything here except `q` or Ctrl-C, which quit stikk."*

**Inside a text field** (Q1, B): *"Until it is bigger, no key does anything here except Ctrl-C, which quits stikk."*
- **Order:** the size, what to do (make the window bigger), **the keys**, then the help link. The notice already
  drops sentences from the last until what's left fits (RFC 060 decision 6). So the help link goes first, then this
  sentence. At 20 × 5 the size sentence still stands.
- **The numbers and keys are written once:** the sentence takes the quit keys from the same function that decides
  them.

### 4. Tests

- **(unit, the key function)** with the notice drawn: every catalog letter, `Enter`, `→`, `←`, `↑`, `↓`, `Esc`, `?`,
  `:`, space and typed text change nothing in the program. `q`, `Q` and Ctrl-C quit. **The run that fails it:**
  today's key function, under which `c` opens the commit flow.
- **(unit)** a text field open behind the notice: `q` and every letter change nothing, and the field's text is the
  same afterwards. Ctrl-C quits. **The run that fails it:** decision 5's letter (A), under which `q` quits there.
- **(golden frames)** the notice at 59 × 15, 60 × 14, 40 × 10 and 20 × 5: which sentences stand at each.
- **(real binary, the 0.22.1 probe extended)** in a pseudo-terminal at 60 × 14:
  - press `c`, type a message, press `Enter`, then `j`, `Enter`, `?` and `:`;
  - **then grow the terminal to 160 × 50** (`TIOCSWINSZ`, which sends the resize);
  - the screen is the one stikk started on, no card is open, and prikk's queue is empty;
  - then, at 60 × 14 again, `q` ends the process.

  **The run that fails it:** the same steps on today's binary.

## Open question (answered: B)

**Q1 — `q` while a text field is open behind the notice.**
- **A. `q` quits there too,** as decision 5's letter says. Whatever was typed into the field is lost, and a reader
  typing a message that happens to contain a `q`, at the moment the window shrank, quits mid-sentence.
- **B. (recommended, and chosen by the owner) There, only Ctrl-C quits,** and `q` does nothing, like every other letter behind the notice.
  The field's text is kept, and the notice says *"except Ctrl-C"* in that state. Everywhere else, `q` quits, as
  decision 5 says.
- **My recommendation is B.** It keeps decision 5's purpose (*"finds stikk exactly where they left it"*), and a letter
  typed into a field is never a command. The notice's sentence follows the state, so it never names a key that
  wouldn't work.

## What this RFC does not do

- **No change to the minimum size** (60 × 15), or to the notice's existing three sentences.
- **No change to the desktop app** (F4).
- **No change to what runs without a key:** the worker, the change check, and focus.

## Evidence plan

**One handoff.** The unit and golden tests come first. Then the real-binary probe, extended to resize the
pseudo-terminal, run once at the end. Nothing opens a window, and the local-machine rule governs every step.

## Changelog

*"While the window is too small for stikk, no key acts except quitting (`q` or Ctrl-C), and the notice says so. When
the window grows back, stikk is where you left it."*
