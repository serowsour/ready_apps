use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, FileChooserAction, FileChooserNative,
    FileFilter, Label, Orientation, Picture, ScrolledWindow,
};
use readyos_ui::install_styles;
use std::{fs, path::Path};

const APP_ID: &str = "org.readyos.gallery";
const MAX_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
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

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);
    root.add_css_class("ready-window");

    let title = Label::new(Some("Gallery"));
    title.add_css_class("ready-eyebrow");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let toolbar = GtkBox::new(Orientation::Horizontal, 10);
    let open_button = Button::with_label("Open image…");
    open_button.add_css_class("ready-primary");
    toolbar.append(&open_button);

    let status = Label::new(Some("Select an image"));
    status.add_css_class("ready-muted");
    status.set_halign(gtk::Align::Start);
    toolbar.append(&status);
    root.append(&toolbar);

    let picture = Picture::new();
    picture.set_can_shrink(true);
    picture.set_alternative_text(Some("Selected image preview"));

    let scroller = ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_child(Some(&picture));
    scroller.add_css_class("ready-image-surface");
    root.append(&scroller);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready Gallery")
        .default_width(1040)
        .default_height(720)
        .child(&root)
        .build();

    let parent = window.clone();
    let preview = picture.clone();
    let status_label = status.clone();
    open_button.connect_clicked(move |_| {
        let dialog = FileChooserNative::new(
            Some("Open image"),
            Some(&parent),
            FileChooserAction::Open,
            Some("Open"),
            Some("Cancel"),
        );

        let filter = FileFilter::new();
        filter.set_name(Some("Images"));
        for mime in SUPPORTED_IMAGE_MIME_TYPES {
            filter.add_mime_type(mime);
        }
        dialog.add_filter(&filter);

        let preview = preview.clone();
        let status_label = status_label.clone();
        dialog.connect_response(move |chooser, response| {
            if response == gtk::ResponseType::Accept
                && let Some(file) = chooser.file()
            {
                let display_name = file
                    .basename()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Selected image".to_owned());

                let Some(path) = file.path() else {
                    status_label.set_text("Choose an image stored on this device.");
                    chooser.destroy();
                    return;
                };

                match validate_image_file(&path) {
                    Ok(()) => match gtk::gdk::Texture::from_file(&file) {
                        Ok(texture) => {
                            preview.set_paintable(Some(&texture));
                            status_label.set_text(&format!("Viewing {display_name}"));
                        }
                        Err(error) => {
                            status_label.set_text(&format!(
                                "Cannot display {display_name}: {error}"
                            ));
                        }
                    },
                    Err(error) => status_label.set_text(&error),
                }
            }
            chooser.destroy();
        });
        dialog.show();
    });

    window.present();
}

fn validate_image_file(path: &Path) -> Result<(), String> {
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Cannot inspect the selected image: {error}"))?;
    if !metadata.is_file() {
        return Err("The selected item is not a regular file.".to_owned());
    }
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err("This image is larger than the 64 MiB preview limit.".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{MAX_IMAGE_BYTES, SUPPORTED_IMAGE_MIME_TYPES, validate_image_file};
    use std::{fs, path::PathBuf};

    fn test_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "ready-gallery-{}-{name}",
            std::process::id()
        ))
    }

    #[test]
    fn production_filter_contains_supported_image_mime_types() {
        assert!(SUPPORTED_IMAGE_MIME_TYPES.contains(&"image/png"));
        assert!(SUPPORTED_IMAGE_MIME_TYPES.contains(&"image/jpeg"));
        assert!(SUPPORTED_IMAGE_MIME_TYPES.contains(&"image/webp"));
        assert!(SUPPORTED_IMAGE_MIME_TYPES.contains(&"image/svg+xml"));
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
