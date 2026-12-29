# Ready OS Applications

This repository is the source of truth for first-party Ready OS applications and shared Rust components.

## Repository responsibilities

- Application source code, tests and resources.
- Shared GTK 4 UI integration.
- Application catalog and minimum supported Ready OS version.
- Package metadata and build instructions.
- CI for formatting, tests, compilation and static analysis.

The main distribution repository, `readyos`, owns the Archiso profile and desktop integration. The `readyupdates` repository is intended to publish built, signed packages. The `ready` repository contains public release manifests and website content.

## Workspace and desktop integration

The Cargo workspace is at the repository root. Native desktop applications use Rust and GTK 4. On Ready OS, the GTK layer inherits the active system theme so KDE Breeze controls widget appearance and system icons. Do not introduce a second custom theme or window-decoration system.

Use the native platform facilities where possible: GIO desktop application metadata, PipeWire, GStreamer, KDE portals, and direct process APIs with fixed argument arrays. Do not construct shell commands from user or catalogue input. Keep UI processes unprivileged; privileged system work belongs in narrowly scoped helpers with explicit PolicyKit authorization.

## Implemented source prototypes

| Component | Current scope | Important limitation |
|---|---|---|
| Ready Capture | Rust GTK launcher for Spectacle full-screen, active-window and region capture | Requires Plasma Wayland/X11 runtime verification |
| Ready Gallery | Local image preview, same-folder navigation, 64 MiB input cap and scaled preview | No zoom/edit/export/EXIF support; decoder hardening still needs runtime tests |
| Ready CLI (`ready`) | Read-only system status and advisory diagnostics | No privileged package, service or disk commands |
| Ready Optimizer | GTK view for read-only health checks and suggestions | No tuning actions, process termination or service changes |
| Ready Installer | Rust GTK installation wizard, disk revalidation, GPT/free-space planning, Btrfs creation, optional LUKS2, Archinstall pre-mounted system deployment and GRUB UEFI setup | Prototype only; not yet packaged into the ISO or validated by disposable-VM installation tests |
| Ready Chess | Offline two-player chess with legal move checks, undo/restart and queen promotion | No computer opponent or online play |
| Ready App Store | Trust-source explainer and catalogue shell | All installation is disabled until a signed Ready OS repository and transaction backend exist |
| Ready Gaming Zone | Launches a restricted set of already-installed board, puzzle and educational games | Does not install/download games or launch arbitrary catalogue entries |
| Ready Recorder | Explicit user-initiated PipeWire WAV recording | Needs live PipeWire/device-loss tests |
| Ready Camera | Explicit PipeWire/GStreamer camera preview | Needs camera portal permissions, device selection and Plasma runtime tests |

The catalog is `apps/catalog.json`. `prototype`, `planned` and `coming-soon` are deliberately different states. A source folder or passing compile check does not mean an app is packaged, signed, installed in the ISO or release-ready.

## Ready Installer: supported prototype path

Ready Installer is intended to install Ready OS onto the PC. The current source prototype is deliberately limited to UEFI/GPT installations:

- On an existing GPT disk it accepts only a freshly discovered, exact unallocated region. It does not shrink Windows/NTFS or other existing partitions.
- It reuses a sufficiently large, unmounted EFI System Partition without formatting it. If the existing ESP is too small, it plans a dedicated ESP inside the selected free space and leaves the old one untouched.
- On a genuinely blank disk it creates a GPT table, a new FAT32 EFI partition and a Btrfs root partition, but only after explicit target-disk confirmation and a second check that no disk signatures are present.
- The Btrfs root uses `@`, `@home`, `@snapshots`, `@log`, `@pkg` and `@recovery` subvolumes. The recovery subvolume lives on the same physical disk; it is not an external backup and cannot protect against disk failure.
- Optional LUKS2 encryption protects the newly created Ready OS root partition. The EFI partition remains unencrypted for UEFI boot.
- A separate PolicyKit-authorized Rust engine handles storage changes. The GUI is not run as root. The engine re-reads the exact disk layout before writing and refuses removable, read-only, mounted or current-live-system disks.
- Archinstall 4.5.x installs the Arch base and reviewed package set into the pre-mounted target. Its automatic Best Effort/default layout is not used, because that mode wipes disk data.

The first release gate covers UEFI/GPT and selected free space only. BIOS/MBR, automatic shrinking, RAID/LVM, multi-disk layouts, Secure Boot, Windows boot-entry discovery, network recovery and unattended installs are not currently supported. The implementation is not yet a supported installer until the exact PR head passes CI and the installation flow is tested in disposable UEFI QEMU/KVM VMs. The app and privileged helper are not yet integrated into the Ready OS ISO.

## Still planned

The intended first-party family also includes Ready Touch, Input Recovery, Layout Studio, Credits, Help and Cards. Those remain planned and must not be presented as implemented. A separate optimization manager with explicit reversible actions, signed App Store repository, camera permission integration, multimedia recording, gaming integrations and the full default app bundle require further milestones.

## Build and test

On an Arch Linux development machine with GTK 4, GStreamer development packages and the required system headers installed:

```bash
cargo fmt --all -- --check
cargo test --workspace --all-targets
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
```

The CI workflow installs GTK and GStreamer development headers. Runtime applications also require their actual system services and GStreamer plugins. For the camera preview, Arch's `gst-plugin-pipewire` package provides the PipeWire GStreamer element. For audio capture, `pw-record` is part of PipeWire's command-line tools.

Before package publication, every application must be opened in a Plasma 6 session and tested with keyboard navigation, accessibility, high-DPI scaling, file/device handling, reduced motion and error paths. Installer disk operations must pass the disposable-VM matrix, and App Store installations must stay disabled until repository signatures, key handling and transaction recovery are reviewed.
