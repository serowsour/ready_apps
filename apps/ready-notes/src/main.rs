use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, FileChooserAction, FileChooserNative,
    Label, MessageDialog, MessageType, Orientation, ScrolledWindow, TextBuffer, TextView,
};
use readyos_ui::{install_styles, tr};
use std::{
    cell::Cell,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

const APP_ID: &str = "org.readyos.notes";
const MAX_NOTE_BYTES: u64 = 5 * 1024 * 1024;
static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    install_styles();

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);
    root.add_css_class("ready-window");

    let title = Label::new(Some(tr("Notes").as_ref()));
    title.add_css_class("ready-eyebrow");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let toolbar = GtkBox::new(Orientation::Horizontal, 8);
    let new_button = Button::with_label(tr("New").as_ref());
    let open_button = Button::with_label(tr("Open…").as_ref());
    let save_button = Button::with_label(tr("Save As…").as_ref());
    for button in [&new_button, &open_button, &save_button] {
        button.add_css_class("ready-action");
        toolbar.append(button);
    }
    root.append(&toolbar);

    let buffer = TextBuffer::new(None);
    let dirty = Rc::new(Cell::new(false));
    buffer.connect_changed({
        let dirty = Rc::clone(&dirty);
        move |_| dirty.set(true)
    });

    let editor = TextView::with_buffer(&buffer);
    editor.set_wrap_mode(gtk::WrapMode::WordChar);
    editor.set_monospace(false);
    editor.set_left_margin(18);
    editor.set_right_margin(18);
    editor.set_top_margin(18);
    editor.set_bottom_margin(18);
    editor.add_css_class("ready-editor");

    let scroll = ScrolledWindow::new();
    scroll.set_hexpand(true);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&editor));
    scroll.add_css_class("ready-editor-frame");
    root.append(&scroll);

    let status = Label::new(Some(tr("New note").as_ref()));
    status.add_css_class("ready-muted");
    status.set_halign(gtk::Align::Start);
    root.append(&status);

    let window = ApplicationWindow::builder()
        .application(app)
        .title(tr("Ready Notes").as_ref())
        .default_width(920)
        .default_height(700)
        .child(&root)
        .build();

    new_button.connect_clicked({
        let window = window.clone();
        let buffer = buffer.clone();
        let dirty = Rc::clone(&dirty);
        let status = status.clone();
        move |_| {
            let buffer = buffer.clone();
            let dirty = Rc::clone(&dirty);
            let status = status.clone();
            let dirty_for_action = Rc::clone(&dirty);
            confirm_discard(&window, &dirty, move || {
                buffer.set_text("");
                dirty_for_action.set(false);
                status.set_text(tr("New note — not saved").as_ref());
            });
        }
    });

    open_button.connect_clicked({
        let window = window.clone();
        let buffer = buffer.clone();
        let dirty = Rc::clone(&dirty);
        let status = status.clone();
        move |_| {
            let window = window.clone();
            let buffer = buffer.clone();
            let dirty = Rc::clone(&dirty);
            let status = status.clone();
            let window_for_action = window.clone();
            let dirty_for_action = Rc::clone(&dirty);
            confirm_discard(&window, &dirty, move || {
                open_note_dialog(&window_for_action, &buffer, &status, &dirty_for_action);
            });
        }
    });

    save_button.connect_clicked({
        let window = window.clone();
        let buffer = buffer.clone();
        let dirty = Rc::clone(&dirty);
        let status = status.clone();
        move |_| {
            let dialog = FileChooserNative::new(
                Some(tr("Save note").as_ref()),
                Some(&window),
                FileChooserAction::Save,
                Some(tr("Save").as_ref()),
                Some(tr("Cancel").as_ref()),
            );
            dialog.set_current_name("Notes.md");
            let buffer = buffer.clone();
            let dirty = Rc::clone(&dirty);
            let status = status.clone();
            dialog.connect_response(move |chooser, response| {
                if response == gtk::ResponseType::Accept
                    && let Some(file) = chooser.file()
                {
                    match file.path() {
                        Some(path) => {
                            let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
                            match save_note(&path, text.as_str()) {
                                Ok(()) => {
                                    dirty.set(false);
                                    status.set_text(&format!("{} {}", tr("Saved"), path.display()));
                                }
                                Err(error) => status.set_text(&error),
                            }
                        }
                        None => status
                            .set_text(tr("Choose a local destination to save this note.").as_ref()),
                    }
                }
                chooser.destroy();
            });
            dialog.show();
        }
    });

    window.present();
}

