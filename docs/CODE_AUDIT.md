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
- Notes final indentation correction: `28ac6cd0ed888daedb742727dd969c754307aefb`

An intermediate Notes formatting commit (`1e9b72efc4e681a89dd012b4539c5f553a53ebc1`) was superseded by the final correction above. No post-correction CI run or successful status check was returned during this audit. The corrections must therefore be treated as **unverified** until the workflow is run on the resulting head commit.

## Workspace and release blockers

| Area | Finding | Severity | Required work |
|---|---|---:|---|
| Dependency reproducibility | The workspace has no committed `Cargo.lock`. | High | Generate and commit a lockfile from the supported Arch toolchain; review dependency updates deliberately. |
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
- The `±` button toggles the sign at the beginning of the entire expression. For example, on `12+3` it changes the expression to `-12+3`, not `12-3`. This is a functional bug.
- After `=`, entering a digit appends it to the previous result instead of starting a new expression. A normal calculator needs an explicit “result just shown” input state.
- Output formatting is limited to ten fractional decimal places and can round results without indicating that precision was lost.
- The parser has no explicit input-length limit. Add one before considering untrusted or keyboard-entered input.
- Required work: isolate the current operand sign logic; model post-equals input; add tests for sequential calculations, leading zeroes, repeated decimal points and long expressions; decide and document precision behavior.

### Ready Gallery — `apps/ready-gallery/src/main.rs`

- The current implementation opens one local image and places it in a GTK Picture. It is a basic preview, not yet a full gallery/viewer.
- The UI calls `Picture::set_file` without a tested decode/error path. A corrupt, unsupported or oversized file can leave an empty preview with no useful explanation.
- The unit test duplicates an extension list, while production filtering is based on MIME types. The test does not exercise the production filter and may pass even if the actual chooser filter is wrong.
- No zoom, rotate, next/previous navigation, directory browsing, EXIF orientation behavior or save/export path is implemented.
- Required work: move supported MIME/type policy into testable shared code; validate loading errors; impose sensible resource limits; test large, malformed and unusual-format images.

### Ready Notes — `apps/ready-notes/src/main.rs`

- The Open and New actions can replace or clear the current buffer without warning. Unsaved text can be lost. This is a **high-priority data-loss bug**.
- Saving uses `fs::write` directly on the destination. It truncates the target before the write completes; an interrupted write can leave a partial file. Use a same-directory temporary file, sync it, then atomically rename it.
- `read_note` checks metadata and then reads the entire file. The size check has a time-of-check/time-of-use gap. Enforce the limit while reading, not only before reading.
- The function accepts `&PathBuf` rather than `&Path`; prefer the more general borrowed path type.
- The test uses a fixed filename in the shared temporary directory, which can collide with another test process.
- Tests do not yet cover oversize files, invalid UTF-8, atomic-save failures or dirty-buffer confirmation.
- Required work: add dirty-state tracking and confirmation; implement bounded reads and atomic writes; use unique test paths; test failure and recovery cases.

### Ready Clock — `apps/ready-clock/src/main.rs`

- The stopwatch uses `Instant`, which is appropriate for elapsed-time measurement and avoids wall-clock changes affecting the stopwatch.
- One 100 ms timer updates both the wall clock and stopwatch. The clock display only needs a one-second update; the 100 ms wake-up is unnecessary when the stopwatch is stopped.
- Alarms and countdown timers are not implemented although they are part of the planned clock application scope.
- Required work: separate the wall-clock refresh cadence from a running stopwatch; add timer/alarm behavior only with persistence, notification and suspend/resume tests.

### Ready OS Update Agent — `apps/readyos-update-agent/src/main.rs`

- The agent checks Arch package updates through `checkupdates`, shows a notification and a StatusNotifier item, and offers a user-initiated full `pacman -Syu` in Konsole. It does not collect or store the user's password.
- It is not currently packaged, installed in the ISO, or accompanied by a verified systemd/autostart integration. `pacman-contrib` is not present in the current live package list, so the required `checkupdates` executable is not guaranteed to exist.
- It only checks Arch package updates. It does not check Ready OS release manifests, signed Ready OS repositories, app minimum-version constraints or major/minor OS releases.
- Persistent state stores only a count. On restart, a saved count of zero is indistinguishable from “never checked”, so the tray can incorrectly show “checking updates”.
- Notifications are triggered only when the count increases. A changed set of available package versions with the same count can be missed.
- State falls back to `/tmp` if neither `XDG_STATE_HOME` nor `HOME` is set; state writes are not atomic.
- External commands have no timeout. A blocked NetworkManager or pacman-contrib command can stall the event loop.
- The post-update follow-up timer starts after the terminal is spawned, not after the update process exits. It can check while the update is still running.
- Required work: define secure state behavior; store package identities and last-check status; use atomic state writes; add command timeouts; wait for the user-initiated transaction to finish before checking again; package and integrate it; implement signed Ready OS release checking separately.

## Shared UI — `crates/readyos-ui`

- The CSS defines one hard-coded dark palette. It does not follow a light system palette or a user-selected wallpaper-derived accent.
- The current title, calculator display and clock typography are relatively large compared with the owner's compact/minimal desktop direction.
- No contrast, high-DPI, text scaling, reduced-motion or light-theme visual regression tests are present.
- Required work: centralize semantic design tokens, support dark/light palettes and user accent selection, then validate real screenshots rather than treating a passing CSS parser as a visual test.

## CI and local verification status

The workflow `.github/workflows/apps-ci.yml` is correctly structured to run formatting, catalog/desktop-entry validation, unit tests, compilation and Clippy. However:
- Run 20 stopped at formatting, so later steps were skipped.
- The formatting source changes listed above have not been verified by a subsequent green run.
- No local Rust compiler, Cargo, GTK 4 development files, QEMU or KVM device were available in the audit environment. No local compile, UI launch or screenshot is claimed.

## Release gate

Ready Apps must not be described as complete or included as a finished default application bundle until:
1. the full workspace CI is green on the exact release commit;
2. package recipes build reproducibly on Arch and packages are signed;
3. each app passes runtime and accessibility checks in Plasma;
4. destructive/data-loss and malformed-file paths are tested;
5. the catalog's package versions and minimum OS versions match published signed artifacts.
