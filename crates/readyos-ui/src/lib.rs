use std::{borrow::Cow, collections::HashMap, fs, path::PathBuf, sync::OnceLock};

static TRANSLATIONS: OnceLock<HashMap<String, String>> = OnceLock::new();

fn locale_name() -> String {
    let raw = std::env::var("LC_ALL")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var("LC_MESSAGES").ok())
        .or_else(|| std::env::var("LANG").ok())
        .unwrap_or_else(|| "en".to_owned());
    let language = raw
        .split('.')
        .next()
        .unwrap_or("en")
        .split('@')
        .next()
        .unwrap_or("en");

    if language.is_empty()
        || !language
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        "en".to_owned()
    } else {
        language.to_owned()
    }
}

fn load_translations() -> HashMap<String, String> {
    let locale = locale_name();
    let mut candidates = Vec::new();

    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
        candidates.push(
            PathBuf::from(data_home)
                .join("readyos/translations")
                .join(format!("{locale}.json")),
        );
    } else if let Some(home) = std::env::var_os("HOME") {
        candidates.push(
            PathBuf::from(home)
                .join(".local/share/readyos/translations")
                .join(format!("{locale}.json")),
        );
    }

    candidates
        .push(PathBuf::from("/usr/share/readyos/translations").join(format!("{locale}.json")));

    for path in candidates {
        let Ok(contents) = fs::read_to_string(path) else {
            continue;
        };
        if let Ok(translations) = serde_json::from_str::<HashMap<String, String>>(&contents) {
            return translations;
        }
    }

    HashMap::new()
}

/// Translate an English source string using the selected Ready OS locale.
/// Missing or empty values fall back to the English source text.
pub fn tr(message: &str) -> Cow<'_, str> {
    match TRANSLATIONS.get_or_init(load_translations).get(message) {
        Some(translated) if !translated.is_empty() => Cow::Owned(translated.clone()),
        _ => Cow::Borrowed(message),
    }
}

/// Install a compact stylesheet while keeping the active GTK theme responsible
/// for light/dark colours, contrast and native widget rendering.
pub fn install_styles() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };

    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("../resources/readyos.css"));
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

#[cfg(test)]
mod tests {
    use super::locale_name;

    #[test]
    fn locale_names_are_safe_file_name_components() {
        assert!(
            locale_name()
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        );
    }
}
