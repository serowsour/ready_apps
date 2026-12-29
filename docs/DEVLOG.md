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


## 2026-12-29 — Implementation: first Rust application-suite slice

**Branch:** `feat/ready-app-suite-phase1`  
**Pull request:** #9 — https://github.com/serowsour/ready_apps/pull/9  
**Status:** Source changes prepared; CI run 51 queued at the time of this log entry. Runtime and package validation pending.

### Implemented source
- Registered the new system and app crates in the Cargo workspace.
- Added `crates/readyos-system` for read-only OS/memory/load snapshots and advisory recommendations; fixed blank-line handling in `/proc/meminfo` parsing.
- Added `ready` CLI commands `status`, `doctor`, `version` and `help`; they perform read-only reporting.
- Added Ready Optimizer GTK UI over the same read-only report. No process termination, service changes, cache deletion or privileged tuning is implemented.
- Added `crates/ready-installer-core` with read-only `lsblk` inventory parsing, machine-readable partition-layout parsing, and conservative no-wipe planning. Added a shared ancestor check that identifies the root disk through device-mapper/LVM layers and a unit test for that production helper.
- Added Ready Installer GTK preflight UI that displays disks and explicitly states it cannot modify partitions or filesystems. It is not a full installer.
- Expanded Ready Gallery with same-folder previous/next navigation, a 64 MiB input cap and a scaled Pixbuf preview (bounded to 4096×4096) rather than creating a full-resolution GTK texture.
- Added Ready Chess GTK application using the `chess` Rust rules engine for local two-player play, legal move validation, undo/restart and queen promotion in the UI.
- Added Ready App Store source-label shell; all installation actions remain disabled because no signed Ready OS package repository or transaction controller exists.
- Added Ready Gaming Zone, which discovers installed desktop entries categorized as Game and launches through GIO. It does not execute catalogue scripts or download games.
- Added Ready Recorder for explicit PipeWire WAV capture via `pw-record`, with start/stop controls and a visible recording state.
- Added Ready Camera for explicit PipeWire/GStreamer preview via a fixed pipeline. The preview sink is currently a GStreamer-managed window, not embedded in the GTK window.
- Changed shared GTK style installation to leave the active desktop theme in control, preserving KDE Breeze/native styling rather than imposing another stylesheet.
- Added GStreamer development headers to CI for the Ready Camera crate.
- Updated the application catalog, README and code audit with honest prototype and release-gate labels.

### Safety boundaries
- No GUI runs as root; no shell command is constructed from user input or catalogue fields.
- The installer has no partition/format executor. Its current UI only lists disks; no complete install path is claimed.
- The App Store cannot install anything yet. It remains a shell until signed repository metadata, signature verification, package publication and a safe update transaction path exist.
- The optimizer is advisory/read-only. It does not kill processes, disable services or delete data.
- Gaming Zone launches only existing installed application entries.
- Camera and recorder start only after explicit user action; portal permission/device-loss tests are not yet complete.
- No app from this branch is packaged, signed or added to the ISO.

### Validation
- The previous Ready Capture PR formatting failure was traced to one `rustfmt` line-wrap mismatch in `Command::new("spectacle")`; the source was changed to match rustfmt before this suite PR was opened.
- The latest app workspace check at the time of writing is Ready Apps CI run 51 (ID `52426139555`), associated with PR #9. It is queued; no formatting, compilation, tests or Clippy result is claimed yet.
- No local Cargo/Rust toolchain, GTK session, PipeWire runtime, camera device, Plasma VM or QEMU/KVM is available in this editing session. No local execution, recording, camera preview, GUI screenshot, package build or destructive installer test is claimed.
- Official PipeWire manual confirms `pw-record` supports `--rate`, `--channels` and `--format` options; the Arch package index identifies `gst-plugin-pipewire` as the PipeWire GStreamer plugin. These dependencies still need target-image packaging and runtime verification.

### Key commit references
- `72f2b37bc28ab9779ffd7d7d520505918d7729bb` — read-only Ready OS system crate
- `df453c8795ed2275b336714c31872549cd50a447` — Ready CLI
- `f4ace66a9f75181de79cf906494373cb49c4a2ef` — Ready Optimizer GTK4 buffer fix
- `e74146d578fc184846862bfd7e91c600f6f383ca` and `d8dfe98d1a5ada974d98a951baa69fac63a212e6` — installer planner and root-disk ancestry guard
- `53286e612afe2831116de713f3069366405f3822` — Ready Installer preflight UI
- `e3090e5857976e98a450ab3056f26d83d004fb3b` and `9e3666c3d0d35c58d40ba1bf6f80218340780f65` — Gallery navigation and scaled preview
- `6ce886180f4d924ce6420ba653350a0f64df2752` — Ready Chess promotion/ownership correction
- `6cf170b3582a770d140090326d3e663ac9311f72` — disable all App Store install actions in prototype
- `9272dd87febe98993912abca19e8e56caa7e4eed` — Ready Gaming Zone
- `20427ae5663b67c197f62c37980aab9f5c43d0a6` — Ready Recorder close/finalization correction
- `f9db65e94ecc1f20162f68953aa074ad3996574d` — Ready Camera preview prototype
- `60bb0078ed2c5202339f249b8d073416726255fe` — current PR #9 head before this development-log update

