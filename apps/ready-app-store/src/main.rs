use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation};
use readyos_ui::{install_styles, tr};
use serde::Deserialize;
use std::collections::HashMap;
use std::process::Command;

const APP_ID: &str = "org.readyos.app-store";
const SOURCE_CATALOG: &str =
    "https://raw.githubusercontent.com/serowsour/ready_apps/main/apps/catalog.json";
const SOURCE_RELEASE_INDEX: &str =
    "https://raw.githubusercontent.com/serowsour/ready_apps/main/apps/releases/index.json";

#[derive(Clone, Debug, Deserialize)]
struct Catalog {
    apps: Vec<AppRecord>,
}

#[derive(Clone, Debug, Deserialize)]
struct AppRecord {
    id: String,
    name: String,
    version: String,
    status: String,
    package: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct ReleaseIndex {
    schema_version: u32,
    channel: String,
    repository: String,
    description: String,
    apps: Vec<ReleaseRecord>,
}

#[derive(Clone, Debug, Deserialize)]
struct ReleaseRecord {
    id: String,
    package: String,
    latest_version: String,
    latest_package_version: String,
    releases: Vec<ReleaseEntry>,
    installable: bool,
}

#[derive(Clone, Debug, Deserialize)]
struct ReleaseEntry {
    version: String,
    manifest: String,
}

#[derive(Clone, Debug)]
struct AppStatus {
    record: AppRecord,
    release: Option<ReleaseRecord>,
    installed_version: Option<String>,
    latest_version: String,
    latest_package_version: String,
    update_available: bool,
    catalog_is_remote: bool,
    release_index_is_remote: bool,
}

fn label(text: &str) -> Label {
    Label::new(Some(tr(text).as_ref()))
}

fn fetch_https(url: &str) -> Option<Vec<u8>> {
    let output = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--connect-timeout",
            "2",
            "--max-time",
            "4",
            "--proto",
            "=https",
            "--tlsv1.2",
            url,
        ])
        .output()
        .ok()?;

    output.status.success().then_some(output.stdout)
}

fn fetch_catalog() -> (Catalog, bool) {
    // The catalog is untrusted display metadata. It is never executed or used
    // as a package URL, and it cannot authorize a package transaction.
    let remote = fetch_https(SOURCE_CATALOG)
        .and_then(|bytes| serde_json::from_slice::<Catalog>(&bytes).ok());

    match remote {
        Some(catalog) => (catalog, true),
        None => (
            serde_json::from_str(include_str!("../../catalog.json"))
                .unwrap_or(Catalog { apps: Vec::new() }),
            false,
        ),
    }
}

fn fetch_release_index() -> (ReleaseIndex, bool) {
    // The version index is also display-only until signatures and binary
    // artifacts are published by the Ready OS package repository.
    let remote = fetch_https(SOURCE_RELEASE_INDEX)
        .and_then(|bytes| serde_json::from_slice::<ReleaseIndex>(&bytes).ok());

    match remote {
        Some(index) if index.schema_version == 1 => (index, true),
        _ => (
            serde_json::from_str(include_str!("../../releases/index.json")).unwrap_or(
                ReleaseIndex {
                    schema_version: 1,
                    channel: "source-preview".to_owned(),
                    repository: "https://github.com/serowsour/ready_apps".to_owned(),
                    description: "Local release metadata is unavailable.".to_owned(),
                    apps: Vec::new(),
                },
            ),
            false,
        ),
    }
}

fn safe_package_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.+".contains(&byte))
}

fn installed_versions() -> HashMap<String, String> {
    let Ok(output) = Command::new("pacman").arg("-Q").output() else {
        return HashMap::new();
    };
    if !output.status.success() {
        return HashMap::new();
    }

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let package = fields.next()?;
            let version = fields.next()?;
            safe_package_name(package).then(|| (package.to_owned(), version.to_owned()))
        })
        .collect()
}

fn version_parts(value: &str) -> Vec<u64> {
    let (epoch, value) = value.split_once(':').unwrap_or(("0", value));
    let (version, release) = value.split_once('-').unwrap_or((value, "0"));

    std::iter::once(epoch.parse::<u64>().unwrap_or(0))
        .chain(
            version
                .split('.')
                .map(|part| part.parse::<u64>().unwrap_or(0)),
        )
        .chain(std::iter::once(release.parse::<u64>().unwrap_or(0)))
        .collect()
}

