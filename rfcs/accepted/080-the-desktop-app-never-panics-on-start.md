# RFC 080 — The desktop app never panics on start

**Status.** **Accepted by the project owner 2026-12-15,** with **Q1 answered A: the window draws in software,
always** (*"Accepted with your recommendation."*; the recommendation was the architect's). **Its handoff is issued
after RFC 085's Handoff A is approved,** so it measures the Snora that ships and starts from RFC 085's features.
**Since 2026-12-22 it's taken after RFC 086's and RFC 087's handoffs** (Snora 0.74), for the same reason.
**Proposed 2026-12-15** by the architect. The owner ruled on 2026-12-03 that this needed an RFC of its own,
and that the aarch64 Linux desktop app waits for it (RFC 071, *Delivery*). The 0.24.0 scope puts it there, measured on
runners beside the cards.
**Letter 001 to Snora, sent 2026-12-15** (`.git-exclude/upstream/snora/send/`), asks whether Snora tests and supports
a build without iced's GPU renderer, which is Q1's option A. **Snora answered the same day**
(`.git-exclude/upstream/snora/receive/0.72.0/snora-0.72.0-to-stikk-answers-2026-12-15.md`):
- **the build is supported.** Every drawn test in Snora's CI runs on `tiny-skia` as well as `wgpu`, and a job checks
  that both draw the same elements;
- **Snora built and ran it on 0.72.0:** Snora with `default-features = false`, `["widgets", "design"]`; iced with
  `default-features = false`, `["tiny-skia", "thread-pool", "x11", "wayland"]`. No `wgpu` in the tree, and its
  workbench drew normally on an X server;
- **from 0.73, Snora's CI builds that combination on every change,** and its book will list it as supported;
- **they agree with F1's reading of iced,** and say a report to iced would reach the people who can fix it;
- **`ICED_BACKEND=tiny-skia` may choose software drawing on a default build.** They read this in the source and
  didn't try it. stikk can't set the variable for itself (F1), so it would only help through Q1's option B's
  relaunch.
**Read** against:
- RFC 071 Handoff A's records (`.git-exclude/reports/071-delivering-the-desktop-app/`, runs `46997929536` and
  `46999162224`);
- the sources stikk builds against, at the versions in `Cargo.lock`:
  - iced 0.14.0, `iced_renderer` 0.14.0, `iced_wgpu` 0.14.0, `iced_graphics` 0.14.0 and `iced_test` 0.14.0;
  - `wgpu` 27.0.1 and `wgpu-core` 27.0.3;
  - `winit` 0.30.13, `xkbcommon-dl` 0.4.2, `x11-dl` 2.21.0 and `wayland-sys` 0.31.11;
  - Snora 0.65.0;
- stikk's code on `main` at `cecb71c`.

**Nothing new was run for this RFC.** Every behaviour below is either RFC 071's measurement or read in the source, and
says which. The handoff measures before it builds.
**Tracks:**
- RFC 071 decision 2 (the run-time libraries) and its *Delivery* hold on aarch64;
- RFC 069's rules (the window draws what the tests draw);
- RFC 082 decision 5's bound: the window answers each key within 100 ms on a 10,000-row card. RFC 082 measured it
  in the harness's debug build; here it's measured in a real window, in the release build that ships.

**Touches:**
- the workspace's iced and Snora features;
- `stikk-gui`'s binary (`main.rs`);
- one new data file;
- `deny.toml`;
- the delivery probe's workflow.

No published crate changes: `stikk-gui` and `stikk-gui-design` are `publish = false`.

## Summary

**The desktop app can stop at start with a Rust panic,** which tells a reader nothing they can act on, in two
measured ways:
- **on a graphics adapter that can't compile iced's shaders**, which is what kept the aarch64 build back;
- **with a library missing.**

**This RFC removes both causes, and gives any other fault at start plain words:**
- **The app draws in software, always** (Q1). One renderer on every machine, and it's the one the window tests draw
  with. No graphics driver can stop the app. It's measured against RFC 082's bound before anything ships, with a stop
  clause.
- **Before the window opens, the app checks the libraries the session needs,** asking the same loaders the window
  library will use. A missing one is named, with the package that provides it.
- **Any other panic at start says what happened in stikk's words,** to the terminal and to a file, because a
  Windows desktop app has no terminal.
- **`libxkbcommon` under Wayland is settled by a key press**, as RFC 071 promised.