### Remaining work
- Fix every CI failure on the exact PR head before considering merge.
- Add Arch PKGBUILDs and test package creation; do not make the apps part of the ISO until runtime checks pass.
- Complete installer UX, mountpoint discovery, storage and bootloader planning, encryption UX, recovery design and extensive disposable-VM test coverage before implementing any disk-writing executor.
- Implement signed App Store catalogue verification and transaction flow.
- Integrate camera/audio capture permissions through the desktop portal where supported, test device selection/unplug/suspend/error recovery, and provide a proper embedded preview.
- Add app-specific accessibility, high-DPI and keyboard-navigation tests and genuine Plasma runtime screenshots.


## 2026-12-29 — Planned: Ready Installer becomes a real OS installer

**User clarification:** Ready Installer must install Ready OS onto the PC, not merely list disks or produce a plan.  
**Status:** Plan recorded; implementation follows this entry.

### Architecture
- Rust/GTK4 remains the user-facing wizard and orchestrator.
- A separate, narrowly scoped privileged Rust engine performs storage preparation. The GUI itself never runs as root; elevation is requested for the installation transaction only.
- Use Arch Linux's upstream `archinstall` engine for package installation and system configuration, with an explicitly pre-mounted target. Do not use its `default_layout` / Best Effort mode because upstream documents that it wipes data.
- The current Arch package index reports archinstall 4.5-1. Require a supported 4.5.x engine for the first integration and reject unknown versions until compatibility is reviewed.
- Use GRUB on UEFI, preserving an existing EFI System Partition without formatting it. The initial supported install mode is UEFI + GPT; unsupported modes must fail before storage changes.
- Create Btrfs subvolumes for system/home/snapshots/recovery. A snapshot on the same physical disk is not an external backup and must never be described as one.

### Initial supported storage path
- Detect all physical disks and the live-medium/root disk ancestry; refuse to target the current system/live disk, removable media or read-only devices.
- For an existing GPT disk, offer only a freshly revalidated unallocated region. Do not shrink NTFS/Windows partitions in this first implementation.
- For a genuinely blank disk, create a GPT layout only after checking that no filesystem/RAID/LVM signatures exist and obtaining a separate explicit whole-disk confirmation.
- Preserve a recognized existing ESP byte-for-byte; never format it. Create a new ESP only on a blank disk.
- Optional LUKS2 encrypts the new Ready OS root partition. Credentials must not appear in argv or ordinary logs; temporary request/credential files must be restrictive and removed after use.
- Re-read and compare the disk layout immediately before partitioning. If the device, free-space region or partition table changed, abort.

### Archinstall integration
- Prepare and mount the selected filesystem from the Rust engine, then pass Archinstall a `pre_mounted_config` pointing at the target. Upstream documentation states this mode does not partition or format disks.
- Supply fixed, reviewed package/configuration values: GRUB, Linux kernel, Plasma, SDDM, Dolphin, Konsole, NetworkManager, PipeWire/WirePlumber, Btrfs tools and required firmware/network packages.
- Keep custom commands constant and authored in source; never interpolate user input into a shell command.
- Keep Arch's package signatures and complete-system package transaction behavior; no partial upgrades or unsigned repositories.

### Validation / release gate
- Unit-test disk parsing, stale-plan rejection, partition geometry, config generation, credential handling and command construction with mocked executors.
- CI must pass formatting, catalog/desktop validation, unit tests, workspace check and Clippy on the exact PR head.
- Before a public installable ISO, test the full transaction in disposable UEFI QEMU/KVM VMs: blank GPT disk, Windows/EFI disk with unused space, low space, removable/current boot disk, encrypted install, network loss and process interruption. Compare partition tables and verify the installed system boots.
- Do not label the installer release-ready or enable disk writes in a public ISO until the VM matrix passes.

### External upstream contract checked
- Arch Linux manual `archinstall(1)` dated 2026-09-29 describes `pre_mounted_config` as leaving disks untouched, `manual_partitioning`, the GRUB option and `--dry-run`.
- Arch Linux package index currently lists archinstall 4.5-1 (GPL-3.0-only); preserve upstream attribution and license obligations.
- Sources: https://man.archlinux.org/man/archinstall.1 and https://archlinux.org/packages/extra/any/archinstall/


## 2026-12-29 — Implementation: Ready Installer installs the OS, not just lists disks

**Branch:** `feat/ready-app-suite-phase1`  **Pull request:** #9 — https://github.com/serowsour/ready_apps/pull/9  **User clarification:** Ready Installer must install Ready OS onto the PC.  **Status:** Source implementation added; CI and runtime/ISO validation pending.