fn safe_arch_version(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._+-:~".contains(&byte))
}

fn is_newer(candidate: &str, installed: &str) -> bool {
    if !safe_arch_version(candidate) || !safe_arch_version(installed) {
        return false;
    }

    if let Ok(output) = Command::new("vercmp").args([candidate, installed]).output()
        && output.status.success()
        && let Ok(result) = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<i32>()
    {
        return result > 0;
    }

    // The Ready source-preview packages use numeric version components. If a
    // future release uses a richer Arch pkgver, the installed vercmp utility
    // remains authoritative.
    version_parts(candidate) > version_parts(installed)
}

fn find_app(catalog: &Catalog, query: &str) -> Option<AppRecord> {
    let normalized = query.trim();
    catalog
        .apps
        .iter()
        .find(|app| {
            app.id.eq_ignore_ascii_case(normalized)
                || app.name.eq_ignore_ascii_case(normalized)
                || app
                    .package
                    .as_deref()
                    .is_some_and(|package| package.eq_ignore_ascii_case(normalized))
        })
        .cloned()
}

fn find_release(index: &ReleaseIndex, app_id: &str) -> Option<ReleaseRecord> {
    index
        .apps
        .iter()
        .find(|release| release.id.eq_ignore_ascii_case(app_id))
        .cloned()
}

fn app_status(
    record: AppRecord,
    release: Option<ReleaseRecord>,
    installed: &HashMap<String, String>,
    catalog_is_remote: bool,
    release_index_is_remote: bool,
) -> AppStatus {
    let package = release
        .as_ref()
        .map(|entry| entry.package.as_str())
        .or(record.package.as_deref())
        .unwrap_or(&record.id);
    let installed_version = installed.get(package).cloned();
    let latest_version = release
        .as_ref()
        .map(|entry| entry.latest_version.clone())
        .unwrap_or_else(|| record.version.clone());
    let latest_package_version = release
        .as_ref()
        .map(|entry| entry.latest_package_version.clone())
        .unwrap_or_else(|| format!("{}-1", record.version));
    let update_available = release.is_some()
        && installed_version
            .as_deref()
            .is_some_and(|current| is_newer(&latest_package_version, current));

    AppStatus {
        record,
        release,
        installed_version,
        latest_version,
        latest_package_version,
        update_available,
        catalog_is_remote,
        release_index_is_remote,
    }
}

