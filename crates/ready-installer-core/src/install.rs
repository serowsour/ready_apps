use crate::{DiskLayout, FreeSpace, GIB, MIB, Partition, PlanError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::Zeroize;

pub const TARGET_MOUNTPOINT: &str = "/mnt/readyos";
pub const ESP_SIZE_BYTES: u64 = GIB;
pub const MIN_READY_ROOT_BYTES: u64 = 40 * GIB;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartitionPlan {
    pub number: u32,
    pub path: String,
    pub start_bytes: u64,
    pub size_bytes: u64,
    pub format: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadyOsInstallPlan {
    pub device: String,
    pub disk_size_bytes: u64,
    pub sector_size_bytes: u64,
    pub create_gpt: bool,
    pub create_esp: Option<PartitionPlan>,
    pub reuse_esp: Option<String>,
    pub root: PartitionPlan,
    pub free_space: FreeSpace,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallRequest {
    pub expected_layout: DiskLayout,
    pub selected_space: FreeSpace,
    pub confirm_disk_path: String,
    pub confirm_downloads: bool,
    pub username: String,
    pub hostname: String,
    pub timezone: String,
    pub locale: String,
    pub keyboard: String,
    pub password: String,
    pub encryption_passphrase: Option<String>,
}

impl Drop for InstallRequest {
    fn drop(&mut self) {
        self.password.zeroize();
        if let Some(passphrase) = self.encryption_passphrase.as_mut() {
            passphrase.zeroize();
        }
    }
}

impl InstallRequest {
    pub fn validate(&self) -> Result<(), PlanError> {
        if self.confirm_disk_path != self.expected_layout.device {
            return Err(PlanError(
                "To confirm, enter the exact path of the selected disk."
                    .to_owned(),
            ));
        }
        if self.expected_layout.major_minor.trim().is_empty() {
            return Err(PlanError(
                "A stable identifier is not available for the selected disk.".to_owned(),
            ));
        }
        if !self.confirm_downloads {
            return Err(PlanError(
                "Explicitly confirm the Arch package download before installing Ready OS."
                    .to_owned(),
            ));
        }
        if !valid_username(&self.username) || self.username == "root" {
            return Err(PlanError(
                "The username must start with a lowercase letter or '_' and contain only lowercase letters, numbers, '_' or '-'.".to_owned(),
            ));
        }
        if !valid_hostname(&self.hostname) {
            return Err(PlanError(
                "The computer name may contain letters, numbers and hyphens, but cannot start or end with a hyphen.".to_owned(),
            ));
        }
        if self.password.chars().count() < 12
            || self.password.contains('\0')
            || self.password.contains('\n')
        {
            return Err(PlanError(
                "The user password must contain at least 12 characters and cannot contain line breaks.".to_owned(),
            ));
        }
        if !SUPPORTED_TIMEZONES.contains(&self.timezone.as_str()) {
            return Err(PlanError("Unsupported time zone.".to_owned()));
        }
        if !SUPPORTED_LOCALES.contains(&self.locale.as_str()) {
            return Err(PlanError("Unsupported system language.".to_owned()));
        }
        if !SUPPORTED_KEYBOARDS.contains(&self.keyboard.as_str()) {
            return Err(PlanError("Unsupported keyboard layout.".to_owned()));
        }
        if let Some(passphrase) = &self.encryption_passphrase
            && (passphrase.chars().count() < 12
                || passphrase.contains('\0')
                || passphrase.contains('\n'))
        {
            return Err(PlanError(
                "The LUKS passphrase must contain at least 12 characters and cannot contain line breaks.".to_owned(),
            ));
        }
        if self.expected_layout.current_system_disk
            || self.expected_layout.removable
            || self.expected_layout.read_only
        {
            return Err(PlanError(
                "Installation is not allowed on the live system disk, removable media or read-only disks.".to_owned(),
            ));
        }
        if !self
            .expected_layout
            .free_spaces
            .contains(&self.selected_space)
        {
            return Err(PlanError(
                "The selected free-space region no longer matches the disk inventory.".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn is_encrypted(&self) -> bool {
        self.encryption_passphrase.is_some()
    }
}

const SUPPORTED_TIMEZONES: &[&str] = &[
    "Europe/Rome",
    "Europe/London",
    "Europe/Berlin",
    "UTC",
    "America/New_York",
    "America/Los_Angeles",
    "Asia/Tokyo",
];
const SUPPORTED_LOCALES: &[&str] = &["it_IT.UTF-8", "en_US.UTF-8", "en_GB.UTF-8"];
const SUPPORTED_KEYBOARDS: &[&str] = &["it", "us", "gb"];

fn valid_username(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_lowercase() || first == '_')
        && value.len() <= 32
        && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-')
}

fn valid_hostname(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 63
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value.as_bytes()[value.len() - 1].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'-')
}

fn align_up(value: u64, alignment: u64) -> Option<u64> {
    if alignment == 0 {
        return None;
    }
    value
        .checked_add(alignment - 1)
        .map(|value| value / alignment * alignment)
}

fn align_down(value: u64, alignment: u64) -> Option<u64> {
    (alignment != 0).then(|| value / alignment * alignment)
}

fn partition_path(device: &str, number: u32) -> String {
    let basename = device.rsplit('/').next().unwrap_or(device);
    let separator = if basename
        .chars()
        .last()
        .is_some_and(|ch| ch.is_ascii_digit())
    {
        "p"
    } else {
        ""
    };
    format!("{device}{separator}{number}")
}

fn existing_efi_partition(layout: &DiskLayout) -> Result<Option<&Partition>, PlanError> {
    let esps: Vec<_> = layout
        .partitions
        .iter()
        .filter(|partition| partition.is_esp())
        .collect();

    if esps.len() > 1 {
        return Err(PlanError(
            "Multiple EFI partitions were found. Manual selection is not supported yet."
                .to_owned(),
        ));
    }
    if !layout.partitions.is_empty() && esps.is_empty() {
        return Err(PlanError(
            "The disk contains partitions but no recognizable EFI System Partition."
                .to_owned(),
        ));
    }
    if let Some(esp) = esps.first() {
        if !esp.mounted_at.is_empty() {
            return Err(PlanError(
                "The existing EFI partition is already mounted. Unmount it before starting the installation.".to_owned(),
            ));
        }
        if esp.size < 256 * MIB {
            // Preserve a small existing Windows EFI partition; create a dedicated
            // Ready OS EFI partition inside the selected unallocated region.
            return Ok(None);
        }
        if !esp.fs_type.eq_ignore_ascii_case("fat32")
            && !esp.fs_type.eq_ignore_ascii_case("fat16")
            && !esp.fs_type.is_empty()
        {
            return Err(PlanError(
                "The existing EFI partition does not use a recognized FAT filesystem.".to_owned(),
            ));
        }
    }

    Ok(esps.first().copied())
}

/// Build a no-whole-disk-wipe plan for one exact, freshly discovered free-space region.
/// Existing EFI partitions are reused, never formatted.
pub fn build_readyos_install_plan(
    layout: &DiskLayout,
    selected_space: &FreeSpace,
) -> Result<ReadyOsInstallPlan, PlanError> {
    if layout.removable || layout.read_only || layout.current_system_disk {
        return Err(PlanError(
            "The disk is removable, read-only or contains the live system.".to_owned(),
        ));
    }
    if layout.table.as_deref().is_some_and(|table| table != "gpt") {
        return Err(PlanError(
            "Ready OS currently supports only GPT disks in UEFI mode.".to_owned(),
        ));
    }
    if !layout.free_spaces.contains(selected_space) {
        return Err(PlanError(
            "The selected region is no longer free on this disk.".to_owned(),
        ));
    }
    if selected_space.start < MIB {
        return Err(PlanError(
            "Lo spazio libero selezionato si sovrappone all'area riservata iniziale del disco."
                .to_owned(),
        ));
    }

    let sector = layout.sector_size.max(512);
    let existing_esp = existing_efi_partition(layout)?;
    let create_esp = existing_esp.is_none();
    let required_space = MIN_READY_ROOT_BYTES
        .checked_add(if create_esp { ESP_SIZE_BYTES } else { 0 })
        .ok_or_else(|| PlanError("Dimensione minima del layout non valida.".to_owned()))?;
    if selected_space.size < required_space {
        let minimum_gib = required_space / GIB;
        return Err(PlanError(format!(
            "There is not enough free space: the selected layout requires at least {minimum_gib} GiB."
        )));
    }

    let alignment = layout.sector_size.max(MIB);
    let free_end = selected_space
        .end()
        .ok_or_else(|| PlanError("Invalid free-space boundary.".to_owned()))?;

    let mut next_number = layout
        .partitions
        .iter()
        .map(|partition| partition.number)
        .max()
        .unwrap_or(0)
        .saturating_add(1);

    let esp_plan = if create_esp {
        let start = align_up(selected_space.start, alignment)
            .ok_or_else(|| PlanError("Allineamento EFI non valido.".to_owned()))?;
        let size = align_down(ESP_SIZE_BYTES, sector)
            .ok_or_else(|| PlanError("Dimensione EFI non valida.".to_owned()))?;
        let number = next_number;
        next_number = next_number.saturating_add(1);
        Some(PartitionPlan {
            number,
            path: partition_path(&layout.device, number),
            start_bytes: start,
            size_bytes: size,
            format: true,
        })
    } else {
        None
    };

    let root_start_unaligned = esp_plan
        .as_ref()
        .map(|esp| esp.start_bytes.saturating_add(esp.size_bytes))
        .unwrap_or(selected_space.start);
    let root_start = align_up(root_start_unaligned, alignment).ok_or_else(|| {
        PlanError("Invalid system partition alignment.".to_owned())
    })?;
    let last_usable_byte = free_end
        .checked_sub(sector)
        .ok_or_else(|| PlanError("The free-space region is too small.".to_owned()))?;
    let root_end = align_down(last_usable_byte, sector).ok_or_else(|| {
        PlanError("Invalid system partition alignment.".to_owned())
    })?;
    let root_size = root_end
        .checked_sub(root_start)
        .and_then(|size| size.checked_add(sector))
        .ok_or_else(|| {
            PlanError("Invalid system partition size.".to_owned())
        })?;

    if root_size < MIN_READY_ROOT_BYTES {
        return Err(PlanError(
            "Less than 40 GiB remains for Ready OS after reserving EFI space.".to_owned(),
        ));
    }

    let root_number = next_number;
    let root_plan = PartitionPlan {
        number: root_number,
        path: partition_path(&layout.device, root_number),
        start_bytes: root_start,
        size_bytes: root_size,
        format: true,
    };

    Ok(ReadyOsInstallPlan {
        device: layout.device.clone(),
        disk_size_bytes: layout.size,
        sector_size_bytes: sector,
        create_gpt: layout.table.is_none(),
        create_esp: esp_plan,
        reuse_esp: existing_esp.map(|partition| partition.path.clone()),
        root: root_plan,
        free_space: selected_space.clone(),
    })
}

/// Generate only the upstream Archinstall configuration. Its pre-mounted mode
/// deliberately contains no partition modifications; disk work remains in our
/// separately reviewed Rust engine.
pub fn archinstall_config(request: &InstallRequest) -> Result<Value, PlanError> {
    request.validate()?;

    let packages = vec![
        "base",
        "linux",
        "linux-firmware",
        "btrfs-progs",
        "cryptsetup",
        "grub",
        "efibootmgr",
        "plasma-desktop",
        "plasma-workspace",
        "sddm",
        "breeze",
        "dolphin",
        "konsole",
        "kate",
        "ark",
        "spectacle",
        "gwenview",
        "vlc",
        "kcalc",
        "systemsettings",
        "plasma-systemmonitor",
        "plasma-nm",
        "plasma-pa",
        "polkit-kde-agent",
        "networkmanager",
        "wpa_supplicant",
        "bluez",
        "bluez-utils",
        "bluedevil",
        "pipewire",
        "pipewire-audio",
        "pipewire-alsa",
        "pipewire-pulse",
        "wireplumber",
        "alsa-utils",
        "qt6-wayland",
        "xorg-xwayland",
        "xdg-desktop-portal",
        "xdg-desktop-portal-kde",
        "xdg-user-dirs",
        "sudo",
        "git",
        "less",
        "man-db",
        "man-pages",
        "nano",
        "bash-completion",
        "noto-fonts",
        "noto-fonts-emoji",
        "ttf-dejavu",
        "mesa",
        "dosfstools",
        "exfatprogs",
        "ntfs-3g",
        "parted",
        "gptfdisk",
        "pciutils",
        "usbutils",
        "ethtool",
    ];

    Ok(json!({
        "script": "guided",
        "silent": true,
        "disk_config": {
            "config_type": "pre_mounted_config",
            "mountpoint": TARGET_MOUNTPOINT
        },
        "bootloader": "grub",
        "bootloader_config": {
            "bootloader": "grub",
            "uki": false,
            "removable": false
        },
        "hostname": request.hostname,
        "kernels": ["linux"],
        "locale_config": {
            "kb_layout": request.keyboard,
            "sys_enc": "UTF-8",
            "sys_lang": request.locale
        },
        "timezone": request.timezone,
        "ntp": true,
        "swap": true,
        "audio_config": "pipewire",
        "packages": packages,
        "custom_commands": [
            "systemctl enable NetworkManager",
            "systemctl enable sddm",
            "systemctl enable bluetooth",
            "systemctl enable systemd-timesyncd"
        ]
    }))
}

/// Archinstall expects a crypt(3)-compatible hash, never a plaintext password.
pub fn archinstall_credentials(username: &str, password_hash: &str) -> Result<Value, PlanError> {
    if !valid_username(username) || !password_hash.starts_with("$6$") {
        return Err(PlanError(
            "Credenziali utente non valide: serve un hash SHA-512 crypt.".to_owned(),
        ));
    }
    Ok(json!({
        "users": [{
            "username": username,
            "enc_password": password_hash,
            "sudo": true
        }]
    }))
}

#[cfg(test)]
mod tests {
    use super::{
        InstallRequest, archinstall_config, archinstall_credentials, build_readyos_install_plan,
        valid_hostname, valid_username,
    };
    use crate::{DiskLayout, FreeSpace, GIB, MIB, Partition};

    fn windows_layout() -> DiskLayout {
        DiskLayout {
            device: "/dev/sda".to_owned(),
            size: 512 * GIB,
            table: Some("gpt".to_owned()),
            sector_size: 512,
            model: "Example SSD".to_owned(),
            serial: "SERIAL-EXAMPLE-001".to_owned(),
            wwn: "WWN-EXAMPLE-001".to_owned(),
            major_minor: "8:0".to_owned(),
            partitions: vec![
                Partition {
                    number: 1,
                    path: "/dev/sda1".to_owned(),
                    start: MIB,
                    size: GIB,
                    fs_type: "fat32".to_owned(),
                    name: "EFI System Partition".to_owned(),
                    flags: vec!["boot".to_owned(), "esp".to_owned()],
                    mounted_at: Vec::new(),
                },
                Partition {
                    number: 2,
                    path: "/dev/sda2".to_owned(),
                    start: GIB + MIB,
                    size: 100 * GIB,
                    fs_type: "ntfs".to_owned(),
                    name: "Windows".to_owned(),
                    flags: vec!["msftdata".to_owned()],
                    mounted_at: Vec::new(),
                },
            ],
            free_spaces: vec![FreeSpace {
                start: 101 * GIB,
                size: 300 * GIB,
            }],
            removable: false,
            read_only: false,
            current_system_disk: false,
        }
    }

    fn request(layout: DiskLayout, selected_space: FreeSpace) -> InstallRequest {
        let confirm_disk_path = layout.device.clone();
        InstallRequest {
            expected_layout: layout,
            selected_space,
            confirm_disk_path,
            confirm_downloads: true,
            username: "readyuser".to_owned(),
            hostname: "ready-pc".to_owned(),
            timezone: "Europe/Rome".to_owned(),
            locale: "it_IT.UTF-8".to_owned(),
            keyboard: "it".to_owned(),
            password: "A-longer-example-password".to_owned(),
            encryption_passphrase: None,
        }
    }

    #[test]
    fn reuses_existing_efi_without_formatting_and_only_creates_in_free_space() {
        let layout = windows_layout();
        let plan = build_readyos_install_plan(&layout, &layout.free_spaces[0]).unwrap();
        assert_eq!(plan.device, "/dev/sda");
        assert!(!plan.create_gpt);
        assert!(plan.create_esp.is_none());
        assert_eq!(plan.reuse_esp.as_deref(), Some("/dev/sda1"));
        assert_eq!(plan.root.number, 3);
        assert!(plan.root.format);
        assert!(plan.root.start_bytes >= layout.free_spaces[0].start);
        assert!(
            plan.root.start_bytes + plan.root.size_bytes
                <= layout.free_spaces[0].start + layout.free_spaces[0].size
        );
    }

    #[test]
    fn blank_disk_gets_new_gpt_esp_and_root() {
        let layout = DiskLayout {
            device: "/dev/nvme0n1".to_owned(),
            size: 256 * GIB,
            table: None,
            sector_size: 512,
            model: "Blank NVMe".to_owned(),
            serial: "SERIAL-NVME-001".to_owned(),
            wwn: "WWN-NVME-001".to_owned(),
            major_minor: "259:0".to_owned(),
            partitions: Vec::new(),
            free_spaces: vec![FreeSpace {
                start: MIB,
                size: 256 * GIB - 2 * MIB,
            }],
            removable: false,
            read_only: false,
            current_system_disk: false,
        };
        let plan = build_readyos_install_plan(&layout, &layout.free_spaces[0]).unwrap();
        assert!(plan.create_gpt);
        assert_eq!(plan.create_esp.as_ref().unwrap().number, 1);
        assert_eq!(plan.root.number, 2);
        assert!(plan.create_esp.as_ref().unwrap().format);
    }

    #[test]
    fn never_targets_live_or_removable_disks() {
        let mut layout = windows_layout();
        layout.current_system_disk = true;
        assert!(build_readyos_install_plan(&layout, &layout.free_spaces[0]).is_err());

        let mut layout = windows_layout();
        layout.removable = true;
        assert!(build_readyos_install_plan(&layout, &layout.free_spaces[0]).is_err());
    }

    #[test]
    fn creates_a_separate_efi_when_the_existing_windows_esp_is_too_small() {
        let mut layout = windows_layout();
        layout.partitions[0].size = 100 * MIB;
        let plan = build_readyos_install_plan(&layout, &layout.free_spaces[0]).unwrap();

        assert!(plan.create_esp.is_some());
        assert!(plan.reuse_esp.is_none());
        assert_eq!(plan.create_esp.as_ref().unwrap().number, 3);
        assert!(plan.create_esp.as_ref().unwrap().format);
        assert!(
            plan.root.start_bytes
                >= plan.create_esp.as_ref().unwrap().start_bytes
                    + plan.create_esp.as_ref().unwrap().size_bytes
        );
    }

    #[test]
    fn refuses_esp_that_is_already_mounted() {
        let mut layout = windows_layout();
        layout.partitions[0].mounted_at.push("/boot".to_owned());
        assert!(build_readyos_install_plan(&layout, &layout.free_spaces[0]).is_err());
    }

    #[test]
    fn disk_identity_is_part_of_the_revalidated_layout() {
        let original = windows_layout();
        let mut replacement = original.clone();
        replacement.serial = "A-DIFFERENT-DISK".to_owned();
        assert_ne!(original, replacement);
    }

    #[test]
    fn validates_account_and_hostname() {
        assert!(valid_username("ready_user"));
        assert!(!valid_username("ReadyUser"));
        assert!(!valid_username("1ready"));
        assert!(valid_hostname("ready-pc-01"));
        assert!(!valid_hostname("-ready-pc"));
        assert!(!valid_hostname("ready-pc-"));
    }

    #[test]
    fn requires_explicit_consent_to_download_arch_packages() {
        let layout = windows_layout();
        let mut req = request(layout.clone(), layout.free_spaces[0].clone());
        req.confirm_downloads = false;
        assert!(req.validate().is_err());
    }

    #[test]
    fn refuses_invalid_user_or_weak_encryption_passphrase() {
        let layout = windows_layout();
        let selected = layout.free_spaces[0].clone();
        let mut invalid_user = request(layout.clone(), selected.clone());
        invalid_user.username = "Bad Name".to_owned();
        assert!(invalid_user.validate().is_err());

        let mut invalid_luks = request(layout, selected);
        invalid_luks.encryption_passphrase = Some("short".to_owned());
        assert!(invalid_luks.validate().is_err());
    }

    #[test]
    fn archinstall_configuration_uses_pre_mounted_mode_and_grub() {
        let layout = windows_layout();
        let req = request(layout.clone(), layout.free_spaces[0].clone());
        let config = archinstall_config(&req).unwrap();
        assert_eq!(config["disk_config"]["config_type"], "pre_mounted_config");
        assert_eq!(config["disk_config"]["mountpoint"], "/mnt/readyos");
        assert_eq!(config["bootloader_config"]["bootloader"], "grub");
        assert!(
            config["packages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value == "plasma-desktop")
        );
        assert!(
            !config["packages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value == "plasma-meta" || value == "firefox")
        );
        assert!(config["disk_config"].get("device_modifications").is_none());
    }

    #[test]
    fn credentials_are_hash_only_and_create_a_sudo_user() {
        let creds = archinstall_credentials("readyuser", "$6$salt$somehash").unwrap();
        assert_eq!(creds["users"][0]["username"], "readyuser");
        assert_eq!(creds["users"][0]["enc_password"], "$6$salt$somehash");
        assert!(creds["users"][0]["sudo"].as_bool().unwrap());
        assert!(archinstall_credentials("readyuser", "plain-password").is_err());
    }
}
