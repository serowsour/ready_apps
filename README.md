# Ready OS Applications

This repository is the source of truth for first-party Ready OS applications and shared Rust components.

## Repository responsibilities

- Application source code, tests and resources.
- Shared GTK 4 UI integration.
- Application catalog and minimum supported Ready OS version.
- Per-application package metadata and build instructions.
- CI for formatting, tests, compilation and static analysis.

The main distribution repository, `readyos`, owns the Archiso profile, desktop integration and installation flow. The `readyupdates` repository is intended to publish built, signed packages. The `ready` repository contains public release manifests and website content.

## Workspace and desktop integration

The Cargo workspace is at the repository root. Native desktop applications use Rust and GTK 4. On Ready OS, the GTK layer inherits the active system theme so KDE Breeze controls widget appearance and system icons. Do not introduce a second custom theme or window-decoration system.

Use the native platform facilities where possible: GIO desktop application metadata, PipeWire, GStreamer, KDE portals, and direct process APIs with fixed argument arrays. Do not invoke a shell with user or catalogue content. Keep UI processes unprivileged.

## Implemented source prototypes

| Component | Current scope | Important limitation |
|---|---|---|
| Ready Capture | Rust GTK launcher for Spectacle full-screen, active-window and region capture | Still requires CI and Wayland/X11 runtime verification |
| Ready Gallery | Local image preview with folder navigation, file-size cap and scaled preview | Not a full photo manager; zoom/edit/export/EXIF features are absent |
| Ready CLI (`ready`) | Read-only system status and advisory diagnostics | No privileged package, service or disk commands |
| Ready Optimizer | Read-only system status and suggestions | Does not kill processes, disable services or delete files |
| Ready Installer | Rust GTK read-only disk inventory UI | Not a complete installer; no partition or filesystem changes |
| Ready Chess | Offline two-player chess using a rules engine | No computer opponent or online play |
| Ready App Store | Trust-source explainer and catalogue shell | All installation is disabled until repository signatures and package publication exist |
| Ready Gaming Zone | Launches already-installed game desktop entries | Does not install or download games |
| Ready Recorder | Explicit user-initiated PipeWire WAV recording | Requires runtime testing with the target PipeWire setup |
| Ready Camera | Explicitly started PipeWire/GStreamer camera preview | Requires camera-permission, device-selection and runtime validation |

The catalog is `apps/catalog.json`. `prototype`, `planned` and `coming-soon` are deliberately different states. A source folder or passing compile check does not mean an app is packaged, signed, installed in the ISO or release-ready.

## Still planned

The intended first-party family also includes Ready Touch, Input Recovery, Layout Studio, Credits, Help and Cards. Those remain planned and must not be presented as implemented. The full installer execution flow, signed App Store repository, camera permission integration, multimedia recording, gaming integrations and a richer system-optimization manager require separate milestones.

## Build and test

On an Arch Linux development machine with GTK 4 and GStreamer development packages installed:

```bash
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
```

The CI workflow installs GTK and GStreamer development headers. Runtime applications also require their actual system services and GStreamer plugins. For the camera preview, Arch's `gst-plugin-pipewire` package provides the PipeWire GStreamer element. For audio capture, `pw-record` is part of PipeWire's command-line tools.

Before package publication, every application must be opened in a Plasma 6 session and tested with keyboard navigation, accessibility, high-DPI scaling, file/device handling, reduced motion and error paths. Installer disk operations and App Store package installation must remain disabled until their dedicated safety and signature gates are complete.
