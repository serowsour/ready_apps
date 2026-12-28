use ksni::{Status, Tray, TrayMethods, menu::StandardItem};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    fs::OpenOptions,
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    process::Command,
    sync::mpsc,
    time::{Instant, sleep_until, timeout},
};

const AUTOMATIC_CHECK_INTERVAL: Duration = Duration::from_secs(12 * 60 * 60);
const INITIAL_CHECK_DELAY: Duration = Duration::from_secs(75);
const FOLLOW_UP_CHECK_DELAY: Duration = Duration::from_secs(75);
const NETWORK_COMMAND_TIMEOUT: Duration = Duration::from_secs(8);
const CHECK_COMMAND_TIMEOUT: Duration = Duration::from_secs(45);
const NOTIFICATION_TIMEOUT: Duration = Duration::from_secs(5);
static STATE_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
enum TrayAction {
    CheckNow,
    ReviewAndInstall,
    UpgradeFinished,
}

#[derive(Clone)]
struct UpdateTray {
    pending_count: usize,
    checked: bool,
    action_tx: mpsc::UnboundedSender<TrayAction>,
}

impl UpdateTray {
    fn set_result(&mut self, count: usize) {
        self.pending_count = count;
        self.checked = true;
    }
}

impl Tray for UpdateTray {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "readyos-update-agent".to_owned()
    }

    fn title(&self) -> String {
        if self.pending_count > 0 {
            format!("Ready OS — {} updates available", self.pending_count)
        } else if self.checked {
            "Ready OS — system is up to date".to_owned()
        } else {
            "Ready OS — checking updates".to_owned()
        }
    }

    fn icon_name(&self) -> String {
        "readyos-update-center".to_owned()
    }

    fn status(&self) -> Status {
        if self.pending_count > 0 {
            Status::NeedsAttention
        } else if self.checked {
            Status::Passive
        } else {
            Status::Active
        }
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let check = StandardItem {
            label: "Check for updates now".into(),
            icon_name: "view-refresh".into(),
            activate: Box::new(|this: &mut Self, _| {
                let _ = this.action_tx.send(TrayAction::CheckNow);
            }),
            ..Default::default()
        };

        let mut items: Vec<ksni::MenuItem<Self>> = vec![check.into()];

        if self.pending_count > 0 {
            let review = StandardItem {
                label: format!("Review and install {} updates…", self.pending_count),
                icon_name: "system-software-update".into(),
                activate: Box::new(|this: &mut Self, _| {
                    let _ = this.action_tx.send(TrayAction::ReviewAndInstall);
                }),
                ..Default::default()
            };
            items.push(review.into());
        }

        items
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct StoredState {
    last_pending_count: usize,
    last_pending_packages: Vec<String>,
    last_check_epoch: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CheckOutcome {
    Available(Vec<String>),
    NoUpdates,
    SkippedMetered,
    Failed(String),
}

fn parse_checkupdates(exit_code: Option<i32>, stdout: &str) -> CheckOutcome {
    let mut packages: Vec<String> = stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    packages.sort_unstable();

    match exit_code {
        Some(0) if !packages.is_empty() => CheckOutcome::Available(packages),
        Some(0) | Some(2) => CheckOutcome::NoUpdates,
        Some(code) => CheckOutcome::Failed(format!("checkupdates exited with status {code}")),
        None => CheckOutcome::Failed("checkupdates did not return an exit status".to_owned()),
    }
}

fn state_path() -> Option<PathBuf> {
    env::var_os("XDG_STATE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local/state"))
        })
        .map(|base| base.join("readyos").join("update-agent.json"))
}

fn load_state() -> StoredState {
    let Some(path) = state_path() else {
        return StoredState::default();
    };
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save_state(state: &StoredState) {
    let Some(path) = state_path() else {
        eprintln!(
            "Ready OS Update Agent: no user state directory is available; state was not saved."
        );
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };

    if let Err(error) = fs::create_dir_all(parent) {
        eprintln!("Ready OS Update Agent: cannot create state directory: {error}");
        return;
    }

    let bytes = match serde_json::to_vec_pretty(state) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("Ready OS Update Agent: cannot serialise state: {error}");
            return;
        }
    };

    let sequence = STATE_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary_path = parent.join(format!(
        ".update-agent-{}-{sequence}.tmp",
        std::process::id()
    ));

    let result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary_path)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary_path, &path)?;
        Ok(())
    })();

    if let Err(error) = result {
        let _ = fs::remove_file(&temporary_path);
        eprintln!("Ready OS Update Agent: cannot save state atomically: {error}");
    }
}