fn build_ui(app: &Application, query: Option<String>) {
    install_styles();

    let (catalog, catalog_is_remote) = fetch_catalog();
    let (release_index, release_index_is_remote) = fetch_release_index();
    let installed = installed_versions();

    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let title = label("Ready Store");
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let subtitle = label("Search Ready OS apps and review available versions.");
    subtitle.set_halign(gtk::Align::Start);
    subtitle.set_wrap(true);
    subtitle.add_css_class("dim-label");
    root.append(&subtitle);

    let feedback = Label::new(None);
    feedback.set_wrap(true);
    feedback.set_halign(gtk::Align::Start);
    root.append(&feedback);

    if let Some(query) = query {
        match find_app(&catalog, &query).map(|record| {
            let release = find_release(&release_index, &record.id);
            app_status(
                record,
                release,
                &installed,
                catalog_is_remote,
                release_index_is_remote,
            )
        }) {
            Some(status) => {
                let name = Label::new(Some(&status.record.name));
                name.add_css_class("title-3");
                name.set_halign(gtk::Align::Start);
                root.append(&name);

                let package = status
                    .release
                    .as_ref()
                    .map(|release| release.package.as_str())
                    .or(status.record.package.as_deref())
                    .unwrap_or(&status.record.id);
                let catalog_source = if status.catalog_is_remote {
                    tr("Ready Apps catalog")
                } else {
                    tr("Local catalog (offline fallback)")
                };
                let release_source = if status.release_index_is_remote {
                    tr("Remote release index")
                } else {
                    tr("Bundled release index")
                };
                let info = Label::new(Some(&format!(
                    "Package: {package}\nApp version: {}\nPackage version: {}\nInstalled version: {}\nRelease status: {}\nCatalog: {}\nRelease index: {}",
                    status.latest_version,
                    status.latest_package_version,
                    status
                        .installed_version
                        .as_deref()
                        .unwrap_or("Not installed"),
                    status.record.status,
                    catalog_source,
                    release_source
                )));
                info.set_halign(gtk::Align::Start);
                info.set_wrap(true);
                root.append(&info);

                if status.update_available {
                    let update = label("A newer version is available.");
                    update.add_css_class("heading");
                    update.set_halign(gtk::Align::Start);
                    root.append(&update);

                    let review = Button::with_label(tr("Review update").as_ref());
                    let feedback = feedback.clone();
                    let latest = status.latest_version.clone();
                    let package_version = status.latest_package_version.clone();
                    let installable = status
                        .release
                        .as_ref()
                        .is_some_and(|release| release.installable);
                    review.connect_clicked(move |_| {
                        let message = if installable {
                            format!(
                                "{}: {latest} ({package_version}). {}",
                                tr("Update found"),
                                tr("A signed package transaction is not configured in this build.")
                            )
                        } else {
                            format!(
                                "{}: {latest} ({package_version}). {}",
                                tr("Update found"),
                                tr("This release contains source metadata only; no signed binary package is available.")
                            )
                        };
                        feedback.set_text(&message);
                    });
                    root.append(&review);
                } else if status.installed_version.is_some() {
                    let current = label("This app is already at the latest catalog version.");
                    current.set_halign(gtk::Align::Start);
                    root.append(&current);
                } else {
                    let not_installed =
                        label("This app is listed, but no signed install package is available.");
                    not_installed.set_halign(gtk::Align::Start);
                    not_installed.set_wrap(true);
                    root.append(&not_installed);
                }

                if let Some(release) = status.release {
                    let history = Label::new(Some(&format!(
                        "Version history: {} release(s). Latest manifest: {}",
                        release.releases.len(),
                        release
                            .releases
                            .iter()
                            .max_by(|left, right| {
                                version_parts(&left.version).cmp(&version_parts(&right.version))
                            })
                            .map(|entry| format!("{} · {}", entry.version, entry.manifest))
                            .unwrap_or_else(|| tr("No release manifest").into_owned())
                    )));
                    history.set_wrap(true);
                    history.set_halign(gtk::Align::Start);
                    root.append(&history);
                }
            }
            None => {
                let not_found = Label::new(Some(&format!(
                    "No Ready OS application named “{query}” was found in the catalog."
                )));
                not_found.set_wrap(true);
                not_found.set_halign(gtk::Align::Start);
                root.append(&not_found);
            }
        }
    } else {
        let mut statuses: Vec<AppStatus> = catalog
            .apps
            .iter()
            .cloned()
            .map(|record| {
                let release = find_release(&release_index, &record.id);
                app_status(
                    record,
                    release,
                    &installed,
                    catalog_is_remote,
                    release_index_is_remote,
                )
            })
            .collect();
        statuses.sort_by(|left, right| {
            right
                .update_available
                .cmp(&left.update_available)
                .then_with(|| left.record.name.cmp(&right.record.name))
        });

        let updates = statuses
            .iter()
            .filter(|status| status.update_available)
            .count();
        let summary = Label::new(Some(&format!(
            "{} applications · {} update(s) available.",
            statuses.len(),
            updates
        )));
        summary.set_halign(gtk::Align::Start);
        root.append(&summary);

        if updates == 0 {
            let empty = label("No Ready OS application updates were found.");
            empty.set_halign(gtk::Align::Start);
            root.append(&empty);
        }

        for status in statuses {
            let row = GtkBox::new(Orientation::Horizontal, 8);
            let current = status
                .installed_version
                .as_deref()
                .unwrap_or("Not installed");
            let line = Label::new(Some(&format!(
                "{} · {} · installed: {} · latest: {}",
                status.record.name, status.record.status, current, status.latest_package_version
            )));
            line.set_halign(gtk::Align::Start);
            line.set_hexpand(true);
            line.set_wrap(true);
            row.append(&line);

            if status.update_available {
                let review = Button::with_label(tr("Review").as_ref());
                let feedback = feedback.clone();
                let name = status.record.name.clone();
                let latest = status.latest_version.clone();
                review.connect_clicked(move |_| {
                    feedback.set_text(&format!(
                        "{}: {} · {}. {}",
                        tr("Update found"),
                        name,
                        latest,
                        tr("Open this app with ready -S to review its release details.")
                    ));
                });
                row.append(&review);
            }
            root.append(&row);
        }
    }

    let trust = Label::new(Some(&format!(
        "{}\nChannel: {}\nRepository: {}\n{}",
        tr(
            "Package installation remains disabled until Ready OS publishes signed packages and verifies repository metadata."
        ),
        release_index.channel,
        release_index.repository,
        release_index.description
    )));
    trust.set_wrap(true);
    trust.set_halign(gtk::Align::Start);
    trust.add_css_class("dim-label");
    root.append(&trust);

    let close = Button::with_label(tr("Close").as_ref());
    close.set_halign(gtk::Align::End);
    root.append(&close);

    let window = ApplicationWindow::builder()
        .application(app)
        .title(tr("Ready Store").as_ref())
        .default_width(620)
        .default_height(500)
        .child(&root)
        .build();
    close.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });
    window.present();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let query = match args.as_slice() {
        [flag, package]
            if flag == "--search" && !package.trim().is_empty() && safe_package_name(package) =>
        {
            Some(package.clone())
        }
        [] => None,
        _ => {
            eprintln!("Usage: ready-app-store [--search PACKAGE]");
            std::process::exit(2);
        }
    };

    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| build_ui(app, query.clone()));
    app.run();
}

