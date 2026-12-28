# Application development

## Principles

Ready OS applications should be useful before they are decorative. Keep the interface compact, readable and consistent with Plasma. Avoid marketing copy in ordinary app windows, unnecessary gradients, oversized hero titles, glow and animated flourishes without a functional purpose.

Use the shared readyos-ui crate for GTK styling. Keep text and controls accessible, respect keyboard navigation and reduced motion, and use native file choosers/portals for user files.

## Source and release ownership

- App source and shared Rust/GTK components belong in this repository.
- The readyos repository owns the desktop integration, live image and installer.
- readyupdates publishes signed package archives and its pacman repository database.
- The ready repository owns website and product release manifests.

## Release requirements

An app moves from prototype to release-ready only after:

1. Cargo format, test, check and Clippy all pass.
2. Runtime launch and operation are tested in KDE Plasma 6.
3. File, error and interruption paths are handled.
4. Keyboard, accessibility and reduced-motion behavior are checked.
5. The package builds reproducibly and has correct dependencies, desktop entry and icon names.
6. License and third-party credits are recorded.
7. Package signature and release manifest are published.
8. Minimum Ready OS version and application API compatibility are recorded in apps/catalog.json.

A source folder, icon or compilation success is not a release.
