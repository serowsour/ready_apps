use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation, ScrolledWindow,
};
use ready_installer_core::{DeviceSummary, inspect_devices};
use readyos_ui::install_styles;

const APP_ID: &str = "org.readyos.installer";

fn format_size(bytes: u64) -> String {
    let gib = bytes as f64 / 1024_f64.powi(3);
    format!("{gib:.1} GiB")
}

fn device_line(device: &DeviceSummary) -> String {
    let description = if device.model.is_empty() {
        device.name.clone()
    } else {
        format!("{} · {}", device.name, device.model)
    };
    let status = if device.hosts_current_system {
        " · disco del sistema corrente"
    } else if device.removable {
        " · rimovibile"
    } else if device.read_only {
        " · sola lettura"
    } else {
        ""
    };
    format!(
        "{} — {}{}\n{}",
        device.path,
        format_size(device.size_bytes),
        status,
        description
    )
}

fn load_device_text() -> String {
    match inspect_devices() {
        Ok(devices) if devices.is_empty() => {
            "Nessun disco fisso rilevato. Controlla la disponibilità dei dispositivi.".to_owned()
        }
        Ok(devices) => devices
            .iter()
            .map(device_line)
            .collect::<Vec<_>>()
            .join("\n\n"),
        Err(error) => format!("Inventario non disponibile: {error}"),
    }
}

fn build_ui(app: &Application) {
    install_styles();

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let title = Label::new(Some("Ready OS Installer"));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let warning = Label::new(Some(
        "Anteprima di installazione. Questa versione legge solo l'inventario dei dischi e non modifica partizioni, file system o dati.",
    ));
    warning.set_wrap(true);
    warning.set_halign(gtk::Align::Start);
    warning.add_css_class("dim-label");
    root.append(&warning);

    let refresh = Button::with_label("Rileva dischi");
    refresh.set_halign(gtk::Align::Start);
    root.append(&refresh);

    let output = gtk::TextView::new();
    output.set_editable(false);
    output.set_cursor_visible(false);
    output.set_monospace(true);
    output.set_wrap_mode(gtk::WrapMode::WordChar);
    output.set_vexpand(true);
    output.buffer().set_text(&load_device_text());

    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_child(Some(&output));
    root.append(&scroll);

    let status = Label::new(Some(
        "Nessuna operazione di installazione o formattazione è disponibile in questa build.",
    ));
    status.set_wrap(true);
    status.add_css_class("dim-label");
    status.set_halign(gtk::Align::Start);
    root.append(&status);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready OS Installer")
        .default_width(700)
        .default_height(500)
        .child(&root)
        .build();

    refresh.connect_clicked({
        let output = output.clone();
        move |_| output.buffer().set_text(&load_device_text())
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
    use super::{device_line, format_size};
    use ready_installer_core::DeviceSummary;

    #[test]
    fn disk_summary_labels_current_and_removable_devices() {
        let device = DeviceSummary {
            path: "/dev/sda".to_owned(),
            name: "sda".to_owned(),
            model: "Example SSD".to_owned(),
            size_bytes: 100 * 1024 * 1024 * 1024,
            removable: false,
            read_only: false,
            hosts_current_system: true,
        };
        let line = device_line(&device);
        assert!(line.contains("disco del sistema corrente"));
        assert!(line.contains("Example SSD"));
        assert_eq!(format_size(1024 * 1024 * 1024), "1.0 GiB");
    }
}