fn confirm_discard(
    parent: &ApplicationWindow,
    dirty: &Rc<Cell<bool>>,
    on_discard: impl Fn() + 'static,
) {
    if !dirty.get() {
        on_discard();
        return;
    }

    let dialog = MessageDialog::builder()
        .transient_for(parent)
        .modal(true)
        .message_type(MessageType::Warning)
        .buttons(gtk::ButtonsType::None)
        .text(tr("Discard unsaved changes?").as_ref())
        .secondary_text(tr("The current note has changes that have not been saved.").as_ref())
        .build();
    dialog.add_button(tr("Keep editing").as_ref(), gtk::ResponseType::Cancel);
    dialog.add_button(tr("Discard").as_ref(), gtk::ResponseType::Accept);

    let dirty = Rc::clone(dirty);
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept {
            dirty.set(false);
            on_discard();
        }
        dialog.close();
    });
    dialog.present();
}

fn open_note_dialog(
    parent: &ApplicationWindow,
    buffer: &TextBuffer,
    status: &Label,
    dirty: &Rc<Cell<bool>>,
) {
    let dialog = FileChooserNative::new(
        Some(tr("Open note").as_ref()),
        Some(parent),
        FileChooserAction::Open,
        Some(tr("Open").as_ref()),
        Some(tr("Cancel").as_ref()),
    );
    let buffer = buffer.clone();
    let status = status.clone();
    let dirty = Rc::clone(dirty);
    dialog.connect_response(move |chooser, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = chooser.file()
        {
            match file.path() {
                Some(path) => match read_note(&path) {
                    Ok(text) => {
                        buffer.set_text(&text);
                        dirty.set(false);
                        status.set_text(&format!("{} {}", tr("Opened"), path.display()));
                    }
                    Err(error) => status.set_text(&error),
                },
                None => status.set_text(tr("The selected document is not a local file.").as_ref()),
            }
        }
        chooser.destroy();
    });
    dialog.show();
}

fn read_note(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|error| format!("Cannot open this note: {error}"))?;
    let mut bytes = Vec::with_capacity(8192);
    file.take(MAX_NOTE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Cannot read this note: {error}"))?;

    if bytes.len() as u64 > MAX_NOTE_BYTES {
        return Err("This note is larger than the 5 MiB safety limit.".to_owned());
    }

    String::from_utf8(bytes).map_err(|_| "This note is not valid UTF-8 text.".to_owned())
}

fn save_note(path: &Path, contents: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .ok_or_else(|| "Choose a valid file name.".to_owned())?
        .to_string_lossy();

    let (temporary_path, mut temporary_file) = loop {
        let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".{file_name}.readyos-{}-{sequence}.tmp",
            std::process::id()
        ));

        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!("Cannot create a temporary note file: {error}"));
            }
        }
    };

    let write_result = temporary_file
        .write_all(contents.as_bytes())
        .and_then(|_| temporary_file.sync_all());
    drop(temporary_file);

    if let Err(error) = write_result {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!(
            "Save failed before replacing the original file: {error}"
        ));
    }

    if let Err(error) = fs::rename(&temporary_path, path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!("Cannot replace the note safely: {error}"));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MAX_NOTE_BYTES, read_note, save_note};
    use std::{fs, path::PathBuf};

    fn test_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ready-notes-{}-{name}.md", std::process::id()))
    }

    #[test]
    fn reads_utf8_markdown() {
        let path = test_path("utf8");
        fs::write(&path, "# Ready OS\nHello").unwrap();
        assert_eq!(read_note(&path).unwrap(), "# Ready OS\nHello");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn rejects_notes_larger_than_the_limit() {
        let path = test_path("oversize");
        fs::write(&path, vec![b'x'; MAX_NOTE_BYTES as usize + 1]).unwrap();
        assert!(read_note(&path).unwrap_err().contains("5 MiB"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn rejects_invalid_utf8() {
        let path = test_path("invalid-utf8");
        fs::write(&path, [0xff, 0xfe, 0xfd]).unwrap();
        assert!(read_note(&path).unwrap_err().contains("UTF-8"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn save_replaces_a_note_with_complete_contents() {
        let path = test_path("atomic-save");
        fs::write(&path, "old contents").unwrap();
        save_note(&path, "new contents").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new contents");
        let _ = fs::remove_file(path);
    }
}
