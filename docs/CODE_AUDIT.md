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
- **Fixed and merged:** PR #2 (`4de88aff9c97f5cb2982b01de66b6376cca6466e`, merge commit `8d615a7ceb04e73ac75375fd63b13ce6e0156fab`) now toggles the current operand sign, handles a final parenthesized operand, prevents repeated decimal points in the current token, and starts a fresh expression for a digit/dot/open-parenthesis after equals.
- Added tests for sign toggling and expressions such as `12--3`.
- The PR head CI run 30 (ID `52390017952`) passed formatting, catalog validation, desktop entries, tests, compilation and Clippy.
- Remaining: output formatting is limited to ten fractional decimal places and can round without indicating precision loss; no explicit expression-length limit. Expand tests for repeated calculations, leading zeroes, exponent/overflow and long expressions before release.

### Ready Gallery — `apps/ready-gallery/src/main.rs`

- The current implementation opens one local image and places it in a GTK Picture. It is a basic preview, not yet a full gallery/viewer.
- The UI calls `Picture::set_file` without a tested decode/error path. A corrupt, unsupported or oversized file can leave an empty preview with no useful explanation.
- The unit test duplicates an extension list, while production filtering is based on MIME types. The test does not exercise the production filter and may pass even if the actual chooser filter is wrong.
- No zoom, rotate, next/previous navigation, directory browsing, EXIF orientation behavior or save/export path is implemented.
- Required work: move supported MIME/type policy into testable shared code; validate loading errors; impose sensible resource limits; test large, malformed and unusual-format images.

### Ready Notes — `apps/ready-notes/src/main.rs`

- **Fixed and merged:** PR #1 (`95b7071f4863e8b15eebbcefde9f8008a5942b61`, merge commit `bdd27d1cb5839e1351f1c73ec0bb200ea256de99)) tracks unsaved edits and asks before New/Open discard them.
- Reads are now bounded while streaming bytes, invalid UTF-8 is rejected explicitly, and saves use a same-directory temporary file, `sync_all`, then rename.
- Tests cover oversized input, invalid UTF-8 and successful replacement. Temporary test names are process-specific.
- PR head CI run 31 (ID `52390144676`) passed formatting, catalog validation, desktop entries, unit tests, workspace compilation and Clippy.
- Remaining: add tests for failed write/rename cleanup, dirty-buffer dialog responses and permission preservation when replacing an existing file.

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

The workflow `.github/workflows/apps-ci.yml` runs formatting, catalog/desktop-entry validation, unit tests, compilation and Clippy.
- Run 20 (ID `52387846292`) was a historical formatting-only failure; later corrections were checked by run 24.
- Calculator PR #2 head run 30 and Notes PR #1 head run 31 both passed all six workspace stages, including compilation and Clippy.
- Post-merge runs 32/33 were started on the merged default branch; run 32 was cancelled by subsequent pushes after the PR-head run had already passed. Run 33 is the post-merge Notes run.
- No local Rust compiler, Cargo, GTK 4 development files, QEMU or KVM device were available in the audit environment. No local compile, UI launch or screenshot is claimed.

## Release gate

Ready Apps must not be described as complete or included as a finished default application bundle until:
1. the full workspace CI is green on the exact release commit;
2. package recipes build reproducibly on Arch and packages are signed;
3. each app passes runtime and accessibility checks in Plasma;
4. destructive/data-loss and malformed-file paths are tested;
5. the catalog's package versions and minimum OS versions match published signed artifacts.