## Findings

### F1 — A graphics adapter that can't compile iced's shaders panics instead of falling back

- **Measured** (RFC 071 Handoff A, run `46999162224`):
  - on Debian 12 aarch64 under Xvfb, the window opens, then the app panics in wgpu;
  - the panic reads *"In Device::create_shader_module, label = 'iced_wgpu.quad.solid.shader' … Shader requires
    capability Capabilities(SHADER_FLOAT16_IN_FLOAT32)"*;
  - the adapter is Debian 12's llvmpipe (Mesa 22.3.6);
  - with `WGPU_BACKEND=gl` it starts, and with `WGPU_BACKEND=vulkan` it doesn't. **The build method plays no part.**
- **Why there's no fallback, read in the source:**
  - **iced falls back to its software renderer only when the GPU compositor fails to be created**
    (`iced_renderer-0.14.0/src/fallback.rs:267-327`);
  - **`iced_wgpu` creates its compositor on any adapter wgpu offers.** It checks no capability
    (`iced_wgpu-0.14.0/src/window/compositor.rs:50-204`), and compiles its shaders inside that request (`:180`);
  - **its colour shader uses `unpack2x16float`** (`src/shader/color.wgsl:10`). wgpu admits that only on an adapter
    with `DownlevelFlags::SHADER_F16_IN_F32` (`wgpu-core-27.0.3/src/device/mod.rs:412`);
  - **a shader wgpu refuses is a panic,** not an error iced can catch (`wgpu-27.0.1/src/backend/wgpu_core.rs:1058`, as
    the record shows).
- **The only renderer choice iced 0.14 gives an app is the environment variable `ICED_BACKEND`** (`fallback.rs:278`).
  The compositor is created with no preference (`iced_graphics-0.14.0/src/compositor.rs:27`).
  - **stikk can't set it for itself.** `unsafe_code` is forbidden in the workspace (`Cargo.toml:76`, and `main.rs`'s
    `#![forbid(unsafe_code)]`), and in edition 2024 setting an environment variable is `unsafe`.

### F2 — A missing library is a panic, and winit picks the session from the environment

- **Measured** (RFC 071 F5): *"A missing library is reported as a Rust panic naming a path in the build's crate
  registry."* For example, `xkbcommon-dl` loads `libxkbcommon` with `.expect(…)` (`xkbcommon-dl-0.4.2/src/lib.rs:305`).
- **winit chooses the session before it loads anything** (`winit-0.30.13/src/platform_impl/linux/mod.rs:735-766`):
  - **Wayland** when `WAYLAND_DISPLAY` or `WAYLAND_SOCKET` is set and not empty;
  - otherwise **X11** when `DISPLAY` is;
  - **with no fallback from one to the other.** A missing X11 library doesn't matter on Wayland, and the reverse.
- **The loaders have safe calls that answer without panicking:** `xkbcommon_option()` (`xkbcommon-dl`, `:308`), each
  `x11-dl` library's `open()` (`src/link.rs:37`), and `wayland_sys::client::is_lib_available()`
  (`wayland-sys-0.31.11/src/client.rs:120`). These are the loaders winit itself uses.

### F3 — The window tests don't pin the renderer they draw with

- **`iced_test` tries the GPU renderer first, then software** (`fallback.rs:688-696`), unless `ICED_TEST_BACKEND` names
  one (`iced_test-0.14.0/src/simulator.rs:77`). Nothing in stikk sets it.
- **So which renderer drew the window suite's pictures depends on the machine that ran it.** On the owner's machine
  with a GPU, it may not be the renderer a user's machine draws with. RFC 069 asks that what is tested be what ships.

### F4 — Software-only is a feature choice, with no code

- **iced builds with its software renderer alone:** its default features are `wgpu` and `tiny-skia` with the rest
  (`iced-0.14.0/Cargo.toml:64-73`). Leaving out `wgpu` leaves `tiny-skia`, with `x11` and `wayland`.
- **Snora lets an app opt out of iced's defaults:** its `iced-default` feature is on by default
  (`snora-0.65.0/Cargo.toml:59`), and Snora's own iced dependency has `default-features = false` (`:253-261`).
- **stikk turns the defaults on today** in its own iced dependency (`Cargo.toml:65`), and through Snora's default
  features.
- **RFC 071 measured that the software renderer already draws on every distribution it tried,** when the GPU
  libraries are hidden (F5 there).

