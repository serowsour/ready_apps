use gst::prelude::*;
use gstreamer as gst;
use gtk::glib;
use gtk::prelude::*;
use readyos_ui::{install_styles, tr};
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation};
use std::{cell::RefCell, rc::Rc, time::Duration};

const APP_ID: &str = "org.readyos.camera";
const PREVIEW_PIPELINE: &str =
    "pipewiresrc do-timestamp=true ! videoconvert ! autovideosink sync=false";

fn start_preview() -> Result<gst::Pipeline, String> {
    gst::init().map_err(|error| format!("Inizializzazione video non riuscita: {error}"))?;

    let element = gst::parse::launch(PREVIEW_PIPELINE)
        .map_err(|error| format!("PipeWire/GStreamer non disponibili: {error}"))?;
    let pipeline = element
        .downcast::<gst::Pipeline>()
        .map_err(|_| "GStreamer non ha creato una pipeline video valida.".to_owned())?;

    pipeline
        .set_state(gst::State::Playing)
        .map_err(|error| format!("Could not start the preview: {error}"))?;

    Ok(pipeline)
}

fn stop_preview(pipeline: gst::Pipeline) {
    let _ = pipeline.set_state(gst::State::Null);
}

fn build_ui(app: &Application) {
    install_styles();
    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let title = Label::new(Some(tr("Ready Camera").as_ref()));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let explanation = Label::new(Some(
        "Preview the default video device through PipeWire. The camera starts only after you press Start preview; video appears in a separate window.",
    ));
    explanation.set_wrap(true);
    explanation.set_halign(gtk::Align::Start);
    explanation.add_css_class("dim-label");
    root.append(&explanation);

    let status = Label::new(Some(tr("Camera inattiva").as_ref()));
    status.set_halign(gtk::Align::Start);
    root.append(&status);

    let actions = GtkBox::new(Orientation::Horizontal, 8);
    let start = Button::with_label(tr("Start preview").as_ref());
    let stop = Button::with_label(tr("Ferma").as_ref());
    stop.set_sensitive(false);
    actions.append(&start);
    actions.append(&stop);
    root.append(&actions);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready Camera")
        .default_width(460)
        .default_height(260)
        .resizable(false)
        .child(&root)
        .build();

    let pipeline = Rc::new(RefCell::new(None::<gst::Pipeline>));

    start.connect_clicked({
        let pipeline = Rc::clone(&pipeline);
        let status = status.clone();
        let start = start.clone();
        let stop = stop.clone();
        move |_| {
            if pipeline.borrow().is_some() {
                return;
            }

            match start_preview() {
                Ok(active_pipeline) => {
                    *pipeline.borrow_mut() = Some(active_pipeline);
                    status.set_text(tr("● Preview active · default video device").as_ref());
                    start.set_sensitive(false);
                    stop.set_sensitive(true);
                }
                Err(error) => status.set_text(&error),
            }
        }
    });

    stop.connect_clicked({
        let pipeline = Rc::clone(&pipeline);
        let status = status.clone();
        let start = start.clone();
        let stop = stop.clone();
        move |_| {
            if let Some(active_pipeline) = pipeline.borrow_mut().take() {
                stop_preview(active_pipeline);
            }
            status.set_text(tr("Anteprima fermata").as_ref());
            start.set_sensitive(true);
            stop.set_sensitive(false);
        }
    });

    let poll_pipeline = Rc::clone(&pipeline);
    let poll_status = status.clone();
    let poll_start = start.clone();
    let poll_stop = stop.clone();
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let message = poll_pipeline
            .borrow()
            .as_ref()
            .and_then(gst::Pipeline::bus)
            .and_then(|bus| bus.pop());

        if let Some(message) = message {
            match message.view() {
                gst::MessageView::Error(error) => {
                    let description = format!("Anteprima interrotta: {}", error.error());
                    if let Some(active_pipeline) = poll_pipeline.borrow_mut().take() {
                        stop_preview(active_pipeline);
                    }
                    poll_status.set_text(&description);
                    poll_start.set_sensitive(true);
                    poll_stop.set_sensitive(false);
                }
                gst::MessageView::Eos(_) => {
                    if let Some(active_pipeline) = poll_pipeline.borrow_mut().take() {
                        stop_preview(active_pipeline);
                    }
                    poll_status.set_text(tr("The video stream has ended.").as_ref());
                    poll_start.set_sensitive(true);
                    poll_stop.set_sensitive(false);
                }
                _ => {}
            }
        }
        glib::ControlFlow::Continue
    });

    window.connect_close_request({
        let pipeline = Rc::clone(&pipeline);
        move |_| {
            if let Some(active_pipeline) = pipeline.borrow_mut().take() {
                stop_preview(active_pipeline);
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
    use super::PREVIEW_PIPELINE;

    #[test]
    fn preview_uses_pipewire_and_never_opens_a_recording_sink() {
        assert!(PREVIEW_PIPELINE.starts_with("pipewiresrc"));
        assert!(PREVIEW_PIPELINE.contains("autovideosink"));
        assert!(!PREVIEW_PIPELINE.contains("filesink"));
        assert!(!PREVIEW_PIPELINE.contains("x264enc"));
    }
}
