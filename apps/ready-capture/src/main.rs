use readyos_ui::{install_styles, tr};
use gtk::glib;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation};
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

const APP_ID: &str = "org.readyos.capture";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptureMode {
    Fullscreen,
    ActiveWindow,
    Region,
}

impl CaptureMode {
    fn argument(self) -> &'static str {
        match self {
            Self::Fullscreen => "--fullscreen",
            Self::ActiveWindow => "--activewindow",
            Self::Region => "--region",
        }
    }
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    install_styles();
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let title = Label::new(Some(tr("Acquisisci schermata").as_ref()));
    title.set_halign(gtk::Align::Start);
    title.add_css_class("title-2");
    root.append(&title);

    let description = Label::new(Some(
        "Choose what to capture. Spectacle handles capture and editing.",
    ));
    description.set_wrap(true);
    description.set_halign(gtk::Align::Start);
    description.add_css_class("dim-label");
    root.append(&description);

    let status = Label::new(Some(tr("Pronto").as_ref()));
    status.set_halign(gtk::Align::Start);
    status.add_css_class("dim-label");

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready Capture")
        .default_width(420)
        .default_height(260)
        .resizable(false)
        .child(&root)
        .build();

    for (label, mode) in [
        ("Schermo intero", CaptureMode::Fullscreen),
        ("Active window", CaptureMode::ActiveWindow),
        ("Select an area", CaptureMode::Region),
    ] {
        let button = Button::with_label(label);
        button.set_halign(gtk::Align::Fill);
        button.set_hexpand(true);
        root.append(&button);

        let parent = window.clone();
        let status_label = status.clone();
        button.connect_clicked(move |_| {
            start_capture(&parent, &status_label, mode);
        });
    }

    root.append(&status);
    window.present();
}

fn start_capture(window: &ApplicationWindow, status: &Label, mode: CaptureMode) {
    let child = match Command::new("spectacle").arg(mode.argument()).spawn() {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            status.set_text(tr("Spectacle is not installed.").as_ref());
            return;
        }
        Err(error) => {
            status.set_text(&format!("Could not start Spectacle: {error}"));
            return;
        }
    };

    window.set_visible(false);
    let child = Rc::new(RefCell::new(Some(child)));
    let parent = window.clone();
    let status_label = status.clone();

    glib::timeout_add_local(Duration::from_millis(150), move || {
        let (finished, error_message) = {
            let mut slot = child.borrow_mut();
            match slot.as_mut() {
                Some(process) => match process.try_wait() {
                    Ok(Some(_)) => (true, None),
                    Ok(None) => (false, None),
                    Err(error) => (
                        true,
                        Some(format!("Errore durante l'acquisizione: {error}")),
                    ),
                },
                None => (true, None),
            }
        };

        if finished {
            child.borrow_mut().take();
            parent.present();
            status_label.set_text(
                error_message
                    .as_deref()
                    .unwrap_or("Capture finished."),
            );
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

#[cfg(test)]
mod tests {
    use super::CaptureMode;

    #[test]
    fn each_mode_maps_to_a_supported_spectacle_argument() {
        assert_eq!(CaptureMode::Fullscreen.argument(), "--fullscreen");
        assert_eq!(CaptureMode::ActiveWindow.argument(), "--activewindow");
        assert_eq!(CaptureMode::Region.argument(), "--region");
    }

    #[test]
    fn capture_arguments_are_single_fixed_values() {
        for mode in [
            CaptureMode::Fullscreen,
            CaptureMode::ActiveWindow,
            CaptureMode::Region,
        ] {
            let argument = mode.argument();
            assert!(argument.starts_with("--"));
            assert!(!argument.contains(' '));
        }
    }
}
