use gtk::gio;
use gio::prelude::*;
use gio_unix::DesktopAppInfo;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Label, Orientation, ScrolledWindow};
use readyos_ui::{install_styles, tr};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

const APP_ID: &str = "org.readyos.gaming-zone";
const MAX_SCAN_DEPTH: usize = 5;

fn data_directories() -> Vec<PathBuf> {
    let mut directories = Vec::new();
    if let Some(home) = std::env::var_os("XDG_DATA_HOME") {
        directories.push(PathBuf::from(home));
    } else if let Some(home) = std::env::var_os("HOME") {
        directories.push(PathBuf::from(home).join(".local/share"));
    }

    let system_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".to_owned());
    directories.extend(
        system_dirs
            .split(':')
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
    );
    directories
}

fn collect_desktop_files(directory: &Path, depth: usize, output: &mut Vec<PathBuf>) {
    if depth > MAX_SCAN_DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect_desktop_files(&path, depth + 1, output);
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == "desktop")
        {
            output.push(path);
        }
    }
}

fn is_game_categories(categories: &str) -> bool {
    const SUPPORTED_CATEGORIES: &[&str] = &[
        "BoardGame",
        "LogicGame",
        "PuzzleGame",
        "EducationalGame",
        "KidsGame",
    ];

    let entries: Vec<_> = categories
        .split(';')
        .filter(|value| !value.is_empty())
        .collect();

    entries.contains(&"Game")
        && entries
            .iter()
            .any(|category| SUPPORTED_CATEGORIES.contains(category))
}

fn installed_games() -> Vec<DesktopAppInfo> {
    let mut files = Vec::new();
    for directory in data_directories() {
        collect_desktop_files(&directory.join("applications"), 0, &mut files);
    }
    files.sort();

    let mut seen_names = BTreeSet::new();
    let mut games = Vec::new();
    for path in files {
        let Some(info) = DesktopAppInfo::from_filename(&path) else {
            continue;
        };
        if info.is_hidden() || info.boolean("NoDisplay") {
            continue;
        }
        let Some(categories) = info.categories() else {
            continue;
        };
        if !is_game_categories(categories.as_str()) {
            continue;
        }
        let name = info.name().to_string();
        if seen_names.insert(name) {
            games.push(info);
        }
    }
    games
}

fn build_ui(app: &Application) {
    install_styles();
    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    let title = Label::new(Some(tr("Ready Gaming Zone").as_ref()));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let explanation = Label::new(Some(
        "Your installed games appear here. Ready Gaming Zone does not download games or run third-party catalog scripts.",
    ));
    explanation.set_wrap(true);
    explanation.set_halign(gtk::Align::Start);
    explanation.add_css_class("dim-label");
    root.append(&explanation);

    let list = GtkBox::new(Orientation::Vertical, 6);
    let games = installed_games();
    if games.is_empty() {
        let empty = Label::new(Some(
            "No installed games were found in the application menu.",
        ));
        empty.set_halign(gtk::Align::Start);
        empty.add_css_class("dim-label");
        list.append(&empty);
    }

    for game in games {
        let name = game.name().to_string();
        let row = GtkBox::new(Orientation::Horizontal, 10);
        let label = Label::new(Some(&name));
        label.set_halign(gtk::Align::Start);
        label.set_hexpand(true);
        row.append(&label);

        let launch = gtk::Button::with_label(tr("Launch").as_ref());
        let status = Label::new(Some(tr("").as_ref()));
        status.set_halign(gtk::Align::End);
        let app_info = game.clone();
        let status_label = status.clone();
        launch.connect_clicked(move |_| {
            match app_info.launch(&[], None::<&gio::AppLaunchContext>) {
                Ok(()) => status_label.set_text(tr("Launch requested").as_ref()),
                Err(error) => status_label.set_text(&format!("Could not launch: {error}")),
            }
        });
        row.append(&launch);
        row.append(&status);
        list.append(&row);
    }

    let scroller = ScrolledWindow::new();
    scroller.set_vexpand(true);
    scroller.set_child(Some(&list));
    root.append(&scroller);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready Gaming Zone")
        .default_width(680)
        .default_height(460)
        .child(&root)
        .build();
    window.present();
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

#[cfg(test)]
mod tests {
    use super::is_game_categories;

    #[test]
    fn only_lists_supported_board_logic_and_educational_games() {
        assert!(is_game_categories("Game;BoardGame;"));
        assert!(is_game_categories("Utility;Game;LogicGame;"));
        assert!(is_game_categories("Game;PuzzleGame;"));
        assert!(is_game_categories("Game;EducationalGame;"));
        assert!(!is_game_categories("Game;"));
        assert!(!is_game_categories("Gaming;Utility;"));
        assert!(!is_game_categories("Utility;"));
        assert!(!is_game_categories("Game;CardGame;"));
        assert!(!is_game_categories("Game;Shooter;"));
    }
}
