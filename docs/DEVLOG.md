# Ready Apps Development Log

## 2026-12-29 — Ready Capture prototype

**Status:** Source implementation prepared; CI and runtime validation pending.

### Scope
Add the first missing native Rust/GTK4 Ready OS application without replacing KDE Breeze, GTK's active system theme or Spectacle's capture engine.

### Implemented
- Added `apps/ready-capture` to the Rust workspace.
- Added a small GTK4 window with three capture choices: full desktop, active window and rectangular region.
- Launches Spectacle directly with fixed, documented command-line arguments using `std::process::Command`; it does not invoke a shell or interpolate user input.
- Hides the launcher while the Spectacle process is active and restores it after the process exits.
- Added two unit tests for the mode-to-argument mapping.
- Added a freedesktop desktop entry and registered the app as `prototype` in `apps/catalog.json`.

### Validation
- Spectacle command options were checked against KDE's manual and the Arch manual page: `--fullscreen`, `--activewindow` and `--region`.
- No Rust compiler, GTK runtime, Spectacle executable or Plasma session is available in this editing environment. No cargo test, cargo check, Clippy, GUI launch or capture is claimed. CI must validate formatting, compilation and tests before merge; a real Plasma session must validate the process lifetime and capture UX.

### Follow-up
- Confirm the exact behavior of Spectacle's GUI process on Wayland and X11.
- Add a timeout/recovery path if Spectacle exits without completing a capture.
- Add a package recipe only after CI and runtime validation.
- Keep the catalog status at `prototype` until package, accessibility and runtime gates pass.


## 2026-12-29 — Planned: Ready OS Rust application suite, phase 1

**Work type:** Rust workspace expansion, GTK 4 desktop apps, read-only system tooling, safe installer planning, CLI and application-catalog foundations  
**Status:** Planned; implementation not yet started.

### Product scope requested
Develop the Ready OS-owned applications as individual Rust projects: image viewer, system/optimization manager, safe optimizer, chess, gaming hub, installer, App Store, `ready` CLI, camera and audio/video recording. Keep each app small, native and focused. Preserve KDE Breeze, Breeze icons, standard Plasma panels and standard window decorations.

### Delivery sequence
1. Stabilise and validate Ready Capture PR #8 before depending on it.
2. Expand Ready Gallery with bounded image handling and folder navigation; keep Gwenview available until parity is proven.
3. Implement a Rust `ready` CLI for read-only system status and safe diagnostics; no arbitrary command execution or implicit privileged operations.
4. Implement Ready Optimizer as an advisory, read-only application first. Any later tuning action must be explicit, reversible, measured, and use a narrow polkit helper.
5. Port installer discovery/planning from the existing Python prototype into a tested Rust core. The first Rust milestone is read-only disk inventory and a validated installation plan; no partition or filesystem changes run until a separate reviewed executor exists and destructive-path VM tests pass.
6. Implement an App Store catalog viewer with source/trust labels. Do not enable installs until Ready OS repository signatures, package metadata and update/rollback path are implemented and verified.
7. Implement Ready Gaming as a launcher for already-installed desktop apps/games; do not download launchers, games or execute catalogue-provided scripts.
8. Build Ready Chess as an offline, legal-move game with a tested rules engine; then implement camera and recorder around supported PipeWire/portal APIs with clear capture indicators and explicit permissions.
9. Add packaging and ISO integration only after per-app CI, package builds, runtime tests, accessibility checks and licensing review.

### Shared engineering rules
- Rust stable, Cargo workspace, GTK 4 Rust bindings for compact desktop apps, shared `readyos-ui` components, and no UI process running as root.
- Use GIO/portals/D-Bus and direct executable argument arrays; never build shell commands from user or catalogue input.
- Keep processes unprivileged. Use polkit only for narrowly scoped, reviewed helpers.
- Preserve user data; bounded file reads/decodes; atomic writes where relevant; clear error and cancellation paths.
- Do not label prototypes as complete, signed, preinstalled or release-ready.
- Keep existing Python utilities/installer until Rust replacements have feature parity and have passed tests; avoid a risky all-at-once rewrite.

### Validation plan
- Run workspace rustfmt, unit tests, check and Clippy on each PR head.
- Add focused unit tests for parsers, state transitions, package source policy, image limits, installer layout planning and game rules.
- Add Arch package build checks and desktop-entry validation.
- Test Plasma Wayland and X11, high-DPI, keyboard navigation and accessibility in disposable VMs before release.
- Test installer against blank disks, Windows/EFI layouts, removable/current-system disks, low-space and interrupted workflows. No destructive operation in the initial Rust planner.
- Verify camera/microphone permissions through desktop portals and test cancellation/device loss.

