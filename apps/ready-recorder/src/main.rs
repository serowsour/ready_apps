use gtk::glib;
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, FileChooserAction, FileChooserNative,
    Label, Orientation,
};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    process::{Child, Command},
    rc::Rc,
    time::Duration,
};

const APP_ID: &str = "org.readyos.recorder";

#[derive(Default)]
struct RecorderState {
    child: Option<Child>,
    output_path: Option<PathBuf>,
}

fn wav_path(path: &Path) -> PathBuf {
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("wav"))
    {
        path.to_owned()
    } else {
        path.with_extension("wav")
    }
}

fn start_recording(path: &Path) -> Result<Child, String> {
    let path = wav_path(path);
    Command::new("pw-record")
        .arg("--rate=48000")
        .arg("--channels=2")
        .arg("--format=s16")
        .arg(path)
        .spawn()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                "PipeWire pw-record non è installato.".to_owned()
            } else {
                format!("Impossibile avviare la registrazione: {error}")
            }
        })
}

fn request_stop(state: &Rc<RefCell<RecorderState>>, status: &Label) {
    let recorder = state.borrow();
    let Some(child) = recorder.child.as_ref() else {
        return;
    };
    let Ok(pid) = i32::try_from(child.id()) else {
        status.set_text("PID del registratore non valido.");
        return;
    };

    match kill(Pid::from_raw(pid), Signal::SIGINT) {
        Ok(()) => {
            status.set_text("Chiusura del file audio…");
        }
        Err(error) => {
            status.set_text(&format!("Impossibile fermare il registratore: {error}"));
        }
    }
}

fn build_ui(app: &Application) {
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let title = Label::new(Some("Ready Recorder"));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let description = Label::new(Some(
        "Registra l'ingresso audio predefinito tramite PipeWire. La registrazione parte solo dopo aver premuto Registra e scelto il file.",
    ));
    description.set_wrap(true);
    description.set_halign(gtk::Align::Start);
    description.add_css_class("dim-label");
    root.append(&description);

    let status = Label::new(Some("Pronto · nessuna registrazione attiva"));
    status.set_halign(gtk::Align::Start);
    root.append(&status);

    let actions = GtkBox::new(Orientation::Horizontal, 8);
    let record = Button::with_label("Registra…");
    let stop = Button::with_label("Ferma");
    stop.set_sensitive(false);
    actions.append(&record);
    actions.append(&stop);
    root.append(&actions);

    let state = Rc::new(RefCell::new(RecorderState::default()));
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready Recorder")
        .default_width(460)
        .default_height(250)
        .resizable(false)
        .child(&root)
        .build();

    record.connect_clicked({
        let parent = window.clone();
        let state = Rc::clone(&state);
        let status = status.clone();
        let record_button = record.clone();
        let stop_button = stop.clone();
        move |_| {
            if state.borrow().child.is_some() {
                return;
            }

            let dialog = FileChooserNative::new(
                Some("Salva registrazione"),
                Some(&parent),
                FileChooserAction::Save,
                Some("Registra"),
                Some("Annulla"),
            );
            dialog.set_current_name("Registrazione.wav");

            let state = Rc::clone(&state);
            let status = status.clone();
            let record_button = record_button.clone();
            let stop_button = stop_button.clone();
            dialog.connect_response(move |chooser, response| {
                if response == gtk::ResponseType::Accept
                    && let Some(file) = chooser.file()
                {
                    if let Some(path) = file.path() {
                        match start_recording(&path) {
                            Ok(child) => {
                                let actual_path = wav_path(&path);
                                let mut recorder = state.borrow_mut();
                                recorder.child = Some(child);
                                recorder.output_path = Some(actual_path.clone());
                                status.set_text(&format!(
                                    "● Registrazione attiva · {}",
                                    actual_path.display()
                                ));
                                record_button.set_sensitive(false);
                                stop_button.set_sensitive(true);
                            }
                            Err(error) => status.set_text(&error),
                        }
                    } else {
                        status.set_text("Scegli una destinazione locale.");
                    }
                }
                chooser.destroy();
            });
            dialog.show();
        }
    });

    stop.connect_clicked({
        let state = Rc::clone(&state);
        let status = status.clone();
        move |_| request_stop(&state, &status)
    });

    let poll_state = Rc::clone(&state);
    let poll_status = status.clone();
    let record_button = record.clone();
    let stop_button = stop.clone();
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let finished = {
            let mut recorder = poll_state.borrow_mut();
            if let Some(child) = recorder.child.as_mut() {
                match child.try_wait() {
                    Ok(Some(exit)) => {
                        let path = recorder.output_path.take();
                        recorder.child.take();
                        Some((exit.success(), path))
                    }
                    Ok(None) => None,
                    Err(_) => {
                        let path = recorder.output_path.take();
                        recorder.child.take();
                        Some((false, path))
                    }
                }
            } else {
                None
            }
        };

        if let Some((success, path)) = finished {
            let message = if success {
                format!(
                    "Registrazione salvata · {}",
                    path.as_deref()
                        .unwrap_or(Path::new("file sconosciuto"))
                        .display()
                )
            } else {
                "La registrazione è terminata con un errore.".to_owned()
            };
            poll_status.set_text(&message);
            record_button.set_sensitive(true);
            stop_button.set_sensitive(false);
        }
        glib::ControlFlow::Continue
    });

    window.connect_close_request({
        let state = Rc::clone(&state);
        move |_| {
            let mut recorder = state.borrow_mut();
            if let Some(mut child) = recorder.child.take() {
                if let Ok(pid) = i32::try_from(child.id()) {
                    let _ = kill(Pid::from_raw(pid), Signal::SIGINT);
                }
                // Wait after SIGINT so pw-record can flush the WAV container footer.
                let _ = child.wait();
                recorder.output_path = None;
            }
            glib::Propagation::Proceed
        }
    });

    window.present();
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

#[cfg(test)]
mod tests {
    use super::wav_path;
    use std::path::Path;

    #[test]
    fn keeps_wav_extension_case_insensitively() {
        assert_eq!(
            wav_path(Path::new("/tmp/voice.WAV")),
            Path::new("/tmp/voice.WAV")
        );
    }

    #[test]
    fn adds_wav_extension_when_missing_or_different() {
        assert_eq!(
            wav_path(Path::new("/tmp/voice")),
            Path::new("/tmp/voice.wav")
        );
        assert_eq!(
            wav_path(Path::new("/tmp/voice.ogg")),
            Path::new("/tmp/voice.wav")
        );
    }
}
