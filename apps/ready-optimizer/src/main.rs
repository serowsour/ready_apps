use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation, ScrolledWindow,
    TextView,
};
use readyos_system::{collect_snapshot, format_report, recommendations};
use readyos_ui::{install_styles, tr};

const APP_ID: &str = "org.readyos.optimizer";

fn build_report() -> String {
    let snapshot = collect_snapshot();
    let mut report = format_report(&snapshot);
    report.push_str(&format!("\n\n{}\n", tr("SUGGESTIONS")));
    for recommendation in recommendations(&snapshot) {
        report.push_str("• ");
        report.push_str(&recommendation);
        report.push('\n');
    }
    report
}

fn build_ui(app: &Application) {
    install_styles();

    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(18);
    root.set_margin_bottom(18);
    root.set_margin_start(18);
    root.set_margin_end(18);

    let header = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::new(Some("Ready Optimizer"));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    title.set_hexpand(true);
    header.append(&title);

    let refresh = Button::with_label(tr("Refresh").as_ref());
    header.append(&refresh);
    root.append(&header);

    let explanation = Label::new(Some(
        tr("Lightweight, read-only checks. No process or service is modified.").as_ref(),
    ));
    explanation.set_halign(gtk::Align::Start);
    explanation.set_wrap(true);
    explanation.add_css_class("dim-label");
    root.append(&explanation);

    let output = TextView::new();
    output.set_editable(false);
    output.set_cursor_visible(false);
    output.set_monospace(true);
    output.set_wrap_mode(gtk::WrapMode::WordChar);
    output.set_vexpand(true);
    output.buffer().set_text(&build_report());

    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_child(Some(&output));
    root.append(&scroll);

    let window = ApplicationWindow::builder()
        .application(app)
        .title(tr("Ready Optimizer").as_ref())
        .default_width(620)
        .default_height(440)
        .child(&root)
        .build();

    refresh.connect_clicked({
        let output = output.clone();
        move |_| output.buffer().set_text(&build_report())
    });

    window.present();
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}
