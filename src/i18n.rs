//! Interface language: the OS default until the user picks one in Settings.

use crate::settings::Settings;

/// The language for `tag`: Spanish for any Spanish tag, English for everything else.
pub fn pick(tag: &str) -> &'static str {
    if tag.to_ascii_lowercase().starts_with("es") {
        "es"
    } else {
        "en"
    }
}

/// `STEMRUNER_LANG`, then the saved choice, then the system language.
pub fn locale(settings: &Settings) -> &'static str {
    let tag = std::env::var("STEMRUNER_LANG")
        .ok()
        .or_else(|| settings.lang.clone())
        .or_else(sys_locale::get_locale);
    tag.as_deref().map_or("en", pick)
}

/// Switch the interface to the language the settings (or the system) ask for.
pub fn apply(settings: &Settings) {
    rust_i18n::set_locale(locale(settings));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_tags_pick_spanish_and_the_rest_english() {
        assert_eq!(pick("es"), "es");
        assert_eq!(pick("es-ES"), "es");
        assert_eq!(pick("ES-mx"), "es");
        assert_eq!(pick("en-GB"), "en");
        assert_eq!(pick("fr"), "en");
        assert_eq!(pick(""), "en");
    }

    #[test]
    fn translations_read_back_in_both_languages() {
        assert_eq!(t!("Hoy", locale = "en"), "Today");
        assert_eq!(t!("Ayer", locale = "es"), "Ayer");
        assert_eq!(t!("Canciones %{n}", n = 3, locale = "en"), "Songs 3");
    }

    #[test]
    fn both_locales_have_the_same_keys_and_placeholders() {
        let en: serde_json::Value =
            serde_json::from_str(include_str!("../locales/en.json")).unwrap();
        let es: serde_json::Value =
            serde_json::from_str(include_str!("../locales/es.json")).unwrap();
        let (en, es) = (en.as_object().unwrap(), es.as_object().unwrap());
        assert!(!en.is_empty(), "en.json is empty");
        for (key, value) in en {
            let english = value.as_str().unwrap();
            let spanish = es
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("es.json is missing {key:?}"));
            assert!(!english.is_empty(), "en.json has an empty value for {key:?}");
            assert_eq!(spanish, key, "es.json must repeat {key:?}");
            assert_eq!(
                placeholders(key),
                placeholders(english),
                "placeholders differ for {key:?}"
            );
        }
        assert_eq!(en.len(), es.len(), "es.json has keys en.json lacks");
    }

    /// The %{name} placeholders of a message, in order.
    fn placeholders(text: &str) -> Vec<&str> {
        text.split("%{")
            .skip(1)
            .filter_map(|rest| rest.split('}').next())
            .collect()
    }

    #[test]
    fn a_saved_language_wins_over_the_system() {
        let mut s = Settings::default();
        s.lang = Some("en".into());
        assert_eq!(locale(&s), "en");
        s.lang = Some("es-AR".into());
        assert_eq!(locale(&s), "es");
    }
}