fn current_epoch_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn package_snapshot_changed(state: &StoredState, packages: &[String]) -> bool {
    !packages.is_empty() && state.last_pending_packages.as_slice() != packages
}

async fn known_unmetered_connection() -> bool {
    let mut command = Command::new("nmcli");
    command
        .kill_on_drop(true)
        .args(["-g", "GENERAL.METERED", "device", "show"]);
    let output = timeout(NETWORK_COMMAND_TIMEOUT, command.output()).await;

    let Ok(Ok(output)) = output else {
        return false;
    };
    if !output.status.success() {
        return false;
    }

    let metered_output = String::from_utf8_lossy(&output.stdout);
    let values: Vec<&str> = metered_output
        .lines()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .collect();

    !values.is_empty() && values.iter().all(|value| *value == "no")
}

async fn run_check(manual: bool) -> CheckOutcome {
    if !manual && !known_unmetered_connection().await {
        return CheckOutcome::SkippedMetered;
    }

    let mut command = Command::new("checkupdates");
    command.kill_on_drop(true).arg("--nocolor");
    match timeout(CHECK_COMMAND_TIMEOUT, command.output()).await {
        Ok(Ok(output)) => parse_checkupdates(
            output.status.code(),
            &String::from_utf8_lossy(&output.stdout),
        ),
        Ok(Err(error)) => CheckOutcome::Failed(format!(
            "Could not run checkupdates. Install pacman-contrib: {error}"
        )),
        Err(_) => CheckOutcome::Failed(format!(
            "checkupdates did not finish within {} seconds.",
            CHECK_COMMAND_TIMEOUT.as_secs()
        )),
    }
}

async fn show_notification(count: usize) {
    let message = format!(
        "{count} package update(s) are available. Dismissing this notification will not clear the Ready OS tray indicator."
    );

    let mut command = Command::new("notify-send");
    command
        .kill_on_drop(true)
        .arg("--app-name=Ready OS")
        .arg("--icon=readyos-update-center")
        .arg("--expire-time=12000")
        .arg("Ready OS updates available")
        .arg(message);
    match timeout(NOTIFICATION_TIMEOUT, command.status()).await {
        Ok(Ok(status)) if status.success() => {}
        Ok(Ok(status)) => eprintln!("Ready OS Update Agent: notify-send returned {status}"),
        Ok(Err(error)) => eprintln!("Ready OS Update Agent: could not send notification: {error}"),
        Err(_) => eprintln!("Ready OS Update Agent: notification command timed out."),
    }
}

fn open_full_upgrade_terminal(completion_tx: mpsc::UnboundedSender<TrayAction>) -> bool {
    // User-initiated fallback until Ready CLI and the graphical Update Center
    // are implemented. sudo prompts in the terminal; this process never
    // collects, stores or pipes a password.
    match Command::new("konsole")
        .args(["--separate", "-e", "sudo", "pacman", "-Syu"])
        .spawn()
    {
        Ok(mut child) => {
            tokio::spawn(async move {
                match child.wait().await {
                    Ok(status) if status.success() => {}
                    Ok(status) => eprintln!(
                        "Ready OS Update Agent: the full system update exited with {status}."
                    ),
                    Err(error) => eprintln!(
                        "Ready OS Update Agent: could not monitor the update terminal: {error}"
                    ),
                }
                let _ = completion_tx.send(TrayAction::UpgradeFinished);
            });
            true
        }
        Err(error) => {
            eprintln!("Ready OS Update Agent: could not open Konsole: {error}");
            false
        }
    }
}

