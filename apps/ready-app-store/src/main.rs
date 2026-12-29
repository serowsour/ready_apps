use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Label, Orientation};

const APP_ID: &str = "org.readyos.app-store";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceTrust {
    ArchOfficial,
    ReadyOsSigned,
    FlatpakPublisher,
    CommunityRecipe,
}

impl SourceTrust {
    fn label(self) -> &'static str {
        match self {
            Self::ArchOfficial => "Arch ufficiale · firma pacman",
            Self::ReadyOsSigned => "Ready OS · repository firmato",
            Self::FlatpakPublisher => "Flatpak · publisher da verificare",
            Self::CommunityRecipe => "Community/AUR · non ufficiale",
        }
    }

    fn install_allowed(self) -> bool {
        let _ = self;
        false
    }
}

fn build_ui(app: &Application) {
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let title = Label::new(Some("Ready App Store"));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let unavailable = Label::new(Some(
        "Il catalogo Ready OS non è ancora disponibile. Il repository firmato e la verifica delle firme non sono configurati: l'installazione è quindi disattivata.",
    ));
    unavailable.set_wrap(true);
    unavailable.set_halign(gtk::Align::Start);
    unavailable.add_css_class("dim-label");
    root.append(&unavailable);

    let section = Label::new(Some("Origine dei pacchetti"));
    section.set_halign(gtk::Align::Start);
    section.add_css_class("heading");
    root.append(&section);

    for source in [
        SourceTrust::ArchOfficial,
        SourceTrust::ReadyOsSigned,
        SourceTrust::FlatpakPublisher,
        SourceTrust::CommunityRecipe,
    ] {
        let install_status = if source.install_allowed() {
            "Disponibile"
        } else {
            "Installazione disattivata"
        };
        let row = Label::new(Some(&format!("{} · {}", source.label(), install_status)));
        row.set_halign(gtk::Align::Start);
        root.append(&row);
    }

    let note = Label::new(Some(
        "Nessun pulsante di installazione è attivo. Un'etichetta di fiducia comparirà soltanto dopo la verifica della provenienza e della firma.",
    ));
    note.set_wrap(true);
    note.set_halign(gtk::Align::Start);
    note.add_css_class("dim-label");
    root.append(&note);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready App Store")
        .default_width(560)
        .default_height(360)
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
    use super::SourceTrust;

    #[test]
    fn ready_os_install_stays_disabled_without_signed_repository() {
        assert!(!SourceTrust::ReadyOsSigned.install_allowed());
        assert!(!SourceTrust::ArchOfficial.install_allowed());
    }

    #[test]
    fn community_sources_are_never_mislabeled_as_ready_os_official() {
        assert!(!SourceTrust::CommunityRecipe.install_allowed());
        assert!(!SourceTrust::FlatpakPublisher.install_allowed());
    }

    #[test]
    fn source_labels_are_explicit() {
        assert!(SourceTrust::ArchOfficial.label().contains("Arch"));
        assert!(
            SourceTrust::CommunityRecipe
                .label()
                .contains("non ufficiale")
        );
    }
}
