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
