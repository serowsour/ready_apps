# Ready OS Applications

This repository is the source of truth for first-party Ready OS applications and shared Rust/GTK components.

## Repository responsibilities

- Application source code, tests and resources.
- Shared user-interface library and design tokens.
- Application catalog and minimum supported Ready OS version.
- Per-application package metadata and build instructions.
- CI for formatting, tests, compilation and static analysis.

The main distribution repository, readyos, owns the Archiso profile, desktop integration and installation flow. The readyupdates repository publishes built, signed packages. The ready repository contains public release manifests and website content.

## Workspace

The Cargo workspace is at the repository root. Applications use Rust stable and GTK 4. Shared visual tokens live in `crates/readyos-ui`; do not create a separate palette or button style in each application.

## Application status

Ready Capture is the first GTK 4 Rust capture launcher prototype. It delegates the actual capture and editing workflow to KDE Spectacle and is not release-ready until the workspace CI and Plasma runtime checks pass.


The app catalog is `apps/catalog.json`. It distinguishes source prototypes from packaged, signed and release-ready applications. A source folder or passing compile check does not mean that an application is preinstalled.

The intended installed-system family includes Ready Settings, Capture, Gallery, Calc, Notes, Clock, Recorder, Touch, Input Recovery, Layout Studio, Credits, Help, Chess and Cards. Infinite Stories remains a Coming Soon entry until it has original content. Implementation and release are staged and tested.

## Build and test

On an Arch Linux development machine with GTK 4 development packages installed:

```bash
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
```

Each application must also be opened in a Plasma 6 session and tested with keyboard navigation, accessibility, file handling, reduced motion and error paths before package publication.