### F5 — Any other panic at start reaches a terminal at best

- **Rust's panic text goes to stderr.** A user who started the app from a menu never sees it.
- **RFC 071 makes the Windows binary a GUI-subsystem program,** which has no console. There, a panic at start is a
  window that never appears, and nothing said.

### F6 — `libxkbcommon` under Wayland is unsettled

**RFC 071 decision 2 lists it in the Wayland set on reasoning, not measurement.** The headless compositor measured had
no keyboard, so it never opened the library.

## Decisions

### 1. The window draws in software, on every platform (Q1, A)

- **iced is built with `tiny-skia` and without `wgpu`,** in the workspace's iced dependency. Snora is taken without
  `iced-default`. Which of Snora's other features stikk needs is the handoff's to read from the build. **It starts
  from the combination Snora built and ran** (status), plus what stikk already asks of iced (`tokio`, `advanced`) and
  RFC 085's `system-appearance`.
  - **iced's defaults include `linux-theme-detection`,** which is how stikk hears the desktop's light or dark on Linux
    today. **RFC 085 moves that read to Snora's `system-appearance`,** and this handoff follows RFC 085's, so dropping
    iced's defaults loses nothing. The handoff shows the desktop's setting still reaches the window on Linux.
- **One renderer on every machine, chosen at build time.** No environment variable, no probe, no second launch.
- **The window tests draw with the same renderer,** because no other is built. F3 closes without a setting.
- **No graphics driver can stop the app.** Nothing left in the build asks for `libvulkan` or `libEGL`. The handoff
  records the libraries each build opens.
- **Measured before it ships, with a stop clause** (the evidence plan). **If software drawing misses RFC 082's bound
  anywhere, the handoff stops and reports,** and this decision is amended. Q1's option B is the first candidate.
- **What it removes from the build** is recorded: the binary's size, the crate count, and every `deny.toml` entry that
  no longer applies. `unused-ignored-advisory = "deny"` fails the gate if one is left behind.

### 2. The libraries are checked before the window, by the loaders winit uses

- **On Linux, before `stikk_gui::run`,** `main.rs` decides the session as winit does (F2), and asks that session's
  loaders for each library in its set.
  - **The calls are the loaders' own safe ones** (F2), so the check can't disagree with what winit then loads.
  - **No `unsafe`.**
- **If one is missing,** the app doesn't open a window. It prints, in plain words:
  - which library is missing, and for which session;
  - **the package that provides it,** for the distribution in `/etc/os-release` (Debian, Ubuntu, Fedora, Arch);
  - and a general sentence where the distribution isn't one of those.

  It exits with status 1.
- **The sets live in one data file** in the repository: each library, its session, and its package per distribution.
  - The app reads it with `include_str!`.
  - **RFC 071's installer check is filled from the same file** when its build handoff writes it, through the release
    fill that already exists (`.github/scripts/fill-installers.sh`). One list, so the installer and the app can't name
    different packages.
  - **The handoff writes the file from RFC 071 decision 2's sets,** with decision 4's measurement settling the Wayland
    row.
- **Other platforms check nothing.** Windows and macOS have no such libraries to miss.

### 3. Any other panic at start says what happened

- **`main.rs` installs a panic hook first.** The hook writes:
  - **stikk's sentence:** the desktop app stopped because of a fault in stikk, and that this text is what to send
    with a report;
  - **the panic's own message and location,** whole.
- **It writes to stderr, and to a file** in stikk's state directory, whose path the sentence names.
  - With `STIKK_PRIVATE=1` it writes no file, as that variable promises: stderr only.
- **It uses only `std`,** so it can't fail on what it's reporting.
- **What a Windows user sees** without a console is RFC 071's build handoff's to settle: a dialog, or the file alone.
  This RFC leaves the file in place for it.

### 4. `libxkbcommon` under Wayland is measured with a key press

- **On a Wayland compositor that delivers a key to the window,** with `libxkbcommon` hidden, and then present:
  - record whether the app opens it, and when (at start, or at the first keymap);
  - record what happens without it.
- **The Wayland set follows the measurement.** If the app needs `libxkbcommon` only at the first key, it is still in
  the set: an app that starts and can't read a key is not an app that started.

### 5. aarch64 Linux starts, measured

- **The case that panicked is measured again:** Debian 12 aarch64 under Xvfb, and the same under a Wayland compositor.
- **When both start,** RFC 071's *Delivery* hold on aarch64 Linux is lifted by amendment, at this RFC's completion.

