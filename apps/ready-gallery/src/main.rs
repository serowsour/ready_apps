use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, FileChooserAction, FileChooserNative,
    FileFilter, Label, Orientation, Picture, ScrolledWindow,
};
use readyos_ui::{install_styles, tr};
use std::{
    cell::{Cell, RefCell},
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

const APP_ID: &str = "org.readyos.gallery";
const MAX_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PREVIEW_DIMENSION: i32 = 4096;
const SUPPORTED_IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "svg",
];
const SUPPORTED_IMAGE_MIME_TYPES: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/tiff",
    "image/svg+xml",
];

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    install_styles();

    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);

    let title = Label::new(Some(tr("Ready Gallery").as_ref()));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let toolbar = GtkBox::new(Orientation::Horizontal, 8);
    let open_button = Button::with_label(tr("Open image…").as_ref());
    let previous_button = Button::with_label(tr("Precedente").as_ref());
    let next_button = Button::with_label(tr("Successiva").as_ref());
    let status = Label::new(Some(tr("Open an image to get started.").as_ref()));
    status.set_halign(gtk::Align::Start);
    status.set_hexpand(true);
    status.add_css_class("dim-label");
    toolbar.append(&open_button);
    toolbar.append(&previous_button);
    toolbar.append(&next_button);
    toolbar.append(&status);
    root.append(&toolbar);

    let picture = Picture::new();
    picture.set_can_shrink(true);
    picture.set_alternative_text(Some(tr("Preview of the selected image").as_ref()));

    let scroller = ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_child(Some(&picture));
    root.append(&scroller);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready Gallery")
        .default_width(1040)
        .default_height(720)
        .child(&root)
        .build();

    let images = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
    let current_index = Rc::new(Cell::new(0usize));

    let parent = window.clone();
    let preview = picture.clone();
    let status_label = status.clone();
    let image_list = Rc::clone(&images);
    let selected_index = Rc::clone(&current_index);
    open_button.connect_clicked(move |_| {
        let dialog = FileChooserNative::new(
            Some(tr("Open image").as_ref()),
            Some(&parent),
            FileChooserAction::Open,
            Some(tr("Open").as_ref()),
            Some("Undo"),
        );

        let filter = FileFilter::new();
        filter.set_name(Some("Immagini"));
        for mime in SUPPORTED_IMAGE_MIME_TYPES {
            filter.add_mime_type(mime);
        }
        dialog.add_filter(&filter);

        let preview = preview.clone();
        let status_label = status_label.clone();
        let image_list = Rc::clone(&image_list);
        let selected_index = Rc::clone(&selected_index);
        dialog.connect_response(move |chooser, response| {
            if response == gtk::ResponseType::Accept
                && let Some(file) = chooser.file()
            {
                let Some(path) = file.path() else {
                    status_label.set_text(tr("Choose a file saved on this device.").as_ref());
                    chooser.destroy();
                    return;
                };

                match list_images_in_parent(&path) {
                    Ok(paths) => {
                        let index = paths.iter().position(|candidate| candidate == &path);
                        if let Some(index) = index {
                            *image_list.borrow_mut() = paths;
                            selected_index.set(index);
                            load_current(&image_list, &selected_index, &preview, &status_label);
                        } else {
                            status_label.set_text(
                                tr("The selected file is not a supported image.").as_ref(),
                            );
                        }
                    }
                    Err(error) => status_label.set_text(&error),
                }
            }
            chooser.destroy();
        });
        dialog.show();
    });

    previous_button.connect_clicked({
        let images = Rc::clone(&images);
        let index = Rc::clone(&current_index);
        let preview = picture.clone();
        let status = status.clone();
        move |_| {
            let count = images.borrow().len();
            if count == 0 {
                return;
            }
            index.set(index.get().saturating_sub(1));
            load_current(&images, &index, &preview, &status);
        }
    });

    next_button.connect_clicked({
        let images = Rc::clone(&images);
        let index = Rc::clone(&current_index);
        let preview = picture.clone();
        let status = status.clone();
        move |_| {
            let count = images.borrow().len();
            if count == 0 {
                return;
            }
            index.set((index.get() + 1).min(count - 1));
            load_current(&images, &index, &preview, &status);
        }
    });

    window.present();
}

fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            SUPPORTED_IMAGE_EXTENSIONS
                .iter()
                .any(|supported| extension.eq_ignore_ascii_case(supported))
        })
}

fn list_images_in_parent(selected: &Path) -> Result<Vec<PathBuf>, String> {
    if !selected.is_file() || !is_supported_image(selected) {
        return Err("The selected file is not a supported image.".to_owned());
    }
    let parent = selected
        .parent()
        .ok_or_else(|| "The image folder is unavailable.".to_owned())?;
    let mut paths = Vec::new();

    for entry in
        fs::read_dir(parent).map_err(|error| format!("Could not read the folder: {error}"))?
    {
        let entry =
            entry.map_err(|error| format!("Errore durante la lettura della cartella: {error}"))?;
        let path = entry.path();
        if path.is_file() && is_supported_image(&path) && validate_image_file(&path).is_ok() {
            paths.push(path);
        }
    }

    paths.sort();
    if paths.is_empty() {
        return Err("No supported images were found in this folder.".to_owned());
    }
    Ok(paths)
}

fn load_current(
    images: &Rc<RefCell<Vec<PathBuf>>>,
    index: &Rc<Cell<usize>>,
    picture: &Picture,
    status: &Label,
) {
    let path = {
        let paths = images.borrow();
        let Some(path) = paths.get(index.get()) else {
            status.set_text(tr("No image selected.").as_ref());
            return;
        };
        path.clone()
    };

    if let Err(error) = validate_image_file(&path) {
        status.set_text(&error);
        return;
    }

    match gdk_pixbuf::Pixbuf::from_file_at_scale(
        &path,
        MAX_PREVIEW_DIMENSION,
        MAX_PREVIEW_DIMENSION,
        true,
    ) {
        Ok(pixbuf) => {
            let texture = gtk::gdk::Texture::for_pixbuf(&pixbuf);
            let name = path
                .file_name()
                .map(|value| value.to_string_lossy())
                .unwrap_or_default();
            picture.set_paintable(Some(&texture));
            let count = images.borrow().len();
            status.set_text(&format!("{} · {} di {}", name, index.get() + 1, count));
        }
        Err(error) => {
            status.set_text(&format!("Could not decode the image: {error}"));
        }
    }
}

fn validate_image_file(path: &Path) -> Result<(), String> {
    let metadata =
        fs::metadata(path).map_err(|error| format!("Could not read the file: {error}"))?;
    if !metadata.is_file() {
        return Err("The selected item is not a regular file.".to_owned());
    }
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err("L'immagine supera il limite di 64 MiB.".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_IMAGE_BYTES, SUPPORTED_IMAGE_MIME_TYPES, is_supported_image, validate_image_file,
    };
    use std::{
        fs,
        path::{Path, PathBuf},
    };

    fn test_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ready-gallery-{}-{name}", std::process::id()))
    }

    #[test]
    fn production_filter_contains_common_image_mime_types() {
        assert!(SUPPORTED_IMAGE_MIME_TYPES.contains(&"image/png"));
        assert!(SUPPORTED_IMAGE_MIME_TYPES.contains(&"image/jpeg"));
        assert!(SUPPORTED_IMAGE_MIME_TYPES.contains(&"image/webp"));
        assert!(SUPPORTED_IMAGE_MIME_TYPES.contains(&"image/svg+xml"));
    }

    #[test]
    fn image_extension_matching_is_case_insensitive() {
        assert!(is_supported_image(Path::new("image.PNG")));
        assert!(is_supported_image(Path::new("image.jpeg")));
        assert!(!is_supported_image(Path::new("notes.txt")));
    }

    #[test]
    fn image_size_limit_accepts_small_files() {
        let path = test_path("small.png");
        fs::write(&path, b"not-a-real-image").unwrap();
        assert!(validate_image_file(&path).is_ok());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn image_size_limit_rejects_oversized_files() {
        let path = test_path("large.png");
        fs::write(&path, vec![0_u8; MAX_IMAGE_BYTES as usize + 1]).unwrap();
        assert!(validate_image_file(&path).unwrap_err().contains("64 MiB"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn missing_image_returns_a_clear_error() {
        let path = test_path("missing.png");
        assert!(validate_image_file(&path).is_err());
    }
}