### Explicit limitations
- The current workspace has no signed Ready OS package repository or protected signing key, so App Store installation cannot yet be safely enabled.
- The current installer core is a Python read-only planner. A Rust plan generator is not equivalent to a complete installer.
- No QEMU/KVM graphical test runtime is available in this development session; passing CI is not a GUI verification.
- Brave, AUR helpers and other unreviewed sources are outside this phase.
\n\n## 2026-12-29 — Implementation: first Rust application-suite slice\n\n**Branch:** `feat/ready-app-suite-phase1`  \n**Pull request:** #9 — https://github.com/serowsour/ready_apps/pull/9  \n**Status:** Source changes prepared; CI run 51 queued at the time of this log entry. Runtime and package validation pending.\n\n### Implemented source\n- Registered the new system and app crates in the Cargo workspace.\n- Added `crates/readyos-system` for read-only OS/memory/load snapshots and advisory recommendations; fixed blank-line handling in `/proc/meminfo` parsing.\n- Added `ready` CLI commands `status`, `doctor`, `version` and `help`; they perform read-only reporting.\n- Added Ready Optimizer GTK UI over the same read-only report. No process termination, service changes, cache deletion or privileged tuning is implemented.\n- Added `crates/ready-installer-core` with read-only `lsblk` inventory parsing, machine-readable partition-layout parsing, and conservative no-wipe planning. Added a shared ancestor check that identifies the root disk through device-mapper/LVM layers and a unit test for that production helper.\n- Added Ready Installer GTK preflight UI that displays disks and explicitly states it cannot modify partitions or filesystems. It is not a full installer.\n- Expanded Ready Gallery with same-folder previous/next navigation, a 64 MiB input cap and a scaled Pixbuf preview (bounded to 4096×4096) rather than creating a full-resolution GTK texture.\n- Added Ready Chess GTK application using the `chess` Rust rules engine for local two-player play, legal move validation, undo/restart and queen promotion in the UI.\n- Added Ready App Store source-label shell; all installation actions remain disabled because no signed Ready OS package repository or transaction controller exists.\n- Added Ready Gaming Zone, which discovers installed desktop entries categorized as Game and launches through GIO. It does not execute catalogue scripts or download games.\n- Added Ready Recorder for explicit PipeWire WAV capture via `pw-record`, with start/stop controls and a visible recording state.\n- Added Ready Camera for explicit PipeWire/GStreamer preview via a fixed pipeline. The preview sink is currently a GStreamer-managed window, not embedded in the GTK window.\n- Changed shared GTK style installation to leave the active desktop theme in control, preserving KDE Breeze/native styling rather than imposing another stylesheet.\n- Added GStreamer development headers to CI for the Ready Camera crate.\n- Updated the application catalog, README and code audit with honest prototype and release-gate labels.\n\n### Safety boundaries\n- No GUI runs as root; no shell command is constructed from user input or catalogue fields.\n- The installer has no partition/format executor. Its current UI only lists disks; no complete install path is claimed.\n- The App Store cannot install anything yet. It remains a shell until signed repository metadata, signature verification, package publication and a safe update transaction path exist.\n- The optimizer is advisory/read-only. It does not kill processes, disable services or delete data.\n- Gaming Zone launches only existing installed application entries.\n- Camera and recorder start only after explicit user action; portal permission/device-loss tests are not yet complete.\n- No app from this branch is packaged, signed or added to the ISO.\n\n### Validation\n- The previous Ready Capture PR formatting failure was traced to one `rustfmt` line-wrap mismatch in `Command::new("spectacle")`; the source was changed to match rustfmt before this suite PR was opened.\n- The latest app workspace check at the time of writing is Ready Apps CI run 51 (ID `52426139555`), associated with PR #9. It is queued; no formatting, compilation, tests or Clippy result is claimed yet.\n- No local Cargo/Rust toolchain, GTK session, PipeWire runtime, camera device, Plasma VM or QEMU/KVM is available in this editing session. No local execution, recording, camera preview, GUI screenshot, package build or destructive installer test is claimed.\n- Official PipeWire manual confirms `pw-record` supports `--rate`, `--channels` and `--format` options; the Arch package index identifies `gst-plugin-pipewire` as the PipeWire GStreamer plugin. These dependencies still need target-image packaging and runtime verification.\n\n### Key commit references\n- `72f2b37bc28ab9779ffd7d7d520505918d7729bb` — read-only Ready OS system crate\n- `df453c8795ed2275b336714c31872549cd50a447` — Ready CLI\n- `f4ace66a9f75181de79cf906494373cb49c4a2ef` — Ready Optimizer GTK4 buffer fix\n- `e74146d578fc184846862bfd7e91c600f6f383ca` and `d8dfe98d1a5ada974d98a951baa69fac63a212e6` — installer planner and root-disk ancestry guard\n- `53286e612afe2831116de713f3069366405f3822` — Ready Installer preflight UI\n- `e3090e5857976e98a450ab3056f26d83d004fb3b` and `9e3666c3d0d35c58d40ba1bf6f80218340780f65` — Gallery navigation and scaled preview\n- `6ce886180f4d924ce6420ba653350a0f64df2752` — Ready Chess promotion/ownership correction\n- `6cf170b3582a770d140090326d3e663ac9311f72` — disable all App Store install actions in prototype\n- `9272dd87febe98993912abca19e8e56caa7e4eed` — Ready Gaming Zone\n- `20427ae5663b67c197f62c37980aab9f5c43d0a6` — Ready Recorder close/finalization correction\n- `f9db65e94ecc1f20162f68953aa074ad3996574d` — Ready Camera preview prototype\n- `60bb0078ed2c5202339f249b8d073416726255fe` — current PR #9 head before this development-log update\n\n### Remaining work\n- Fix every CI failure on the exact PR head before considering merge.\n- Add Arch PKGBUILDs and test package creation; do not make the apps part of the ISO until runtime checks pass.\n- Complete installer UX, mountpoint discovery, storage and bootloader planning, encryption UX, recovery design and extensive disposable-VM test coverage before implementing any disk-writing executor.\n- Implement signed App Store catalogue verification and transaction flow.\n- Integrate camera/audio capture permissions through the desktop portal where supported, test device selection/unplug/suspend/error recovery, and provide a proper embedded preview.\n- Add app-specific accessibility, high-DPI and keyboard-navigation tests and genuine Plasma runtime screenshots.\n