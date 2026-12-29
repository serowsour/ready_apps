use ready_installer_core::{
    DiskLayout, InstallRequest, PartitionPlan, ReadyOsInstallPlan, TARGET_MOUNTPOINT,
    archinstall_config, archinstall_credentials, build_readyos_install_plan, inspect_devices,
    inspect_disk_layout,
};
use std::{
    env, fs,
    fs::OpenOptions,
    io::{Read, Write},
    os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::Builder;
use zeroize::{Zeroize, Zeroizing};

const ARCHINSTALL_COMPAT: &str = "4.5";
const ROOT_MAPPER: &str = "readyos-root";
const MIRROR_PROBE: &str = "https://geo.mirror.pkgbuild.com/core/os/x86_64/core.db";

fn main() {
    if let Err(error) = run() {
        eprintln!("INSTALLATION ERROR: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    // SAFETY: geteuid has no preconditions and only reads the effective UID.\n    if unsafe { libc::geteuid() } != 0 {
        return Err("The installer engine must be launched through PolicyKit.".to_owned());
    }

    let request_path = parse_request_argument()?;
    let mut request = read_secure_request(&request_path)?;
    let _ = fs::remove_file(&request_path);

    request.validate().map_err(|error| error.to_string())?;

    println!("Checking the installation environment…");
    preflight()?;

    println!("Rechecking the selected disk…");
    let devices = inspect_devices().map_err(|error| error.to_string())?;
    let device = devices
        .iter()
        .find(|device| device.path == request.expected_layout.device)
        .ok_or_else(|| "The selected disk is no longer present.".to_owned())?;

    require_block_device(&device.path)?;

    if device.hosts_current_system || device.removable || device.read_only {
        return Err(
            "The disk became the live system disk, removable media or read-only.".to_owned(),
        );
    }

    let fresh_layout = inspect_disk_layout(device).map_err(|error| error.to_string())?;
    if fresh_layout != request.expected_layout {
        return Err(
            "The disk layout changed after selection. No changes were made; refresh the disk inventory and try again."
                .to_owned(),
        );
    }

    if fresh_layout
        .partitions
        .iter()
        .any(|partition| !partition.mounted_at.is_empty())
    {
        return Err(
            "One or more disk partitions are mounted. Unmount them and run the check again."
                .to_owned(),
        );
    }

    let mut plan = build_readyos_install_plan(&fresh_layout, &request.selected_space)
        .map_err(|error| error.to_string())?;

    if plan.create_gpt {
        ensure_blank_disk(&plan.device)?;
    }

    println!("Disk verified: {}", plan.device);
    println!("Preparing the layout without erasing other partitions…");

    let encrypted = request.is_encrypted();
    let result = (|| {
        create_partitions(&mut plan)?;
        format_and_mount(&plan, encrypted, request.encryption_passphrase.as_deref())?;

        println!("Creating the Ready OS configuration and installing the Arch base system…");
        run_archinstall(&request)?;

        println!("Configuring GRUB and initramfs for the Btrfs root…");
        configure_btrfs_boot(&plan.root.path, encrypted)?;

        println!(
            "Applying the Ready OS identity while keeping the Arch identifier for compatibility."
        );
        brand_installed_system()?;
        Ok::<(), String>(())
    })();

    cleanup_mounts(encrypted);
    request.password.zeroize();
    if let Some(passphrase) = request.encryption_passphrase.as_mut() {
        passphrase.zeroize();
    }

    result?;
    println!("INSTALLATION COMPLETE. You can restart the PC and remove the live media.");
    Ok(())
}

fn parse_request_argument() -> Result<PathBuf, String> {
    let mut args = env::args_os().skip(1);
    let flag = args
        .next()
        .ok_or_else(|| "Missing --request parameter.".to_owned())?;
    let path = args
        .next()
        .ok_or_else(|| "Missing request path.".to_owned())?;
    if flag != "--request" || args.next().is_some() {
        return Err(
            "Usage: ready-installer-engine --request /run/user/UID/readyos-install-….json"
                .to_owned(),
        );
    }
    Ok(PathBuf::from(path))
}

fn read_secure_request(path: &Path) -> Result<InstallRequest, String> {
    let requester = env::var("PKEXEC_UID")
        .map_err(|_| {
            "PolicyKit did not provide the user who requested the installation.".to_owned()
        })?
        .parse::<u32>()
        .map_err(|_| "Invalid PolicyKit user identifier.".to_owned())?;

    let expected_runtime_dir = PathBuf::from(format!("/run/user/{requester}"));
    if path.parent() != Some(expected_runtime_dir.as_path()) {
        return Err(
            "The request must be stored in the requesting user's private runtime directory."
                .to_owned(),
        );
    }
    let runtime_metadata = fs::symlink_metadata(&expected_runtime_dir)
        .map_err(|error| format!("Could not inspect the user's runtime directory: {error}"))?;
    if !runtime_metadata.file_type().is_dir()
        || runtime_metadata.uid() != requester
        || runtime_metadata.mode() & 0o077 != 0
    {
        return Err(
            "The user's runtime directory is not private or has invalid ownership.".to_owned(),
        );
    }

    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    if !file_name.starts_with("readyos-install-") {
        return Err("Invalid install request filename.".to_owned());
    }

    // Open the file without following symlinks, then validate the opened inode.
    // This avoids a symlink swap between a separate metadata check and read.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|error| format!("Could not safely open the install request: {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Could not verify the install request: {error}"))?;
    if !metadata.is_file() || metadata.len() > 128 * 1024 {
        return Err("Invalid install request file.".to_owned());
    }

    let mode = metadata.mode() & 0o777;
    if mode & 0o077 != 0 {
        return Err(
            "The install request contains private data but has unsafe permissions.".to_owned(),
        );
    }

    if metadata.uid() != requester {
        return Err(
            "The install request is not owned by the user who launched the installer.".to_owned(),
        );
    }

    // Unlink the secret-bearing request immediately. The open descriptor
    // remains readable, and even a later parse error leaves no pathname behind.
    fs::remove_file(path)
        .map_err(|error| format!("Could not remove the private request file: {error}"))?;

    let mut text = Zeroizing::new(String::new());
    file.take(128 * 1024 + 1)
        .read_to_string(&mut text)
        .map_err(|error| format!("Could not read the install request: {error}"))?;
    if text.len() > 128 * 1024 {
        return Err("The install request exceeds the permitted size.".to_owned());
    }

    serde_json::from_str(&text).map_err(|error| format!("Invalid install request: {error}"))
}

fn parse_metered_state(output: &str) -> Option<bool> {
    let states: Vec<_> = output.lines().map(str::trim).collect();
    if states.iter().any(|state| state.eq_ignore_ascii_case("yes")) {
        Some(true)
    } else if states.iter().any(|state| state.eq_ignore_ascii_case("no")) {
        Some(false)
    } else {
        None
    }
}

fn detect_metered_connection() -> Option<bool> {
    let output = Command::new("nmcli")
        .env("LC_ALL", "C")
        .args(["-g", "GENERAL.METERED", "device", "show"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_metered_state(&String::from_utf8_lossy(&output.stdout))
}

fn preflight() -> Result<(), String> {
    if !Path::new("/sys/firmware/efi").is_dir() {
        return Err("Ready OS Installer requires the ISO to be booted in UEFI mode. Restart the media using its UEFI boot entry.".to_owned());
    }

    for tool in [
        "pacman",
        "archinstall",
        "parted",
        "wipefs",
        "partprobe",
        "udevadm",
        "mkfs.fat",
        "mkfs.btrfs",
        "btrfs",
        "mount",
        "umount",
        "mountpoint",
        "cryptsetup",
        "openssl",
        "arch-chroot",
        "curl",
    ] {
        if !executable_exists(tool) {
            return Err(format!("Required component is missing: {tool}."));
        }
    }

    let version = command_output("pacman", &["-Q", "archinstall"])?;
    let package_version = version
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| "Unrecognized Archinstall version.".to_owned())?;
    let upstream_version = package_version.split('-').next().unwrap_or(package_version);
    if upstream_version != ARCHINSTALL_COMPAT && !upstream_version.starts_with("4.5.") {
        return Err(format!(
            "Unverified Archinstall version ({package_version}). This build requires {ARCHINSTALL_COMPAT}.x."
        ));
    }

    let status = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "12",
            "--output",
            "/dev/null",
            MIRROR_PROBE,
        ])
        .status()
        .map_err(|error| format!("Could not check the network connection: {error}"))?;
    if !status.success() {
        return Err(
            "Could not reach the Arch mirrors. Configure the network before modifying the disk."
                .to_owned(),
        );
    }

    match detect_metered_connection() {
        Some(true) => println!(
            "NetworkManager reports a metered connection. Explicit download consent has been recorded."
        ),
        Some(false) => println!("NetworkManager reports an unmetered connection."),
        None => println!(
            "Could not determine whether the connection is metered; explicit download consent is still required."
        ),
    }

    if Command::new("mountpoint")
        .args(["-q", TARGET_MOUNTPOINT])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
    {
        return Err(
            "The target directory is already a mount point. Restart the live system and try again."
                .to_owned(),
        );
    }

    Ok(())
}

fn executable_exists(name: &str) -> bool {
    env::var_os("PATH")
        .map(|paths| env::split_paths(&paths).any(|directory| directory.join(name).is_file()))
        .unwrap_or(false)
}

fn command_output(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("Could not start {program}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("{program} returned non-UTF-8 output."))
}

fn ensure_blank_disk(device: &str) -> Result<(), String> {
    let output = command_output(
        "wipefs",
        &["--no-act", "--noheadings", "--output", "TYPE", device],
    )?;
    if !output.trim().is_empty() {
        return Err(
            "The disk has no GPT table but still contains filesystem signatures or other data. Ready OS will not initialize it."
                .to_owned(),
        );
    }
    Ok(())
}

fn run_checked(program: &str, args: &[String]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("Could not start {program}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn bytes_argument(value: u64) -> String {
    format!("{value}B")
}

fn inclusive_partition_end(start: u64, size: u64) -> Result<u64, String> {
    if size == 0 {
        return Err("Invalid partition size.".to_owned());
    }
    start
        .checked_add(size - 1)
        .ok_or_else(|| "Invalid partition end boundary.".to_owned())
}

fn resolve_created_partition(
    layout: &DiskLayout,
    planned: &PartitionPlan,
    expect_esp: bool,
) -> Result<(u32, String), String> {
    let size_tolerance = layout.sector_size.max(512).saturating_mul(2);
    let matches: Vec<_> = layout
        .partitions
        .iter()
        .filter(|partition| {
            partition.start == planned.start_bytes
                && partition.size.abs_diff(planned.size_bytes) <= size_tolerance
                && (!expect_esp || partition.is_esp())
        })
        .collect();

    if matches.len() != 1 {
        return Err(format!(
            "Could not uniquely identify the expected Ready OS partition (start {} B, size {} B). No filesystem will be created.",
            planned.start_bytes, planned.size_bytes
        ));
    }

    Ok((matches[0].number, matches[0].path.clone()))
}

fn create_partitions(plan: &mut ReadyOsInstallPlan) -> Result<(), String> {
    if plan.create_gpt {
        run_checked(
            "parted",
            &[
                "--script".to_owned(),
                "--align".to_owned(),
                "optimal".to_owned(),
                plan.device.clone(),
                "mklabel".to_owned(),
                "gpt".to_owned(),
            ],
        )?;
    }

    if let Some(esp) = &plan.create_esp {
        let start = bytes_argument(esp.start_bytes);
        let end = bytes_argument(inclusive_partition_end(esp.start_bytes, esp.size_bytes)?);
        run_checked(
            "parted",
            &[
                "--script".to_owned(),
                "--align".to_owned(),
                "optimal".to_owned(),
                plan.device.clone(),
                "unit".to_owned(),
                "B".to_owned(),
                "mkpart".to_owned(),
                "primary".to_owned(),
                "fat32".to_owned(),
                start,
                end,
            ],
        )?;
        run_checked(
            "parted",
            &[
                "--script".to_owned(),
                plan.device.clone(),
                "set".to_owned(),
                esp.number.to_string(),
                "esp".to_owned(),
                "on".to_owned(),
            ],
        )?;
    }

    let root_start = bytes_argument(plan.root.start_bytes);
    let root_end = bytes_argument(inclusive_partition_end(
        plan.root.start_bytes,
        plan.root.size_bytes,
    )?);
    run_checked(
        "parted",
        &[
            "--script".to_owned(),
            "--align".to_owned(),
            "optimal".to_owned(),
            plan.device.clone(),
            "unit".to_owned(),
            "B".to_owned(),
            "mkpart".to_owned(),
            "primary".to_owned(),
            "btrfs".to_owned(),
            root_start,
            root_end,
        ],
    )?;

    run_checked("partprobe", &[plan.device.clone()])?;
    run_checked("udevadm", &["settle".to_owned()])?;

    let devices = inspect_devices().map_err(|error| error.to_string())?;
    let device = devices
        .iter()
        .find(|device| device.path == plan.device)
        .ok_or_else(|| "The disk disappeared after partition creation.".to_owned())?;
    let refreshed = inspect_disk_layout(device).map_err(|error| error.to_string())?;

    let (root_number, root_path) = resolve_created_partition(&refreshed, &plan.root, false)?;
    plan.root.number = root_number;
    plan.root.path = root_path;

    if let Some(esp) = plan.create_esp.as_mut() {
        let (esp_number, esp_path) = resolve_created_partition(&refreshed, esp, true)?;
        esp.number = esp_number;
        esp.path = esp_path;
    }

    require_block_device(&plan.root.path)
        .map_err(|_| "The new Ready OS partition did not appear as a block device.".to_owned())?;
    if let Some(esp) = &plan.create_esp {
        require_block_device(&esp.path)
            .map_err(|_| "The new EFI partition did not appear as a block device.".to_owned())?;
    }

    Ok(())
}

fn require_block_device(path: &str) -> Result<(), String> {
    let metadata =
        fs::metadata(path).map_err(|error| format!("Device unavailable {path}: {error}"))?;
    if !metadata.file_type().is_block_device() {
        return Err(format!("{path} is not a block device."));
    }
    Ok(())
}

fn run_with_secret(program: &str, args: &[&str], secret: &str) -> Result<String, String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start {program}: {error}"))?;

    {
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| format!("Private input is unavailable for {program}."))?;
        stdin
            .write_all(secret.as_bytes())
            .and_then(|_| stdin.write_all(b"\n"))
            .map_err(|error| format!("Could not send the key to {program}: {error}"))?;
        drop(stdin);
    }

    let output = child
        .wait_with_output()
        .map_err(|error| format!("Error while running {program}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "{program} failed. Check that the passphrase is valid and try again."
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn hash_password(password: &str) -> Result<String, String> {
    let mut random = [0_u8; 16];
    fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut random))
        .map_err(|error| format!("Could not generate the password salt: {error}"))?;
    let salt = random
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();

    let mut child = Command::new("openssl")
        .args(["passwd", "-6", "-salt", &salt, "-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start the password hash generator: {error}"))?;

    {
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Input hash non disponibile.".to_owned())?;
        stdin
            .write_all(password.as_bytes())
            .and_then(|_| stdin.write_all(b"\n"))
            .map_err(|error| format!("Could not create the password hash: {error}"))?;
        drop(stdin);
    }

    let output = child
        .wait_with_output()
        .map_err(|error| format!("Error while creating the password hash: {error}"))?;
    if !output.status.success() {
        return Err("OpenSSL could not generate the SHA-512 crypt hash.".to_owned());
    }
    let hash = String::from_utf8(output.stdout)
        .map_err(|_| "Password hash is not UTF-8.".to_owned())?
        .trim()
        .to_owned();
    if !hash.starts_with("$6$") {
        return Err("OpenSSL returned an incompatible password hash.".to_owned());
    }
    Ok(hash)
}

fn ensure_no_signatures(device: &str) -> Result<(), String> {
    let output = command_output(
        "wipefs",
        &["--no-act", "--noheadings", "--output", "TYPE", device],
    )?;
    if !output.trim().is_empty() {
        return Err(format!(
            "The new partition {device} still contains a filesystem signature; refusing to format it.",
        ));
    }
    Ok(())
}

fn format_and_mount(
    plan: &ReadyOsInstallPlan,
    encrypted: bool,
    encryption_passphrase: Option<&str>,
) -> Result<(), String> {
    if let Some(esp) = &plan.create_esp {
        ensure_no_signatures(&esp.path)?;
        run_checked(
            "mkfs.fat",
            &[
                "-F32".to_owned(),
                "-n".to_owned(),
                "READYBOOT".to_owned(),
                esp.path.clone(),
            ],
        )?;
    }

    ensure_no_signatures(&plan.root.path)?;
    let root_device = if let Some(passphrase) = encryption_passphrase {
        println!("Creating the LUKS2 volume on the new Ready OS partition only…");
        run_with_secret(
            "cryptsetup",
            &[
                "luksFormat",
                "--type",
                "luks2",
                "--batch-mode",
                "--key-file",
                "-",
                &plan.root.path,
            ],
            passphrase,
        )?;
        run_with_secret(
            "cryptsetup",
            &["open", "--key-file", "-", &plan.root.path, ROOT_MAPPER],
            passphrase,
        )?;
        format!("/dev/mapper/{ROOT_MAPPER}")
    } else {
        plan.root.path.clone()
    };

    run_checked(
        "mkfs.btrfs",
        &[
            "-f".to_owned(),
            "-L".to_owned(),
            "ReadyOS".to_owned(),
            root_device.clone(),
        ],
    )?;

    fs::create_dir_all(TARGET_MOUNTPOINT)
        .map_err(|error| format!("Could not create the mount point: {error}"))?;
    run_checked(
        "mount",
        &[
            "-o".to_owned(),
            "subvolid=5".to_owned(),
            root_device.clone(),
            TARGET_MOUNTPOINT.to_owned(),
        ],
    )?;

    for subvolume in ["@", "@home", "@snapshots", "@log", "@pkg", "@recovery"] {
        let path = format!("{TARGET_MOUNTPOINT}/{subvolume}");
        run_checked(
            "btrfs",
            &["subvolume".to_owned(), "create".to_owned(), path],
        )?;
    }

    run_checked("umount", &[TARGET_MOUNTPOINT.to_owned()])?;
    run_checked(
        "mount",
        &[
            "-o".to_owned(),
            "noatime,compress=zstd,subvol=@".to_owned(),
            root_device.clone(),
            TARGET_MOUNTPOINT.to_owned(),
        ],
    )?;

    for (subvolume, mountpoint) in [
        ("@home", "home"),
        ("@snapshots", ".snapshots"),
        ("@log", "var/log"),
        ("@pkg", "var/cache/pacman/pkg"),
        ("@recovery", "var/lib/readyos-recovery"),
    ] {
        let target = format!("{TARGET_MOUNTPOINT}/{mountpoint}");
        fs::create_dir_all(&target)
            .map_err(|error| format!("Could not create {target}: {error}"))?;
        run_checked(
            "mount",
            &[
                "-o".to_owned(),
                format!("noatime,compress=zstd,subvol={subvolume}"),
                root_device.clone(),
                target,
            ],
        )?;
    }

    let esp_path = plan
        .create_esp
        .as_ref()
        .map(|esp| esp.path.as_str())
        .or(plan.reuse_esp.as_deref())
        .ok_or_else(|| "EFI partition is not available in the plan.".to_owned())?;
    let boot_mount = format!("{TARGET_MOUNTPOINT}/boot");
    fs::create_dir_all(&boot_mount)
        .map_err(|error| format!("Could not create the EFI mount point: {error}"))?;
    run_checked(
        "mount",
        &[
            "-t".to_owned(),
            "vfat".to_owned(),
            "-o".to_owned(),
            "umask=0077".to_owned(),
            esp_path.to_owned(),
            boot_mount,
        ],
    )?;

    if encrypted && !Path::new(&format!("/dev/mapper/{ROOT_MAPPER}")).exists() {
        return Err("The encrypted volume was not activated.".to_owned());
    }

    Ok(())
}

fn run_archinstall(request: &InstallRequest) -> Result<(), String> {
    let config = archinstall_config(request).map_err(|error| error.to_string())?;
    let password_hash = hash_password(&request.password)?;
    let credentials = archinstall_credentials(&request.username, &password_hash)
        .map_err(|error| error.to_string())?;

    let directory = Builder::new()
        .prefix("readyos-install-")
        .tempdir_in("/run")
        .map_err(|error| format!("Could not create the private directory: {error}"))?;
    let config_path = directory.path().join("config.json");
    let creds_path = directory.path().join("credentials.json");

    write_private_json(&config_path, &config)?;
    write_private_json(&creds_path, &credentials)?;

    let status = Command::new("archinstall")
        .args([
            "--config",
            config_path
                .to_str()
                .ok_or_else(|| "Percorso configurazione non valido.".to_owned())?,
            "--creds",
            creds_path
                .to_str()
                .ok_or_else(|| "Percorso credenziali non valido.".to_owned())?,
            "--silent",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|error| format!("Could not start Archinstall: {error}"))?;

    if !status.success() {
        return Err(format!(
            "Archinstall exited with code {:?}. The disk will not be erased automatically.",
            status.code()
        ));
    }

    Ok(())
}

fn write_private_json(path: &Path, value: &serde_json::Value) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|error| format!("Could not serialize the configuration: {error}"))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not create a private configuration file: {error}"))?;
    file.write_all(&bytes)
        .map_err(|error| format!("Could not write the configuration: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("Could not sync the configuration: {error}"))
}

fn configure_btrfs_boot(root_partition: &str, encrypted: bool) -> Result<(), String> {
    let mut kernel_args = "rootfstype=btrfs rootflags=subvol=@".to_owned();

    if encrypted {
        let uuid = command_output("cryptsetup", &["luksUUID", root_partition])?;
        let uuid = uuid.trim();
        if uuid.is_empty()
            || !uuid
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        {
            return Err("Invalid encrypted volume UUID.".to_owned());
        }

        let mkinitcpio_path = Path::new(TARGET_MOUNTPOINT).join("etc/mkinitcpio.conf");
        let mkinitcpio = fs::read_to_string(&mkinitcpio_path)
            .map_err(|error| format!("Could not read mkinitcpio.conf: {error}"))?;
        let hooks_line = mkinitcpio
            .lines()
            .find(|line| line.trim_start().starts_with("HOOKS="))
            .ok_or_else(|| "Configurazione HOOKS di mkinitcpio non riconosciuta.".to_owned())?;

        let (new_hooks, luks_arguments) = if hooks_line.contains("systemd") {
            let new_hooks = if hooks_line
                .split_whitespace()
                .any(|hook| hook == "sd-encrypt")
            {
                hooks_line.to_owned()
            } else if hooks_line.contains("filesystems") {
                hooks_line.replacen("filesystems", "sd-encrypt filesystems", 1)
            } else {
                return Err("Non trovo l'hook filesystems per inserire sd-encrypt.".to_owned());
            };
            (new_hooks, format!("rd.luks.name=UUID={uuid}={ROOT_MAPPER}"))
        } else if hooks_line.contains("udev") {
            let new_hooks = if hooks_line.split_whitespace().any(|hook| hook == "encrypt") {
                hooks_line.to_owned()
            } else if hooks_line.contains("block") {
                hooks_line.replacen("block", "block encrypt", 1)
            } else {
                return Err("Non trovo l'hook block per inserire encrypt.".to_owned());
            };
            (new_hooks, format!("cryptdevice=UUID={uuid}:{ROOT_MAPPER}"))
        } else {
            return Err(
                "The initramfs hooks use neither systemd nor udev; this LUKS configuration is unsupported."
                    .to_owned(),
            );
        };

        let updated = mkinitcpio.replacen(hooks_line, &new_hooks, 1);
        fs::write(&mkinitcpio_path, updated)
            .map_err(|error| format!("Could not update mkinitcpio.conf: {error}"))?;

        kernel_args = format!("{luks_arguments} root=/dev/mapper/{ROOT_MAPPER} {kernel_args}");
    }

    let grub_path = Path::new(TARGET_MOUNTPOINT).join("etc/default/grub");
    let grub = fs::read_to_string(&grub_path)
        .map_err(|error| format!("Could not read the GRUB configuration: {error}"))?;
    let assignment = format!("GRUB_CMDLINE_LINUX=\"{kernel_args}\"");
    let mut replaced = false;
    let mut lines = Vec::new();
    for line in grub.lines() {
        if line.trim_start().starts_with("GRUB_CMDLINE_LINUX=") {
            lines.push(assignment.clone());
            replaced = true;
        } else {
            lines.push(line.to_owned());
        }
    }
    if !replaced {
        lines.push(assignment);
    }
    fs::write(&grub_path, lines.join("\n") + "\n")
        .map_err(|error| format!("Could not update GRUB: {error}"))?;

    if encrypted {
        run_checked(
            "arch-chroot",
            &[
                TARGET_MOUNTPOINT.to_owned(),
                "mkinitcpio".to_owned(),
                "-P".to_owned(),
            ],
        )?;
    }
    run_checked(
        "arch-chroot",
        &[
            TARGET_MOUNTPOINT.to_owned(),
            "grub-mkconfig".to_owned(),
            "-o".to_owned(),
            "/boot/grub/grub.cfg".to_owned(),
        ],
    )?;

    Ok(())
}

fn brand_installed_system() -> Result<(), String> {
    let release_path = Path::new(TARGET_MOUNTPOINT).join("usr/lib/os-release");
    let current = fs::read_to_string(&release_path)
        .map_err(|error| format!("Could not read os-release: {error}"))?;
    let mut values = Vec::new();
    let mut saw_name = false;
    let mut saw_pretty = false;
    let mut saw_variant = false;
    let mut saw_variant_id = false;

    for line in current.lines() {
        let key = line.split_once('=').map(|(key, _)| key).unwrap_or("");
        match key {
            "NAME" => {
                values.push("NAME=\"Ready OS\"".to_owned());
                saw_name = true;
            }
            "PRETTY_NAME" => {
                values.push("PRETTY_NAME=\"Ready OS (based on Arch Linux)\"".to_owned());
                saw_pretty = true;
            }
            "VARIANT" => {
                values.push("VARIANT=\"Ready OS\"".to_owned());
                saw_variant = true;
            }
            "VARIANT_ID" => {
                values.push("VARIANT_ID=readyos".to_owned());
                saw_variant_id = true;
            }
            _ => values.push(line.to_owned()),
        }
    }

    if !saw_name {
        values.push("NAME=\"Ready OS\"".to_owned());
    }
    if !saw_pretty {
        values.push("PRETTY_NAME=\"Ready OS (based on Arch Linux)\"".to_owned());
    }
    if !saw_variant {
        values.push("VARIANT=\"Ready OS\"".to_owned());
    }
    if !saw_variant_id {
        values.push("VARIANT_ID=readyos".to_owned());
    }

    fs::write(&release_path, values.join("\n") + "\n")
        .map_err(|error| format!("Could not update os-release: {error}"))?;

    let ready_release = Path::new(TARGET_MOUNTPOINT).join("etc/readyos-release");
    fs::write(ready_release, "Ready OS\nArch Linux base\nPlasma desktop\n")
        .map_err(|error| format!("Could not create readyos-release: {error}"))?;

    Ok(())
}

fn cleanup_mounts(encrypted: bool) {
    let _ = Command::new("umount")
        .args(["--recursive", TARGET_MOUNTPOINT])
        .output();
    if encrypted {
        let _ = Command::new("cryptsetup")
            .args(["close", ROOT_MAPPER])
            .output();
    }
}

#[cfg(test)]
mod tests {
    use super::{bytes_argument, inclusive_partition_end, parse_metered_state};
    use ready_installer_core::install::valid_hostname;

    #[test]
    fn partition_boundary_arguments_are_explicit_byte_units() {
        assert_eq!(bytes_argument(1_048_576), "1048576B");
    }

    #[test]
    fn parted_end_sector_is_inclusive() {
        assert_eq!(
            inclusive_partition_end(1_048_576, 1_073_741_824).unwrap(),
            1_074_790_399
        );
        assert!(inclusive_partition_end(1_048_576, 0).is_err());
    }

    #[test]
    fn metered_connection_status_is_interpreted_conservatively() {
        assert_eq!(parse_metered_state("yes\nno\n"), Some(true));
        assert_eq!(parse_metered_state("no\n"), Some(false));
        assert_eq!(parse_metered_state("unknown\n"), None);
    }

    #[test]
    fn hostname_examples_match_installer_validation() {
        assert!(valid_hostname("ready-pc"));
        assert!(!valid_hostname("ready pc"));
    }
}
