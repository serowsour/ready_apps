# Ready OS Applications — Code Audit

**Audit date:** 2026-12-28  
**Repository:** [serowsour/ready_apps](https://github.com/serowsour/ready_apps)  
**Scope:** Current `main` source for the Rust workspace, shared GTK style, application catalog and CI workflow.  
**Result:** Prototype quality only. This is not a release-readiness sign-off.

## CI findings

The latest inspected workspace run before the formatting corrections was run 20 (ID `52387846292`) on commit `57d4fbd9ad1811c45590e08e8783285251d52f9e`. It failed at `cargo fmt --all -- --check`.

The job log identifies formatting differences in:
- `apps/ready-gallery/src/main.rs`: the accepted-file `if let` chain.
- `apps/ready-notes/src/main.rs`: the corresponding Open and Save handlers.

Because the formatting step failed, catalog validation, desktop-entry validation, unit tests, workspace compilation and Clippy were skipped in that run. It is incorrect to describe run 20 as a test or compiler failure.

Formatting corrections were committed:
- Gallery: `f4205b5a3c3f2d6fb780201d013236130e640a38`
- Notes formatting follow-ups: `28ac6cd0ed888daedb742727dd969c754307aefb`, then final data-safety formatting in PR #1.

The full workspace CI run 24 (ID `52389085939`) passed formatting, catalog validation, desktop-entry validation, unit tests, workspace compilation and Clippy on the pre-fix baseline. Run 20 remains a historical formatter-only failure; it is not the current CI state.

## Workspace and release blockers

| Area | Finding | Severity | Required work |
|---|---|---:|---|
| Dependency reproducibility | At audit time, no committed `Cargo.lock` was found. | High | Generate and commit a lockfile from the supported Arch toolchain; review dependency updates deliberately. |
| Packaging | No application PKGBUILDs or signed Ready OS packages were found for the workspace applications. | Blocker | Add reproducible package recipes and validate packages in an Arch build environment. |
| Default bundle | `apps/catalog.json` correctly marks the default bundle as `planned`; implemented source folders are marked `prototype`. | Blocker | Do not put these applications in the default ISO until package, runtime, accessibility and update tests pass. |
| Installation | No integrated graphical installer exists in this application workspace. | Blocker | Implement and test in the distribution repository, not as a misleading placeholder app. |
| Visual runtime | No Plasma Wayland/X11 screenshot or interaction test is recorded. | High | Test every application in a disposable Plasma VM at multiple scale factors. |

## Application-by-application findings

### Ready Settings — `apps/ready-settings/src/main.rs`

- This is a navigation shell, not a complete settings application. Privacy and Touch/Input are deliberately disabled.
- Most enabled sections launch the generic `systemsettings` executable. They do not deep-link to the matching KDE module, so users may land on the wrong page.
- The brand mark is loaded from `/usr/share/readyos/branding/readyos-mark.svg`; package integration must prove that this file is installed at that exact path. A missing file currently results in a missing mark rather than a clear fallback.
- The code correctly does not run as root and does not invoke a shell for the KDE launch.
- Required work: use supported KDE module URIs or explicit module arguments where available; add a fallback if System Settings is unavailable; provide actual Ready OS controls only when their backends exist; test keyboard navigation and scaling.

### Ready Calc — `apps/ready-calc/src/main.rs`

- The arithmetic parser supports precedence, parentheses, unary signs and division-by-zero detection. Existing unit tests cover several of these paths.
- **Fixed and merged:** PR #2 (`4de88aff9c97f5cb2982b01de66b6376cca6466e`, merge commit `8d615a7ceb04e73ac75375fd63b13ce6e0156fab`) now toggles the current operand sign, handles a final parenthesized operand, prevents repeated decimal points in the current token, and starts a fresh expression for a digit/dot/open-parenthesis after equals.
- Added tests for sign toggling and expressions such as `12--3`.
- The PR head CI run 30 (ID `52390017952`) passed formatting, catalog validation, desktop entries, tests, compilation and Clippy.
- Remaining: output formatting is limited to ten fractional decimal places and can round without indicating precision loss; no explicit expression-length limit. Expand tests for repeated calculations, leading zeroes, exponent/overflow and long expressions before release.

### Ready Gallery — `apps/ready-gallery/src/main.rs`

- **Source fix prepared:** PR #6 (`7fb661f2e67b043415b10a1d5ee543222392675b`) moves the MIME type list into shared production/test code, rejects non-local/non-regular file selections, imposes a 64 MiB compressed-file limit and reports GDK decode errors while retaining the previous preview.
- Original implementation CI run 38 (ID `52391136706`) passed all six workspace stages: formatting, catalog, desktop entries, unit tests, compilation and Clippy.
- **Merged:** PR #6 head `7fb661f2e67b043415b10a1d5ee543222392675b`, merge commit `119ba1788bda1269b1d1fa436f425f48e1323729`. Mainline CI run 42 (ID `52391735450`) passed formatting, catalog, desktop entries, tests, workspace compilation and Clippy.
- The implementation remains a single-image preview. Folder navigation, zoom, rotate, next/previous, EXIF orientation, save/export and protection against decompression bombs via image-dimension limits are not implemented.
- Required work: run the current PR head through CI, then add decoded-dimension limits and runtime tests for malformed/large images.

### Ready Notes — `apps/ready-notes/src/main.rs`

- **Fixed and merged:** PR #1 (`95b7071f4863e8b15eebbcefde9f8008a5942b61`, merge commit `bdd27d1cb5839e1351f1c73ec0bb200ea256de99)) tracks unsaved edits and asks before New/Open discard them.
- Reads are now bounded while streaming bytes, invalid UTF-8 is rejected explicitly, and saves use a same-directory temporary file, `sync_all`, then rename.
- Tests cover oversized input, invalid UTF-8 and successful replacement. Temporary test names are process-specific.
- PR head CI run 31 (ID `52390144676`) passed formatting, catalog validation, desktop entries, unit tests, workspace compilation and Clippy.
- Remaining: add tests for failed write/rename cleanup, dirty-buffer dialog responses and permission preservation when replacing an existing file.

### Ready Clock — `apps/ready-clock/src/main.rs`

- **Performance fix merged:** PR #3 (head `a0b2c82ab8566a78aa03c39b255b999a630c60fb`, merge commit `1283dc8a486519b70b25f3baf3d5676cd7a10f81`) updates the wall clock once per second and creates a 100 ms stopwatch timer only while the stopwatch runs. Pause and Reset remove the timer.
- PR head CI run 35 (ID `52390798054`) passed formatting, catalog, desktop entries, tests, workspace compilation and Clippy.
- Alarms and countdown timers are still not implemented. Add persistence, notification and suspend/resume tests before those features are advertised.

### Ready OS Update Agent — `apps/readyos-update-agent/src/main.rs`

- **Hardening fix merged:** PR #5 (head `d23c33aca605de8c8f86e60c90e5428a52bf8be8`, merge commit `810f8edfd3b3391270bdebbc6f9ebf405ba6bf3e`) adds command timeouts with child-process cleanup, a full sorted package/version snapshot, a last-successful-check timestamp, atomic state persistence under the user's XDG state directory, and update-process completion tracking before follow-up checks.
- PR head CI run 40 (ID `52391274344`) passed formatting, catalog, desktop entries, unit tests, workspace compilation and Clippy.
- The agent remains an Arch package update prototype only. It invokes `checkupdates` from `pacman-contrib`, which is not yet included in the live package profile; the agent itself is not packaged or installed in the ISO.
- It does not check Ready OS signed release manifests, minimum OS/app API constraints or major/minor release channels. No signed Ready OS package repository or UI transaction controller exists.
- It offers the user a full `sudo pacman -Syu` terminal action; it does not collect, store or pipe passwords. It does not silently install updates.
- **Process-lifetime fix merged:** PR #7 head `eeaa3f3085d06cb7533efa873b820a74e0bf1de8`, merge commit `43dbc9c95b36b58c6b1225775d6a8fe0f34b863e`, adds Konsole's documented `--separate` option so the child process being awaited is a dedicated Konsole instance. Full CI run 46 (ID `52392944469`) passed formatting, catalog, desktop entries, tests, workspace compilation and Clippy.
- Required work: create and test the Arch package recipe and autostart/systemd integration; include required dependencies only after validation; add signed Ready OS release metadata and signature verification separately; connect the user-visible workflow to the future Ready CLI and recovery design.

## Shared UI — `crates/readyos-ui`

- The CSS defines one hard-coded dark palette. It does not follow a light system palette or a user-selected wallpaper-derived accent.
- The current GTK stylesheet remains a fixed dark palette. It does not yet adapt to a light scheme, wallpaper-derived accent, contrast preference or reduced-motion preference.
- A desktop clock typography reduction was made in the Plasma QML separately; it does not change all GTK application typography.
- No high-DPI, text-scaling, screen-reader, contrast or reduced-motion visual regression tests are present.
- Required work: centralize semantic design tokens, support dark/light palette variants and user accent selection, then validate genuine application screenshots rather than treating a passing CSS parser as a visual test.

## CI and local verification status

The workflow `.github/workflows/apps-ci.yml` runs formatting, catalog/desktop-entry validation, unit tests, compilation and Clippy.
- Run 20 (ID `52387846292`) was a historical formatting-only failure; later corrections were checked by run 24.
- Calculator PR #2 head run 30, Notes PR #1 head run 31, Clock PR #3 head run 35, Gallery original PR #4 run 38, Update Agent PR #5 run 40, Gallery mainline PR #6 run 42, and Update Agent Konsole PR #7 run 46 passed all six workspace stages, including compilation and Clippy.
- Calculator, Notes, Clock, Gallery and Update Agent changes are merged.
- No local Rust compiler, Cargo, GTK 4 development files, QEMU or KVM device were available in the audit environment. No local compile, UI launch or screenshot is claimed.

## Release gate

Ready Apps must not be described as complete or included as a finished default application bundle until:
1. the full workspace CI is green on the exact release commit;
2. package recipes build reproducibly on Arch and packages are signed;
3. each app passes runtime and accessibility checks in Plasma;
4. destructive/data-loss and malformed-file paths are tested;
5. the catalog's package versions and minimum OS versions match published signed artifacts.


## 2026-12-29 — Rust suite expansion audit

**Scope:** New work on branch `feat/ready-app-suite-phase1`. This is a source review, not a release sign-off.

### New source components
- `crates/readyos-system`: read-only Linux system snapshot (memory and load average) with advisory recommendations. It does not perform tuning actions.
- `apps/ready-cli`: read-only `ready status`, `ready doctor`, `ready version` and help commands.
- `apps/ready-optimizer`: GTK report view over the shared read-only system snapshot.
- `crates/ready-installer-core`: read-only `lsblk` inventory, parser for machine-readable partition layouts and a conservative no-wipe planning function. It rejects removable/read-only/current-system disks, only accepts GPT plans, requires an existing recognizable ESP on populated disks, and reuses that ESP without formatting it.
- `apps/ready-installer`: read-only disk inventory view. It is not a full installer and has no partitioning, formatting, encryption execution, bootloader install or recovery executor.
- `apps/ready-gallery`: adds same-folder image navigation and a 64 MiB input cap. Preview decoding uses a bounded scaled GDK Pixbuf rather than allocating a full-size GTK texture.
- `apps/ready-chess`: local two-player legal chess moves via the `chess` crate, with move history, undo/restart and queen promotion in the current UI.
- `apps/ready-gaming-zone`: reads installed XDG desktop entries in the Game category and launches through GIO. It does not run shell commands or download external game installers.
- `apps/ready-app-store`: prototype source labels; all installation actions remain disabled because the Ready OS signed package repository is not available.
- `apps/ready-recorder`: explicit WAV capture through `pw-record`, with a visible recording indicator and SIGINT-based stop/finalization.
- `apps/ready-camera`: explicit PipeWire/GStreamer preview. It currently uses `autovideosink`, so the preview window is provided by GStreamer rather than embedded in the GTK window.

### Review findings and limitations
- All new components are source prototypes. They have not yet passed the current branch's complete CI in this audit entry.
- No local Rust compiler, GTK runtime, PipeWire session, camera, QEMU/KVM or Plasma GUI is available here. No local compilation, capture, camera preview, recording, disk operation or visual test is claimed.
- The installer has no destructive execution path. Its plan generator is not yet a full guided installer and requires more tests for disk topology, GPT edge cases, partition alignment, mountpoint discovery and recovery strategy before any executor is considered.
- App Store has no signed Ready OS package database, key rotation/revocation model or transaction backend; installation is disabled by design.
- Optimizer is advice-only; no process killing, service disabling, cache deletion or privileged tuning is implemented.
- Gallery scales the loaded image to a bounded preview and checks compressed file size, but runtime tests with malformed files and pathological image dimensions are still required.
- Gaming Zone relies on desktop-entry discovery and must be checked against hidden entries, duplicate IDs, Flatpak exports and launch failures in Plasma.
- Camera and Recorder need explicit device/portal permission handling, unplug/suspend/device-loss tests, and target-session validation. The current camera preview is not a full camera manager or video recorder.
- The workspace CI now includes GStreamer development headers. The runtime PipeWire GStreamer plugin is a separate Arch package dependency and is not yet integrated into the live ISO.

### Release gate
Do not merge these source prototypes as completed end-user applications until the exact PR head passes rustfmt, workspace tests, check, Clippy and desktop-entry validation; Arch package builds and licensing checks are complete; and the apps pass actual Plasma runtime/accessibility tests. Keep installer writes and App Store installs disabled until their separate safety/signature reviews are approved.


## 2026-12-29 — Ready Installer implementation follow-up

**Scope:** Rust GTK installation wizard and separate PolicyKit-authorized engine on PR #9. This entry supersedes the earlier "read-only installer UI" description for the current PR branch. It does not change the status of `readyos/main` or the published ISO.

### Implemented source path
- `crates/ready-installer-core/src/install.rs` adds validated install requests, typed disk-path confirmation, UEFI/GPT plan generation, partition geometry, existing EFI reuse rules, Archinstall configuration generation and user-credential serialization.
- `inspect_disk_layout` uses machine-readable `parted` output and `lsblk` mountpoint data. A failed `parted` inspection is treated as an unpartitioned disk only if `wipefs --no-act` reports no signatures.
- `apps/ready-installer/src/main.rs` is now a GTK wizard for disk/free-space selection, user/host identity, locale, keyboard, timezone, optional LUKS2, typed disk confirmation and install progress.
- `apps/ready-installer/src/bin/ready-installer-engine.rs` is a separate privileged executable. The UI requests it via `pkexec`; the helper validates the requester-owned private request file, re-inspects the exact target layout, checks block-device paths, prepares a selected free-space layout, creates Btrfs subvolumes and optionally LUKS2, then invokes Archinstall using `pre_mounted_config`.
- `resources/org.readyos.installer.policy` restricts the PolicyKit execution path to `/usr/bin/ready-installer-engine`.
- The Archinstall package set includes `cryptsetup` for the optional encrypted path. The default configuration uses GRUB, Linux, Plasma, SDDM, Dolphin, Konsole, NetworkManager, PipeWire/WirePlumber and the reviewed base utilities.

### Storage behavior and safety boundaries
- Only UEFI/GPT is supported. BIOS/MBR, RAID/LVM, multi-disk layouts, automatic partition shrinking and Secure Boot setup are not implemented.
- On a populated GPT disk, the user must select an exact, currently unallocated region. The installer does not resize or format Windows/NTFS or any other existing data partition.
- A sufficiently large, unmounted, FAT-recognized EFI System Partition is reused without formatting. If the existing ESP is too small, a new dedicated EFI partition is planned inside the selected free space; the older ESP remains untouched.
- A truly blank disk may receive a new GPT label only after the no-signature check and typed whole-disk confirmation. A disk with unknown signatures is rejected.
- The new Ready OS root is Btrfs with `@`, `@home`, `.snapshots`, `@log`, `@pkg` and `@recovery` subvolumes. The recovery subvolume resides on the same physical disk; it is not an external backup and does not protect against disk failure.
- Optional LUKS2 covers the new Ready OS root partition. The EFI partition remains unencrypted for UEFI boot.
- Passwords are not placed in process arguments. The helper hashes the user password before passing credentials to Archinstall; request files are mode 0600, scoped to the invoking PolicyKit UID and deleted after the helper reads them. Secret input pipes are closed explicitly so cryptsetup/OpenSSL can finish.
- The GUI remains unprivileged. The helper re-reads the device topology immediately before storage writes and refuses current-live-system, removable, read-only, mounted or changed-target disks.
- If installation fails after a partition has been created, the helper unmounts and closes the mapper but does not automatically delete partitions. It reports the failure and leaves recovery to a deliberate follow-up process.

### Validation status at this log entry
- Earlier CI run #81 failed only at rustfmt; the exact file/line diffs were applied.
- The latest branch runs #85 and #86 were cancelled by subsequent pushes before unit tests and workspace checks completed.
- The current exact branch head is scheduled as CI run #87 (ID `52520914499`); no success is claimed yet. Its checks must include formatting, catalog/desktop validation, unit tests, workspace check and Clippy.
- No local Cargo/GTK runtime, Arch live image, QEMU/KVM, EFI firmware or disposable disk is available in this editing session. No real partition, format, encryption, Archinstall transaction, GRUB install, VM boot or GUI screenshot has been executed.
- This installer source is not yet packaged into the Ready OS ISO, and `readyos/main` still has no supported installer. Do not treat PR #9 as a publicly installable distribution.

### Release blockers
1. Exact-head CI must pass formatting, unit tests, `cargo check` and Clippy; failures must be fixed and re-run.
2. Build an Arch package with a committed `Cargo.lock`; install the binary, desktop file and PolicyKit action in the live image.
3. Add the live ISO tool dependencies: Archinstall 4.5.x, parted/partprobe, util-linux, dosfstools, Btrfs tools, cryptsetup, OpenSSL and curl.
4. Test complete, successful and interrupted installs in disposable UEFI QEMU/KVM VMs: blank disk, Windows ESP + unallocated space, small existing ESP, invalid/unknown signatures, low space, encrypted root, mirror outage and process interruption.
5. Verify the installed target boots via GRUB, can unlock LUKS2, retains existing Windows partitions and has working networking/desktop services.
6. Implement backup and actual recovery strategy separately. A same-disk Btrfs subvolume must not be presented as a backup.
7. Only then change the installation status in the main distribution repository or call the ISO installable.
