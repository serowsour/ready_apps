//! Ready Settings is the Ready OS settings hub.
//!
//! KDE-owned device settings remain delegated to KDE System Settings. Ready OS
//! does not duplicate NetworkManager, PipeWire, KScreen or polkit control paths.

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Image, Label, Orientation};
use readyos_ui::{install_styles, tr};
use std::process::Command;

const APP_ID: &str = "org.readyos.settings";
const BRAND_MARK: &str = "/usr/share/readyos/branding/readyos-mark.svg";

struct Section {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    delegates_to_kde: bool,
}

const SECTIONS: &[Section] = &[
    Section {
        name: "Overview",
        title: "Overview",
        description: "Ready Settings is the Ready OS home for system preferences. Ready-specific controls will live here; mature KDE controls remain with their native settings modules.",
        delegates_to_kde: true,
    },
    Section {
        name: "Appearance",
        title: "Make the desktop yours",
        description: "Theme, wallpaper, fonts, icons and desktop effects.",
        delegates_to_kde: true,
    },
    Section {
        name: "Devices",
        title: "Connected devices",
        description: "Keyboard, pointer, touchpad, printers and removable drives.",
        delegates_to_kde: true,
    },
    Section {
        name: "Network",
        title: "Network and connections",
        description: "Wi-Fi, wired connections and VPN. NetworkManager provides the connection backend.",
        delegates_to_kde: true,
    },
    Section {
        name: "Sound",
        title: "Audio devices",
        description: "Input, output and audio routing.",
        delegates_to_kde: true,
    },
    Section {
        name: "Displays",
        title: "Screens and layout",
        description: "Resolution, refresh rate, scaling and monitor layout.",
        delegates_to_kde: true,
    },
    Section {
        name: "Privacy",
        title: "Privacy controls",
        description: "Camera and microphone indicators, application access and firewall controls are planned. This section is not active yet.",
        delegates_to_kde: false,
    },
    Section {
        name: "Touch & Input",
        title: "Touch and input recovery",
        description: "Touch gestures, virtual keyboard and input recovery are planned.",
        delegates_to_kde: false,
    },
    Section {
        name: "System",
        title: "System information and maintenance",
        description: "Updates, snapshots, backups and recovery are planned.",
        delegates_to_kde: true,
    },
];

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    install_styles();

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("ready-window");

    let header = GtkBox::new(Orientation::Horizontal, 14);
    header.add_css_class("ready-header");
    header.set_margin_top(22);
    header.set_margin_bottom(20);
    header.set_margin_start(26);
    header.set_margin_end(26);

    let mark = Image::from_file(BRAND_MARK);
    mark.set_pixel_size(44);
    mark.add_css_class("ready-brand-mark");
    header.append(&mark);

    let brand = GtkBox::new(Orientation::Vertical, 3);
    let eyebrow = Label::new(Some(tr("Ready OS").as_ref()));
    eyebrow.add_css_class("ready-eyebrow");
    eyebrow.set_halign(gtk::Align::Start);

    let title = Label::new(Some(tr("Settings").as_ref()));
    title.add_css_class("ready-title");
    title.set_halign(gtk::Align::Start);

    let subtitle = Label::new(Some(
        tr("System preferences and Ready OS controls.").as_ref(),
    ));
    subtitle.add_css_class("ready-muted");
    subtitle.set_halign(gtk::Align::Start);

    brand.append(&eyebrow);
    brand.append(&title);
    brand.append(&subtitle);
    header.append(&brand);
    root.append(&header);

    let body = GtkBox::new(Orientation::Horizontal, 18);
    body.set_margin_start(26);
    body.set_margin_end(26);
    body.set_margin_bottom(26);
    body.set_vexpand(true);

    let navigation = GtkBox::new(Orientation::Vertical, 8);
    navigation.set_width_request(215);
    navigation.add_css_class("ready-navigation");

    let mut nav_buttons = Vec::with_capacity(SECTIONS.len());
    for (index, section) in SECTIONS.iter().enumerate() {
        let item = Button::with_label(tr(section.name).as_ref());
        item.add_css_class("ready-nav-item");
        if index == 0 {
            item.add_css_class("selected");
        }
        navigation.append(&item);
        nav_buttons.push(item);
    }

    let content = GtkBox::new(Orientation::Vertical, 16);
    content.set_hexpand(true);
    content.add_css_class("ready-content");

    let card = GtkBox::new(Orientation::Vertical, 14);
    card.add_css_class("ready-card");

    let card_title = Label::new(Some(tr(SECTIONS[0].title).as_ref()));
    card_title.add_css_class("ready-card-title");
    card_title.set_halign(gtk::Align::Start);

    let card_copy = Label::new(Some(tr(SECTIONS[0].description).as_ref()));
    card_copy.add_css_class("ready-body");
    card_copy.set_halign(gtk::Align::Start);
    card_copy.set_xalign(0.0);
    card_copy.set_wrap(true);

    let open_kde = Button::with_label(tr("Open System Settings").as_ref());
    open_kde.add_css_class("ready-primary");

    let status = Label::new(Some(
        tr("System controls are provided by KDE and native Linux services.").as_ref(),
    ));
    status.add_css_class("ready-muted");
    status.set_halign(gtk::Align::Start);
    status.set_wrap(true);

    let status_for_button = status.clone();
    open_kde.connect_clicked(move |_| match Command::new("systemsettings").spawn() {
        Ok(_) => status_for_button.set_text(tr("System Settings opened.").as_ref()),
        Err(error) => status_for_button.set_text(&format!(
            "{}: {error}",
            tr("Could not open System Settings")
        )),
    });

    card.append(&card_title);
    card.append(&card_copy);
    card.append(&open_kde);
    card.append(&status);

    let note = Label::new(Some(
        tr("Planned sections stay disabled until their controls are implemented and tested.")
            .as_ref(),
    ));
    note.add_css_class("ready-note");
    note.set_halign(gtk::Align::Start);
    note.set_wrap(true);

    content.append(&card);
    content.append(&note);
    body.append(&navigation);
    body.append(&content);
    root.append(&body);

    let card_title_for_nav = card_title.clone();
    let card_copy_for_nav = card_copy.clone();
    let open_kde_for_nav = open_kde.clone();
    let status_for_nav = status.clone();
    for (index, button) in nav_buttons.iter().enumerate() {
        let all_buttons = nav_buttons.clone();
        let card_title = card_title_for_nav.clone();
        let card_copy = card_copy_for_nav.clone();
        let open_kde = open_kde_for_nav.clone();
        let status = status_for_nav.clone();
        button.connect_clicked(move |_| {
            let section = &SECTIONS[index];
            for (button_index, candidate) in all_buttons.iter().enumerate() {
                if button_index == index {
                    candidate.add_css_class("selected");
                } else {
                    candidate.remove_css_class("selected");
                }
            }

            card_title.set_text(tr(section.title).as_ref());
            card_copy.set_text(tr(section.description).as_ref());
            open_kde.set_sensitive(section.delegates_to_kde);
            open_kde.set_label(
                tr(if section.delegates_to_kde {
                    "Open System Settings"
                } else {
                    "Not available yet"
                })
                .as_ref(),
            );
            status.set_text(
                tr(if section.delegates_to_kde {
                    "Open KDE System Settings for this area."
                } else {
                    "This section is not implemented yet."
                })
                .as_ref(),
            );
        });
    }

    let window = ApplicationWindow::builder()
        .application(app)
        .title(tr("Ready Settings").as_ref())
        .default_width(1040)
        .default_height(720)
        .child(&root)
        .build();

    window.present();
}