### Files changed
- `crates/ready-installer-core/Cargo.toml` — added serialization and zeroization dependencies.
- `crates/ready-installer-core/src/lib.rs` — serializable disk models, live `parted` + `lsblk` inspection, cautious blank-disk fallback and exported install API.
- `crates/ready-installer-core/src/install.rs` — install request validation; typed disk confirmation; no-wipe GPT/free-space planning; existing ESP reuse; small-ESP alternate plan; Btrfs root geometry; Archinstall pre-mounted config; SHA-512 crypt credentials format; unit tests.
- `apps/ready-installer/Cargo.toml` — helper dependencies (`serde_json`, `tempfile`, `zeroize`, `libc`).
- `apps/ready-installer/src/main.rs` — GTK installer wizard, disk/free-space picker, identity/locale/keyboard/timezone controls, optional LUKS2 fields, disk-path confirmation, review checkbox, progress display and active-install close guard.
- `apps/ready-installer/src/bin/ready-installer-engine.rs` — separate root helper launched through `pkexec`; requester-bound private request file; device/layout revalidation; exact-space partition creation; optional LUKS2; Btrfs subvolumes and mounts; Archinstall deployment; encrypted GRUB/initramfs configuration; Ready OS release branding; cleanup on error.
- `apps/ready-installer/resources/org.readyos.installer.policy` — dedicated PolicyKit action limited to the exact engine executable.
- `apps/ready-installer/resources/readyos-installer.desktop` — updated application description.
- `README.md` and `docs/CODE_AUDIT.md` — updated scope and limitations.

### Installer transaction
1. User selects a physical GPT disk and a precisely inventoried free-space range.
2. UI requires the exact disk path to be typed and a final confirmation checkbox.
3. The UI writes a requester-owned 0600 JSON request in `/tmp` and calls `pkexec` with a fixed helper path and argument vector (no shell interpolation).
4. The helper checks UEFI, Archinstall 4.5.x, mirror availability and tool dependencies; verifies the request owner; removes the request pathname after reading; and re-reads the disk layout immediately before writing.
5. On a populated disk, it touches only the selected free range; it never shrinks/formats existing Windows/data partitions. A large existing EFI partition is reused without formatting. A small ESP is kept untouched and a new Ready OS ESP is created in the selected free range.
6. On a truly blank disk only, it creates GPT after a no-signature `wipefs` check and explicit typed confirmation.
7. It creates a Btrfs root, the default subvolume layout and optional LUKS2 mapping. It mounts the root and EFI at the target, then gives Archinstall a `pre_mounted_config` so Archinstall does not manage or rewrite the partition table.
8. Archinstall installs the Arch base and Ready OS KDE package set, then the helper configures optional encrypted boot and changes human-readable OS branding while preserving Arch compatibility identity.
9. On completion or error, the helper unmounts target filesystems and closes the LUKS mapping. It deliberately does not erase partial partitions after an error.

### Safety/feature limitations
- Initial supported mode: UEFI + GPT only, one target disk, exact free space only.
- BIOS/MBR, RAID/LVM, multi-disk, resizing Windows, Secure Boot, network recovery and unattended installs are out of scope.
- The recovery subvolume is on the same disk; it is not an external backup.
- The user must back up important data before installing. The prototype does not create or verify an external backup.
- The new source is not installed into the current Ready OS ISO, has not yet been packaged, and has not run against a real/disposable VM disk in this session.
- A failed install after partition creation may leave the new Ready OS partitions in place; automatic deletion is intentionally not attempted.

### Validation
- Run #81 identified rustfmt-only diffs in the wizard, engine and install core; those were corrected against the runner's formatter.
- Run #85 passed formatter, catalog JSON and desktop-entry checks, then was cancelled while the unit-test step was running.
- Run #86 was cancelled during setup by a newer source revision.
- CI run #87 (ID `52520914499`) is queued for branch head `013e61d692f4a752926c83d2d39ad8497ed65820` at the time of this log update. No unit-test, compilation or Clippy result is claimed yet.
- No local Rust compiler, Archiso environment, GTK desktop, QEMU/KVM, EFI test VM or disposable disk is available in this session. No disk modification, filesystem creation, encryption, install transaction or GRUB boot has been executed.

### Next required work
- Fix every failure on the exact CI head; do not merge on a formatting-only or partial result.
- Commit a workspace `Cargo.lock` and a reproducible Arch package recipe.
- Install the binaries, desktop entry and PolicyKit policy into the Archiso profile; add the required live tool packages.
- Run the blank-disk, Windows/ESP, small-ESP, LUKS2 and interruption test matrix in disposable UEFI VMs and confirm the installed Ready OS boots.
- Only after that, update `readyos/docs/INSTALLATION.md` to call the ISO installable. Until then, the main Ready OS ISO remains a live preview, not a supported installer image.
