use gtk::gdk;
use gtk::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};

/// Install the shared Ready OS GTK style in the current display.
///
/// Applications call this once before creating their widgets. The stylesheet
/// intentionally uses matte palette-derived surfaces, restrained borders and
/// a single muted accent instead of decorative gradients or glow. All release
/// profile settings are defined once at the workspace root.
pub fn install_styles() {
    let provider = CssProvider::new();
    #[allow(deprecated)]
    provider.load_from_data(include_str!("../resources/readyos.css"));

    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