async fn apply_outcome(
    handle: &ksni::Handle<UpdateTray>,
    stored: &mut StoredState,
    outcome: CheckOutcome,
) {
    match outcome {
        CheckOutcome::Available(packages) => {
            let count = packages.len();
            if package_snapshot_changed(stored, &packages) {
                show_notification(count).await;
            }
            stored.last_pending_count = count;
            stored.last_pending_packages = packages;
            stored.last_check_epoch = Some(current_epoch_seconds());
            save_state(stored);
            let _ = handle.update(|tray| tray.set_result(count)).await;
        }
        CheckOutcome::NoUpdates => {
            stored.last_pending_count = 0;
            stored.last_pending_packages.clear();
            stored.last_check_epoch = Some(current_epoch_seconds());
            save_state(stored);
            let _ = handle.update(|tray| tray.set_result(0)).await;
        }
        CheckOutcome::SkippedMetered => {
            eprintln!(
                "Ready OS Update Agent: automatic check skipped because the connection is metered or NetworkManager could not confirm an unmetered connection."
            );
        }
        CheckOutcome::Failed(message) => {
            eprintln!("Ready OS Update Agent: {message}");
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (action_tx, mut action_rx) = mpsc::unbounded_channel();
    let stored = load_state();
    let completion_tx = action_tx.clone();
    let tray = UpdateTray {
        pending_count: stored.last_pending_count,
        checked: stored.last_check_epoch.is_some(),
        action_tx,
    };

    let handle = tray.spawn().await?;
    let mut stored = stored;
    let mut next_automatic_check = Instant::now() + INITIAL_CHECK_DELAY;
    let mut upgrade_in_progress = false;

    loop {
        tokio::select! {
            _ = sleep_until(next_automatic_check) => {
                if upgrade_in_progress {
                    next_automatic_check = Instant::now() + AUTOMATIC_CHECK_INTERVAL;
                } else {
                    apply_outcome(&handle, &mut stored, run_check(false).await).await;
                    next_automatic_check = Instant::now() + AUTOMATIC_CHECK_INTERVAL;
                }
            }
            action = action_rx.recv() => {
                match action {
                    Some(TrayAction::CheckNow) => {
                        if !upgrade_in_progress {
                            apply_outcome(&handle, &mut stored, run_check(true).await).await;
                            next_automatic_check = Instant::now() + AUTOMATIC_CHECK_INTERVAL;
                        } else {
                            eprintln!("Ready OS Update Agent: a system update is already running.");
                        }
                    }
                    Some(TrayAction::ReviewAndInstall) => {
                        if !upgrade_in_progress
                            && open_full_upgrade_terminal(completion_tx.clone())
                        {
                            upgrade_in_progress = true;
                            next_automatic_check = Instant::now() + AUTOMATIC_CHECK_INTERVAL;
                        }
                    }
                    Some(TrayAction::UpgradeFinished) => {
                        upgrade_in_progress = false;
                        next_automatic_check = Instant::now() + FOLLOW_UP_CHECK_DELAY;
                    }
                    None => break,
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{CheckOutcome, StoredState, package_snapshot_changed, parse_checkupdates};

    #[test]
    fn parses_available_updates() {
        let result = parse_checkupdates(
            Some(0),
            "linux 6.12.1-1 -> 6.12.2-1\nplasma-desktop 6.6.1-1 -> 6.6.2-1\n",
        );
        assert_eq!(
            result,
            CheckOutcome::Available(vec![
                "linux 6.12.1-1 -> 6.12.2-1".to_owned(),
                "plasma-desktop 6.6.1-1 -> 6.6.2-1".to_owned(),
            ])
        );
    }

    #[test]
    fn exit_code_two_means_no_updates() {
        assert_eq!(parse_checkupdates(Some(2), ""), CheckOutcome::NoUpdates);
    }

    #[test]
    fn empty_success_means_no_updates() {
        assert_eq!(parse_checkupdates(Some(0), ""), CheckOutcome::NoUpdates);
    }

    #[test]
    fn failure_does_not_claim_system_is_current() {
        assert!(matches!(
            parse_checkupdates(Some(1), "network error"),
            CheckOutcome::Failed(_)
        ));
    }

    #[test]
    fn package_snapshot_detects_changed_packages_even_when_count_is_unchanged() {
        let state = StoredState {
            last_pending_count: 1,
            last_pending_packages: vec!["linux 1 -> 2".to_owned()],
            last_check_epoch: Some(1),
        };
        assert!(package_snapshot_changed(
            &state,
            &["plasma 1 -> 2".to_owned()]
        ));
    }

    #[test]
    fn package_snapshot_does_not_repeat_the_same_notification() {
        let packages = vec!["linux 1 -> 2".to_owned()];
        let state = StoredState {
            last_pending_count: 1,
            last_pending_packages: packages.clone(),
            last_check_epoch: Some(1),
        };
        assert!(!package_snapshot_changed(&state, &packages));
    }

    #[test]
    fn legacy_state_without_snapshot_fields_remains_readable() {
        let state: StoredState = serde_json::from_str(r#"{ "last_pending_count": 2 }"#).unwrap();
        assert_eq!(state.last_pending_count, 2);
        assert!(state.last_pending_packages.is_empty());
        assert_eq!(state.last_check_epoch, None);
    }
}
