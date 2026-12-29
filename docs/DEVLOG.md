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