#[cfg(test)]
mod tests {
    use super::{
        AppRecord, Catalog, ReleaseIndex, find_app, find_release, is_newer, safe_package_name,
        version_parts,
    };

    fn sample() -> Catalog {
        Catalog {
            apps: vec![AppRecord {
                id: "ready-gallery".to_owned(),
                name: "Ready Gallery".to_owned(),
                version: "0.1.0".to_owned(),
                status: "prototype".to_owned(),
                package: Some("ready-gallery".to_owned()),
            }],
        }
    }

    fn sample_release_index() -> ReleaseIndex {
        ReleaseIndex {
            schema_version: 1,
            channel: "source-preview".to_owned(),
            repository: "https://github.com/serowsour/ready_apps".to_owned(),
            description: "Source-only metadata".to_owned(),
            apps: vec![super::ReleaseRecord {
                id: "ready-gallery".to_owned(),
                package: "ready-gallery".to_owned(),
                latest_version: "0.2.0".to_owned(),
                latest_package_version: "0.2.0-1".to_owned(),
                releases: vec![super::ReleaseEntry {
                    version: "0.2.0".to_owned(),
                    manifest: "apps/releases/ready-gallery/0.2.0/manifest.json".to_owned(),
                }],
                installable: false,
            }],
        }
    }

    #[test]
    fn finds_apps_by_id_name_or_package() {
        assert!(find_app(&sample(), "ready-gallery").is_some());
        assert!(find_app(&sample(), "Ready Gallery").is_some());
        assert!(find_app(&sample(), "missing-app").is_none());
    }

    #[test]
    fn finds_the_latest_release_record_for_an_app() {
        assert!(find_release(&sample_release_index(), "ready-gallery").is_some());
        assert!(find_release(&sample_release_index(), "ready-notes").is_none());
    }

    #[test]
    fn detects_arch_package_updates() {
        assert!(is_newer("0.2.0-1", "0.1.9-1"));
        assert!(!is_newer("0.1.0-1", "0.1.0-1"));
        assert!(!is_newer("0.1.0-1", "0.2.0-1"));
    }

    #[test]
    fn version_parser_handles_epoch_and_package_release() {
        assert_eq!(version_parts("2:1.2.3-4"), vec![2, 1, 2, 3, 4]);
    }

    #[test]
    fn latest_release_is_selected_by_version_not_directory_order() {
        let mut index = sample_release_index();
        index.apps[0].releases.push(super::ReleaseEntry {
            version: "0.1.9".to_owned(),
            manifest: "apps/releases/ready-gallery/0.1.9/manifest.json".to_owned(),
        });
        let latest = index.apps[0]
            .releases
            .iter()
            .max_by(|left, right| {
                version_parts(&left.version).cmp(&version_parts(&right.version))
            })
            .unwrap();
        assert_eq!(latest.version, "0.2.0");
    }

    #[test]
    fn package_names_reject_option_and_path_injection() {
        assert!(safe_package_name("ready-gallery"));
        assert!(!safe_package_name("--help"));
        assert!(!safe_package_name("-ready-gallery"));
        assert!(!safe_package_name("../pacman.conf"));
    }
}
