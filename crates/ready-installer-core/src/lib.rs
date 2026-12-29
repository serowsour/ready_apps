use serde::{Deserialize, Serialize};
use std::process::Command;

pub const MIB: u64 = 1024 * 1024;
pub const GIB: u64 = 1024 * MIB;
pub const MIN_ROOT_BYTES: u64 = 40 * GIB;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceSummary {
    pub path: String,
    pub name: String,
    pub model: String,
    pub serial: String,
    pub wwn: String,
    pub major_minor: String,
    pub size_bytes: u64,
    pub removable: bool,
    pub read_only: bool,
    pub hosts_current_system: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Partition {
    pub number: u32,
    pub path: String,
    pub start: u64,
    pub size: u64,
    pub fs_type: String,
    pub name: String,
    pub flags: Vec<String>,
    pub mounted_at: Vec<String>,
}

impl Partition {
    pub fn is_esp(&self) -> bool {
        self.flags
            .iter()
            .any(|flag| flag.eq_ignore_ascii_case("esp"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeSpace {
    pub start: u64,
    pub size: u64,
}

impl FreeSpace {
    pub fn end(&self) -> Option<u64> {
        self.start.checked_add(self.size)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskLayout {
    pub device: String,
    pub size: u64,
    pub table: Option<String>,
    pub sector_size: u64,
    pub model: String,
    pub serial: String,
    pub wwn: String,
    pub major_minor: String,
    pub partitions: Vec<Partition>,
    pub free_spaces: Vec<FreeSpace>,
    pub removable: bool,
    pub read_only: bool,
    pub current_system_disk: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedPartition {
    pub status: &'static str,
    pub start: u64,
    pub size: u64,
    pub filesystem: &'static str,
    pub mountpoint: &'static str,
    pub format: bool,
    pub reused_device: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallPlan {
    pub device: String,
    pub wipe_disk: bool,
    pub encrypted: bool,
    pub partitions: Vec<PlannedPartition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanError(pub String);

impl std::fmt::Display for PlanError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for PlanError {}

fn parse_bool(value: Option<&String>) -> bool {
    matches!(value.map(String::as_str), Some("1" | "true" | "yes"))
}

fn split_pairs(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;

    for character in line.chars() {
        if escaped {
            current.push(character);
            escaped = false;
        } else if character == '\\' && quoted {
            escaped = true;
        } else if character == '"' {
            quoted = !quoted;
        } else if character.is_whitespace() && !quoted {
            if !current.is_empty() {
                fields.push(std::mem::take(&mut current));
            }
        } else {
            current.push(character);
        }
    }

    if !current.is_empty() {
        fields.push(current);
    }
    fields
}

fn parse_pairs(line: &str) -> Option<std::collections::BTreeMap<String, String>> {
    let mut values = std::collections::BTreeMap::new();
    for field in split_pairs(line) {
        let (key, value) = field.split_once('=')?;
        values.insert(key.to_owned(), value.to_owned());
    }
    Some(values)
}

fn node_belongs_to_disk(
    node: &str,
    disk_name: &str,
    parent_by_name: &std::collections::BTreeMap<String, String>,
    physical_disk_names: &std::collections::BTreeSet<String>,
) -> bool {
    let mut cursor = Some(node);
    let mut visited = std::collections::BTreeSet::new();

    for _ in 0..64 {
        let Some(name) = cursor else {
            // An unresolved block-device chain must not be considered safe.
            return true;
        };
        if name == disk_name {
            return true;
        }
        if physical_disk_names.contains(name) {
            return false;
        }
        if !visited.insert(name.to_owned()) {
            // Cyclic topology is ambiguous; protect the candidate disk.
            return true;
        }
        cursor = parent_by_name.get(name).map(String::as_str);
    }

    // An unexpectedly deep block-device chain is treated conservatively.
    true
}

/// Read-only block-device inventory. It never invokes a partitioning or formatting tool.
pub fn inspect_devices() -> Result<Vec<DeviceSummary>, PlanError> {
    let output = Command::new("lsblk")
        .args([
            "--pairs",
            "--bytes",
            "--output",
            "NAME,PATH,SIZE,TYPE,RO,RM,MOUNTPOINTS,MODEL,PKNAME,SERIAL,WWN,MAJ:MIN",
        ])
        .output()
        .map_err(|error| PlanError(format!("Unable to run lsblk: {error}")))?;

    if !output.status.success() {
        return Err(PlanError(
            "lsblk could not inspect block devices.".to_owned(),
        ));
    }

    let text = String::from_utf8(output.stdout)
        .map_err(|_| PlanError("lsblk returned non-UTF-8 output.".to_owned()))?;
    let rows: Vec<_> = text
        .lines()
        .map(parse_pairs)
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| PlanError("lsblk returned malformed key/value output.".to_owned()))?;

    let physical_disk_names: std::collections::BTreeSet<String> = rows
        .iter()
        .filter(|row| row.get("TYPE").is_some_and(|kind| kind == "disk"))
        .filter_map(|row| row.get("NAME").cloned())
        .collect();
    let mut parent_by_name = std::collections::BTreeMap::new();
    let mut current_mount_nodes = std::collections::BTreeSet::new();

    for row in &rows {
        if let Some(name) = row.get("NAME") {
            if let Some(parent) = row.get("PKNAME").filter(|value| !value.is_empty()) {
                parent_by_name.insert(name.clone(), parent.clone());
            }
            let mounts = row.get("MOUNTPOINTS").map(String::as_str).unwrap_or("");
            if mounts
                .split_whitespace()
                .any(|mount| matches!(mount, "/" | "/boot" | "/boot/efi" | "/run/archiso/bootmnt"))
            {
                current_mount_nodes.insert(name.clone());
            }
        }
    }

    let is_current_system_disk = |disk_name: &str| {
        current_mount_nodes.iter().any(|mount_node| {
            node_belongs_to_disk(mount_node, disk_name, &parent_by_name, &physical_disk_names)
        })
    };

    let mut devices = Vec::new();
    for row in rows {
        if row.get("TYPE").map(String::as_str) != Some("disk") {
            continue;
        }
        let Some(path) = row.get("PATH") else {
            continue;
        };
        if path.starts_with("/dev/loop")
            || path.starts_with("/dev/ram")
            || path.starts_with("/dev/zram")
        {
            continue;
        }
        let Some(size_bytes) = row.get("SIZE").and_then(|value| value.parse::<u64>().ok()) else {
            continue;
        };
        let name = row.get("NAME").cloned().unwrap_or_default();
        devices.push(DeviceSummary {
            path: path.clone(),
            name: name.clone(),
            model: row
                .get("MODEL")
                .cloned()
                .unwrap_or_default()
                .trim()
                .to_owned(),
            serial: row
                .get("SERIAL")
                .cloned()
                .unwrap_or_default()
                .trim()
                .to_owned(),
            wwn: row
                .get("WWN")
                .cloned()
                .unwrap_or_default()
                .trim()
                .to_owned(),
            major_minor: row
                .get("MAJ:MIN")
                .cloned()
                .unwrap_or_default()
                .trim()
                .to_owned(),
            size_bytes,
            removable: parse_bool(row.get("RM")),
            read_only: parse_bool(row.get("RO")),
            hosts_current_system: is_current_system_disk(&name),
        });
    }

    Ok(devices)
}

fn parse_bytes(value: &str) -> Result<u64, PlanError> {
    value
        .trim()
        .strip_suffix('B')
        .unwrap_or(value.trim())
        .parse::<u64>()
        .map_err(|_| PlanError(format!("Unexpected byte size from parted: {value}")))
}

fn partition_path(device: &str, number: u32) -> String {
    let name = device.rsplit('/').next().unwrap_or(device);
    let separator = if name.chars().last().is_some_and(|ch| ch.is_ascii_digit()) {
        "p"
    } else {
        ""
    };
    format!("{device}{separator}{number}")
}

/// Parse machine-readable parted output. This function never modifies a disk.
pub fn parse_parted_machine(
    device: &str,
    output: &str,
    model: &str,
    removable: bool,
    read_only: bool,
    current_system_disk: bool,
) -> Result<DiskLayout, PlanError> {
    let mut header: Option<Vec<String>> = None;
    let mut partitions = Vec::new();
    let mut free_spaces = Vec::new();

    for raw in output.lines() {
        let line = raw.trim();
        if line.is_empty() || line == "BYT;" {
            continue;
        }
        if !line.ends_with(';') {
            return Err(PlanError(format!("Malformed parted row: {line}")));
        }
        let fields: Vec<String> = line[..line.len() - 1]
            .split(':')
            .map(str::to_owned)
            .collect();

        if fields.first().is_some_and(|value| value == device) {
            header = Some(fields);
            continue;
        }

        if let Some(index) = fields.iter().position(|field| field == "free") {
            if index < 3 {
                return Err(PlanError(
                    "Malformed free-space row from parted.".to_owned(),
                ));
            }
            let start = parse_bytes(&fields[index - 3])?;
            let size = parse_bytes(&fields[index - 1])?;
            if size > 0 {
                free_spaces.push(FreeSpace { start, size });
            }
            continue;
        }

        if fields
            .first()
            .is_some_and(|value| value.parse::<u32>().is_ok())
        {
            if fields.len() < 4 {
                return Err(PlanError("Malformed partition row from parted.".to_owned()));
            }
            let number = fields[0]
                .parse::<u32>()
                .map_err(|_| PlanError("Invalid partition number.".to_owned()))?;
            let start = parse_bytes(&fields[1])?;
            let size = parse_bytes(&fields[3])?;
            let flags = fields
                .get(6)
                .map(|value| {
                    value
                        .split(',')
                        .map(|flag| flag.trim().to_ascii_lowercase())
                        .filter(|flag| !flag.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            partitions.push(Partition {
                number,
                path: partition_path(device, number),
                start,
                size,
                fs_type: fields.get(4).cloned().unwrap_or_default(),
                name: fields.get(5).cloned().unwrap_or_default(),
                flags,
                mounted_at: Vec::new(),
            });
        }
    }

    let header = header.ok_or_else(|| PlanError(format!("No disk header found for {device}")))?;
    if header.len() < 6 {
        return Err(PlanError("Incomplete parted disk header.".to_owned()));
    }
    let size = parse_bytes(&header[1])?;
    let sector_size = header[3].parse::<u64>().unwrap_or(512);
    let table = match header[5].trim().to_ascii_lowercase().as_str() {
        "" | "unknown" => None,
        value => Some(value.to_owned()),
    };

    if partitions.is_empty() && free_spaces.is_empty() && table.is_none() {
        let start = MIB;
        let end = size.saturating_sub(MIB);
        if end > start {
            free_spaces.push(FreeSpace {
                start,
                size: end - start,
            });
        }
    }

    Ok(DiskLayout {
        device: device.to_owned(),
        size,
        table,
        sector_size,
        model: model.to_owned(),
        serial: String::new(),
        wwn: String::new(),
        major_minor: String::new(),
        partitions,
        free_spaces,
        removable,
        read_only,
        current_system_disk,
    })
}

pub fn build_install_plan(
    disk: &DiskLayout,
    selected_space: &FreeSpace,
    recovery_gib: u64,
    encrypted: bool,
) -> Result<InstallPlan, PlanError> {
    if disk.removable || disk.read_only || disk.current_system_disk {
        return Err(PlanError(
            "This disk is removable, read-only or hosts the current system.".to_owned(),
        ));
    }
    if disk.table.as_deref().is_some_and(|table| table != "gpt") {
        return Err(PlanError(
            "Only GPT disks are supported by this planner.".to_owned(),
        ));
    }
    if recovery_gib < 16 || recovery_gib > 512 {
        return Err(PlanError(
            "Recovery space must be between 16 and 512 GiB.".to_owned(),
        ));
    }
    if !disk.free_spaces.contains(selected_space) {
        return Err(PlanError(
            "Selected free space does not belong to this disk.".to_owned(),
        ));
    }
    if selected_space.start < MIB {
        return Err(PlanError(
            "Selected free space overlaps reserved disk space.".to_owned(),
        ));
    }

    let recovery_bytes = recovery_gib
        .checked_mul(GIB)
        .ok_or_else(|| PlanError("Recovery size overflow.".to_owned()))?;
    let needs_new_esp = disk.partitions.is_empty();
    let esp_bytes = if needs_new_esp { GIB } else { 0 };
    let minimum = MIN_ROOT_BYTES
        .checked_add(recovery_bytes)
        .and_then(|size| size.checked_add(esp_bytes))
        .ok_or_else(|| PlanError("Requested layout is too large.".to_owned()))?;
    if selected_space.size < minimum {
        return Err(PlanError(
            "Not enough unallocated space for system and recovery.".to_owned(),
        ));
    }

    let existing_esps: Vec<_> = disk
        .partitions
        .iter()
        .filter(|part| part.is_esp())
        .collect();
    if !disk.partitions.is_empty() && existing_esps.len() != 1 {
        return Err(PlanError(
            "Existing disks must have exactly one recognizable EFI System Partition.".to_owned(),
        ));
    }
    if let Some(esp) = existing_esps.first()
        && esp.mounted_at.iter().any(|mount| {
            matches!(
                mount.as_str(),
                "/" | "/boot" | "/boot/efi" | "/run/archiso/bootmnt"
            )
        })
    {
        return Err(PlanError(
            "The existing EFI partition is mounted by the current environment.".to_owned(),
        ));
    }

    let mut cursor = selected_space.start.div_ceil(MIB) * MIB;
    let mut plan = Vec::new();

    if needs_new_esp {
        plan.push(PlannedPartition {
            status: "create",
            start: cursor,
            size: esp_bytes,
            filesystem: "fat32",
            mountpoint: "/boot",
            format: true,
            reused_device: None,
        });
        cursor = cursor
            .checked_add(esp_bytes)
            .ok_or_else(|| PlanError("Partition boundary overflow.".to_owned()))?;
    } else if let Some(esp) = existing_esps.first() {
        plan.push(PlannedPartition {
            status: "reuse",
            start: esp.start,
            size: esp.size,
            filesystem: "fat32",
            mountpoint: "/boot",
            format: false,
            reused_device: Some(esp.path.clone()),
        });
    }

    let end = selected_space
        .end()
        .ok_or_else(|| PlanError("Free-space boundary overflow.".to_owned()))?;
    let remaining = end.saturating_sub(cursor);
    let root_size = remaining
        .saturating_sub(recovery_bytes)
        .checked_div(MIB)
        .unwrap_or(0)
        * MIB;
    if root_size < MIN_ROOT_BYTES {
        return Err(PlanError(
            "The chosen space cannot fit the minimum root partition.".to_owned(),
        ));
    }
    let recovery_start = cursor
        .checked_add(root_size)
        .ok_or_else(|| PlanError("Partition boundary overflow.".to_owned()))?;
    let actual_recovery = end.saturating_sub(recovery_start);
    if actual_recovery < recovery_bytes {
        return Err(PlanError(
            "Recovery partition would be smaller than requested.".to_owned(),
        ));
    }

    plan.push(PlannedPartition {
        status: "create",
        start: cursor,
        size: root_size,
        filesystem: "btrfs",
        mountpoint: "/",
        format: true,
        reused_device: None,
    });
    plan.push(PlannedPartition {
        status: "create",
        start: recovery_start,
        size: actual_recovery,
        filesystem: "btrfs",
        mountpoint: "/var/lib/readyos-recovery",
        format: true,
        reused_device: None,
    });

    Ok(InstallPlan {
        device: disk.device.clone(),
        wipe_disk: false,
        encrypted,
        partitions: plan,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        DiskLayout, FreeSpace, GIB, MIB, Partition, PlanError, build_install_plan,
        parse_parted_machine,
    };

    const WINDOWS_DISK: &str = "BYT;\n/dev/sda:161061273600B:scsi:512:4096:gpt:Example SSD:;\n1:1048576B:538968063B:537919488B:fat32:EFI System Partition:boot, esp;\n2:538968064B:50000000000B:49461031937B:ntfs:Windows:msftdata;\n:50000001024B:161060225023B:111060224000B:free;\n";

    fn disk_with_free_space() -> DiskLayout {
        parse_parted_machine("/dev/sda", WINDOWS_DISK, "Example SSD", false, false, false).unwrap()
    }

    #[test]
    fn parses_gpt_windows_and_existing_efi_partition() {
        let disk = disk_with_free_space();
        assert_eq!(disk.table.as_deref(), Some("gpt"));
        assert_eq!(disk.partitions.len(), 2);
        assert!(disk.partitions[0].is_esp());
        assert_eq!(disk.partitions[1].fs_type, "ntfs");
        assert_eq!(disk.free_spaces.len(), 1);
    }

    #[test]
    fn creates_a_no_wipe_plan_and_reuses_existing_efi_without_formatting() {
        let disk = disk_with_free_space();
        let plan = build_install_plan(&disk, &disk.free_spaces[0], 16, true).unwrap();
        assert!(!plan.wipe_disk);
        assert!(plan.encrypted);
        assert_eq!(plan.partitions[0].status, "reuse");
        assert!(!plan.partitions[0].format);
        assert_eq!(plan.partitions[0].mountpoint, "/boot");
        assert_eq!(plan.partitions[1].filesystem, "btrfs");
        assert_eq!(plan.partitions[2].mountpoint, "/var/lib/readyos-recovery");
    }

    #[test]
    fn rejects_removable_and_current_system_disks() {
        let mut disk = disk_with_free_space();
        disk.removable = true;
        assert!(matches!(
            build_install_plan(&disk, &disk.free_spaces[0], 16, false),
            Err(PlanError(_))
        ));

        let mut disk = disk_with_free_space();
        disk.current_system_disk = true;
        assert!(build_install_plan(&disk, &disk.free_spaces[0], 16, false).is_err());
    }

    #[test]
    fn rejects_a_too_small_free_space_range() {
        let mut disk = disk_with_free_space();
        disk.free_spaces[0].size = 20 * GIB;
        let selected = disk.free_spaces[0].clone();
        assert!(build_install_plan(&disk, &selected, 16, false).is_err());
    }

    #[test]
    fn rejects_non_gpt_tables_and_missing_efi_on_populated_disks() {
        let mut disk = disk_with_free_space();
        disk.table = Some("msdos".to_owned());
        assert!(build_install_plan(&disk, &disk.free_spaces[0], 16, false).is_err());

        let mut disk = disk_with_free_space();
        disk.partitions = vec![Partition {
            number: 1,
            path: "/dev/sda1".to_owned(),
            start: MIB,
            size: GIB,
            fs_type: "ext4".to_owned(),
            name: "Linux".to_owned(),
            flags: Vec::new(),
            mounted_at: Vec::new(),
        }];
        assert!(build_install_plan(&disk, &disk.free_spaces[0], 16, false).is_err());
    }

    #[test]
    fn identifies_the_root_disk_through_device_mapper_layers() {
        let parents = std::collections::BTreeMap::from([
            ("nvme0n1p2".to_owned(), "nvme0n1".to_owned()),
            ("cryptroot".to_owned(), "nvme0n1p2".to_owned()),
            ("root".to_owned(), "cryptroot".to_owned()),
        ]);
        let physical = std::collections::BTreeSet::from(["nvme0n1".to_owned(), "sdb".to_owned()]);
        assert!(super::node_belongs_to_disk(
            "root", "nvme0n1", &parents, &physical
        ));
        assert!(super::node_belongs_to_disk(
            "cryptroot",
            "nvme0n1",
            &parents,
            &physical
        ));
        assert!(!super::node_belongs_to_disk(
            "root", "sdb", &parents, &physical
        ));
        assert!(super::node_belongs_to_disk(
            "unresolved-mapper",
            "sdb",
            &parents,
            &physical
        ));
    }

    #[test]
    fn refuses_a_partition_range_that_was_not_discovered() {
        let disk = disk_with_free_space();
        let invented = FreeSpace {
            start: 10 * MIB,
            size: 100 * GIB,
        };
        assert!(build_install_plan(&disk, &invented, 16, false).is_err());
    }
}

pub mod install;
pub use install::{
    InstallRequest, PartitionPlan, ReadyOsInstallPlan, archinstall_config, archinstall_credentials,
    build_readyos_install_plan, TARGET_MOUNTPOINT,
};

/// Inspect one selected disk with parted and attach live mountpoints from lsblk.
pub fn inspect_disk_layout(device: &DeviceSummary) -> Result<DiskLayout, PlanError> {
    let output = Command::new("parted")
        .args([
            "--machine",
            "--script",
            &device.path,
            "unit",
            "B",
            "print",
            "free",
        ])
        .output()
        .map_err(|error| PlanError(format!("Unable to inspect disk layout: {error}")))?;

    let mut layout = if output.status.success() {
        let parted_text = String::from_utf8(output.stdout)
            .map_err(|_| PlanError("parted returned non-UTF-8 output.".to_owned()))?;
        parse_parted_machine(
            &device.path,
            &parted_text,
            &device.model,
            device.removable,
            device.read_only,
            device.hosts_current_system,
        )?
    } else {
        // parted reports an error for a truly blank disk with no partition table.
        // Fall back only when wipefs also finds no signatures at all.
        let signatures = Command::new("wipefs")
            .args(["--no-act", "--noheadings", "--output", "TYPE", &device.path])
            .output()
            .map_err(|error| PlanError(format!("Unable to inspect disk signatures: {error}")))?;
        if !signatures.status.success()
            || !String::from_utf8_lossy(&signatures.stdout)
                .trim()
                .is_empty()
        {
            return Err(PlanError(format!(
                "parted could not inspect {} and the disk is not demonstrably blank.",
                device.path
            )));
        }
        let start = MIB;
        let size = device.size_bytes.saturating_sub(2 * MIB);
        if size < MIB {
            return Err(PlanError("Disk is too small to inspect.".to_owned()));
        }
        DiskLayout {
            device: device.path.clone(),
            size: device.size_bytes,
            table: None,
            sector_size: 512,
            model: device.model.clone(),
            serial: device.serial.clone(),
            wwn: device.wwn.clone(),
            major_minor: device.major_minor.clone(),
            partitions: Vec::new(),
            free_spaces: vec![FreeSpace { start, size }],
            removable: device.removable,
            read_only: device.read_only,
            current_system_disk: device.hosts_current_system,
        }
    };

    layout.serial = device.serial.clone();
    layout.wwn = device.wwn.clone();
    layout.major_minor = device.major_minor.clone();

    let mounts = Command::new("lsblk")
        .args(["--pairs", "--output", "PATH,MOUNTPOINTS"])
        .output()
        .map_err(|error| PlanError(format!("Unable to read mountpoints: {error}")))?;
    if !mounts.status.success() {
        return Err(PlanError("lsblk could not read mountpoints.".to_owned()));
    }
    let mount_text = String::from_utf8(mounts.stdout)
        .map_err(|_| PlanError("lsblk returned non-UTF-8 mount data.".to_owned()))?;
    let mut mount_by_path = std::collections::BTreeMap::new();
    for line in mount_text.lines() {
        let Some(row) = parse_pairs(line) else {
            continue;
        };
        let Some(path) = row.get("PATH") else {
            continue;
        };
        let value = row.get("MOUNTPOINTS").map(String::as_str).unwrap_or("");
        let points = value
            .split("\\x0a")
            .filter(|point| !point.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        mount_by_path.insert(path.clone(), points);
    }

    for partition in &mut layout.partitions {
        partition.mounted_at = mount_by_path
            .get(&partition.path)
            .cloned()
            .unwrap_or_default();
    }

    Ok(layout)
}