## Q1 — How the window draws

- **A. In software, always (recommended).** A path Snora supports and tests, by its answer of 2026-12-15 (status).
  - One renderer, built in, the same in the tests and on every machine.
  - Nothing a graphics driver does can stop the app.
  - It costs CPU where a GPU would have drawn. stikk draws text and boxes, which is what software drawing does
    cheaply. **The handoff measures it against the 100 ms bound before it ships.**
- **B. The GPU first, and software when stikk's own probe says the adapter can't draw.**
  - stikk would ask wgpu for an adapter before iced does, and look for `SHADER_F16_IN_F32`. If it's missing, stikk
    would start itself again with `ICED_BACKEND=tiny-skia`, because it can't set the variable for itself (F1).
  - **It's a second judgement of the adapter beside iced's own,** made without the window iced chooses with, so the
    two can pick different adapters.
  - **It knows only the one missing capability measured so far.** The next shader iced adds may need another.
  - **And the window tests would draw with a renderer some users don't get.**
- **C. Wait for iced to reject an adapter its shaders can't use,** so its own fallback works.
  - That is where the fault is. But the fix isn't stikk's to schedule, and aarch64 would wait without a date.
  - A report to iced would be outward-facing, so it's the owner's call, and this RFC doesn't propose one.

**A is recommended** because it removes the failure rather than detecting it. **Answered A by the owner, 2026-12-15.**

## What this RFC does not do

- **No renderer setting for users.** A setting that can make the app fail to start isn't one to offer.
- **No dialog on Windows** (decision 3): that's RFC 071's build handoff's.
- **No installer work:** RFC 071's build handoff fills the installer's check from decision 2's file.
- **No GPU work later** under this RFC. If a measured need for the GPU appears, it gets its own RFC.

## Evidence plan

**One handoff, in two parts, after this RFC is accepted.**

**Part 1, measured before anything ships.** Today's build against a software-only build, on:
- `ubuntu-latest` (x86_64) and `ubuntu-24.04-arm`, under Xvfb and under a Wayland compositor;
- Debian 12 aarch64, in the pinned container, under Xvfb;
- `windows-latest` and `macos-latest`;
- the local machine, which has a GPU, in RFC 070's nested-compositor session. Run by the dev team; nothing in it is
  owner-attended.

**Measured, for each build, where it starts:**
- the first frame;
- one `↓` and one Page Down on RFC 082's 10,000-row card;
- wake-ups over 30 idle seconds (`STIKK_GUI_LOG_BEATS`).

Each is measured at 1280 × 720, at whatever size the runner gives, and at 3840 × 2160 under Xvfb.
- **The bound is RFC 082's: each key answered within 100 ms,** in the release build.
- **Also recorded:** the binary's size and the crate count before and after, the libraries each build opens
  (`LD_DEBUG=libs` on Linux), and which renderer the window suite drew with before (F3).
- **If the software build misses the bound anywhere, stop and report.**

**Part 2, the build.**
- **Decision 1's features,** with `deny.toml` brought to the tree that remains.
- **Decision 2's check and its data file:**
  - **(unit)** the session rule against winit's, each distribution's sentence, and an unknown distribution;
  - **(runner)** one library hidden at a time, in each session, on Debian 12, Ubuntu 22.04, Fedora and Arch, as RFC
    071 Handoff A hid them: the app names the library and exits 1, and no panic text appears;
  - **the run that fails it:** without the check, today's panic.
- **Decision 3's hook:**
  - **(unit)** the text;
  - **(runner)** a panic forced at start by a test-only switch: the sentence, the file, and no file under
    `STIKK_PRIVATE=1`;
  - **the run that fails it:** without the hook, Rust's text alone.
- **Decision 4's key press,** and the Wayland set as measured.
- **Decision 5's two starts** on Debian 12 aarch64.
- **The window suite in both fonts,** now drawn by the one renderer. Every golden picture that changes is named, and
  why.
- **`cargo public-api`:** no published crate is touched, and the run says so.

## Changelog

**For 0.24.0** (the desktop app, still unpublished):
- **the desktop app draws in software on every machine,** so no graphics driver can stop it from starting;
- **a missing library is named before the window opens,** with the package that provides it, instead of a panic;
- **a fault at start says what happened in plain words,** and keeps a copy in a file to send with a report.
