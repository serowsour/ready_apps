use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation};
use readyos_ui::{install_styles, tr};
use serde::Deserialize;
use std::process::Command;

const APP_ID: &str = "org.readyos.app-store";
const SOURCE_CATALOG: &str =
    "https://raw.githubusercontent.com/serowsour/ready_apps/main/apps/catalog.json";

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

#[derive(Clone, Debug)]
struct AppStatus {
    record: AppRecord,
    installed_version: Option<String>,
    latest_version: String,
    update_available: bool,
    catalog_is_remote: bool,
}

fn label(text: &str) -> Label {
    Label::new(Some(tr(text).as_ref()))
}

fn fetch_catalog() -> (Catalog, bool) {
    // The remote manifest is untrusted display metadata. It is never executed,
    // used as a package URL, or allowed to authorize package installation.
    let remote = Command::new("curl")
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
            SOURCE_CATALOG,
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| serde_json::from_slice::<Catalog>(&output.stdout).ok());

    match remote {
        Some(catalog) => (catalog, true),
        None => (
            serde_json::from_str(include_str!("../../catalog.json"))
                .unwrap_or(Catalog { apps: Vec::new() }),
            false,
        ),
    }
}

fn safe_package_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.+".contains(&byte))
}

fn installed_version(package: &str) -> Option<String> {
    if !safe_package_name(package) {
        return None;
    }
    let output = Command::new("pacman").args(["-Q", package]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout)
        .ok()?
        .split_whitespace()
        .nth(1)
        .map(ToOwned::to_owned)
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

fn is_newer(candidate: &str, installed: &str) -> bool {
    if let Ok(output) = Command::new("vercmp").args([candidate, installed]).output()
        && output.status.success()
        && let Ok(result) = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<i32>()
    {
        return result > 0;
    }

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

fn app_status(record: AppRecord, catalog_is_remote: bool) -> AppStatus {
    let package = record.package.as_deref().unwrap_or(&record.id);
    let installed = installed_version(package);
    let latest = record.version.clone();
    let update_available = installed
        .as_deref()
        .is_some_and(|current| is_newer(&latest, current));

    AppStatus {
        record,
        installed_version: installed,
        latest_version: latest,
        update_available,
        catalog_is_remote,
    }
}

fn build_ui(app: &Application, query: Option<String>) {
    install_styles();
    let (catalog, catalog_is_remote) = fetch_catalog();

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

    if let Some(query) = query {
        match find_app(&catalog, &query).map(|record| app_status(record, catalog_is_remote)) {
            Some(status) => {
                let name = Label::new(Some(&status.record.name));
                name.add_css_class("title-3");
                name.set_halign(gtk::Align::Start);
                root.append(&name);

                let package = status
                    .record
                    .package
                    .as_deref()
                    .unwrap_or(&status.record.id);
                let source = if status.catalog_is_remote {
                    tr("Ready Apps repository")
                } else {
                    tr("Local catalog (offline fallback)")
                };
                let info = Label::new(Some(&format!(
                    "Package: {package}\nLatest catalog version: {}\nInstalled version: {}\nRelease status: {}\nCatalog source: {}",
                    status.latest_version,
                    status
                        .installed_version
                        .as_deref()
                        .unwrap_or("Not installed"),
                    status.record.status,
                    source
                )));
                info.set_halign(gtk::Align::Start);
                info.set_wrap(true);
                root.append(&info);

                if status.update_available {
                    let update = label("A newer version is available. Review it in Ready Store.");
                    update.add_css_class("heading");
                    update.set_halign(gtk::Align::Start);
                    root.append(&update);
                } else if status.installed_version.is_some() {
                    let current = label("This app is already at the catalog version.");
                    current.set_halign(gtk::Align::Start);
                    root.append(&current);
                } else {
                    let not_installed = label(
                        "This app is listed, but no signed install package is currently configured.",
                    );
                    not_installed.set_halign(gtk::Align::Start);
                    not_installed.set_wrap(true);
                    root.append(&not_installed);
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
        let listing = Label::new(Some(&format!(
            "{} applications in the catalog.",
            catalog.apps.len()
        )));
        listing.set_halign(gtk::Align::Start);
        root.append(&listing);
    }

    let trust = label(
        "Package installation is disabled until Ready OS publishes signed packages and verifies repository metadata. Remote catalog data is display-only.",
    );
    trust.set_wrap(true);
    trust.set_halign(gtk::Align::Start);
    trust.add_css_class("dim-label");
    root.append(&trust);

    let close = Button::with_label(tr("Close").as_ref());
    close.set_halign(gtk::Align::End);
    root.append(&close);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready Store")
        .default_width(520)
        .default_height(340)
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
    use super::{AppRecord, Catalog, find_app, is_newer, safe_package_name, version_parts};

    fn sample() -> Catalog {
        Catalog {
            apps: vec![AppRecord {
                id: "ready-gallery".to_owned(),
                name: "Ready Gallery".to_owned(),
                version: "0.2.0".to_owned(),
                status: "prototype".to_owned(),
                package: Some("ready-gallery".to_owned()),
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
    fn detects_version_updates_without_installing_them() {
        assert!(is_newer("0.2.0", "0.1.9-1"));
        assert!(!is_newer("0.1.0", "0.1.0-2"));
        assert!(!is_newer("0.1.0", "0.2.0-1"));
    }

    #[test]
    fn version_parser_handles_epoch_and_package_release() {
        assert_eq!(version_parts("2:1.2.3-4"), vec![2, 1, 2, 3, 4]);
    }

    #[test]
    fn package_names_reject_option_and_path_injection() {
        assert!(safe_package_name("ready-gallery"));
        assert!(!safe_package_name("--help"));
        assert!(!safe_package_name("../pacman.conf"));
    }
}
