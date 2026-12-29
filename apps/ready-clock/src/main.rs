use chrono::Local;
use gtk::glib;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation};
use readyos_ui::{install_styles, tr};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

const APP_ID: &str = "org.readyos.clock";

#[derive(Default)]
struct Stopwatch {
    accumulated: Duration,
    started_at: Option<Instant>,
}

impl Stopwatch {
    fn elapsed(&self) -> Duration {
        self.accumulated
            + self
                .started_at
                .map(|value| value.elapsed())
                .unwrap_or_default()
    }

    fn toggle(&mut self) {
        match self.started_at.take() {
            Some(started) => self.accumulated += started.elapsed(),
            None => self.started_at = Some(Instant::now()),
        }
    }

    fn reset(&mut self) {
        self.accumulated = Duration::ZERO;
        self.started_at = None;
    }

    fn is_running(&self) -> bool {
        self.started_at.is_some()
    }
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &Application) {
    install_styles();

    let root = GtkBox::new(Orientation::Vertical, 18);
    root.set_margin_top(26);
    root.set_margin_bottom(26);
    root.set_margin_start(26);
    root.set_margin_end(26);
    root.add_css_class("ready-window");

    let title = Label::new(Some(tr("Clock").as_ref()));
    title.add_css_class("ready-eyebrow");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let time = Label::new(Some("--:--:--"));
    time.add_css_class("ready-time");
    time.set_halign(gtk::Align::Center);
    root.append(&time);

    let date = Label::new(Some(tr("Loading local date…").as_ref()));
    date.add_css_class("ready-date");
    date.set_halign(gtk::Align::Center);
    root.append(&date);

    let separator = gtk::Separator::new(Orientation::Horizontal);
    root.append(&separator);

    let stopwatch_title = Label::new(Some(tr("Stopwatch").as_ref()));
    stopwatch_title.add_css_class("ready-section-title");
    stopwatch_title.set_halign(gtk::Align::Start);
    root.append(&stopwatch_title);

    let stopwatch_label = Label::new(Some("00:00.0"));
    stopwatch_label.add_css_class("ready-stopwatch");
    stopwatch_label.set_halign(gtk::Align::Center);
    root.append(&stopwatch_label);

    let actions = GtkBox::new(Orientation::Horizontal, 10);
    actions.set_halign(gtk::Align::Center);
    let start_button = Button::with_label(tr("Start").as_ref());
    start_button.add_css_class("ready-primary");
    let reset_button = Button::with_label(tr("Reset").as_ref());
    reset_button.add_css_class("ready-secondary");
    actions.append(&start_button);
    actions.append(&reset_button);
    root.append(&actions);

    let state = Rc::new(RefCell::new(Stopwatch::default()));

    let stopwatch_timer: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));

    start_button.connect_clicked({
        let state = Rc::clone(&state);
        let timer = Rc::clone(&stopwatch_timer);
        let button = start_button.clone();
        let label = stopwatch_label.clone();
        move |_| {
            let running = {
                let mut stopwatch = state.borrow_mut();
                stopwatch.toggle();
                stopwatch.is_running()
            };

            button.set_label(tr(if running { "Pause" } else { "Resume" }).as_ref());

            if running && timer.borrow().is_none() {
                let state_for_timer = Rc::clone(&state);
                let label_for_timer = label.clone();
                let source = glib::timeout_add_local(Duration::from_millis(100), move || {
                    let elapsed = state_for_timer.borrow().elapsed();
                    label_for_timer.set_text(&format_stopwatch(elapsed));
                    glib::ControlFlow::Continue
                });
                *timer.borrow_mut() = Some(source);
            } else if !running {
                if let Some(source) = timer.borrow_mut().take() {
                    source.remove();
                }
                label.set_text(&format_stopwatch(state.borrow().elapsed()));
            }
        }
    });

    reset_button.connect_clicked({
        let state = Rc::clone(&state);
        let timer = Rc::clone(&stopwatch_timer);
        let label = stopwatch_label.clone();
        let button = start_button.clone();
        move |_| {
            if let Some(source) = timer.borrow_mut().take() {
                source.remove();
            }
            state.borrow_mut().reset();
            label.set_text("00:00.0");
            button.set_label(tr("Start").as_ref());
        }
    });

    let now = Local::now();
    time.set_text(&now.format("%H:%M:%S").to_string());
    date.set_text(&now.format("%Y-%m-%d").to_string());

    let time_label = time.clone();
    let date_label = date.clone();
    glib::timeout_add_seconds_local(1, move || {
        let now = Local::now();
        time_label.set_text(&now.format("%H:%M:%S").to_string());
        date_label.set_text(&now.format("%Y-%m-%d").to_string());
        glib::ControlFlow::Continue
    });

    let window = ApplicationWindow::builder()
        .application(app)
        .title(tr("Ready Clock").as_ref())
        .default_width(520)
        .default_height(520)
        .child(&root)
        .build();
    window.present();
}

fn format_stopwatch(duration: Duration) -> String {
    let minutes = duration.as_secs() / 60;
    let seconds = duration.as_secs() % 60;
    let tenths = duration.subsec_millis() / 100;
    format!("{minutes:02}:{seconds:02}.{tenths}")
}

#[cfg(test)]
mod tests {
    use super::format_stopwatch;
    use std::time::Duration;

    #[test]
    fn stopwatch_formats_minutes_seconds_and_tenths() {
        assert_eq!(format_stopwatch(Duration::from_millis(125_500)), "02:05.5");
    }

    #[test]
    fn stopwatch_starts_at_zero() {
        assert_eq!(format_stopwatch(Duration::ZERO), "00:00.0");
    }

    #[test]
    fn paused_stopwatch_keeps_its_elapsed_duration() {
        let mut stopwatch = super::Stopwatch::default();
        stopwatch.toggle();
        std::thread::sleep(Duration::from_millis(15));
        stopwatch.toggle();

        let paused_elapsed = stopwatch.elapsed();
        assert!(!stopwatch.is_running());

        std::thread::sleep(Duration::from_millis(15));
        assert_eq!(stopwatch.elapsed(), paused_elapsed);
    }
}
