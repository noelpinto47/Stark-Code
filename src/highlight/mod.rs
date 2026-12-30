use std::path::Path;

pub use iced_highlighter::{Settings, Theme};

// ── Token detection (file extension → iced_highlighter token) ────────────────
// iced_highlighter matches `token` against file extensions, not language names.

fn language_detection(path: &Path) -> Option<(&'static str, &'static str)> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("rs") => Some(("rs", "Rust")),
        Some("js") => Some(("js", "JavaScript")),
        Some("ts") => Some(("ts", "TypeScript")),
        Some("py") => Some(("py", "Python")),
        Some("toml") => Some(("toml", "TOML")),
        Some("json") => Some(("json", "JSON")),
        Some("md") => Some(("md", "Markdown")),
        Some("html") => Some(("html", "HTML")),
        Some("css") => Some(("css", "CSS")),
        Some("sh") => Some(("sh", "Shell")),
        Some("yaml") | Some("yml") => Some(("yaml", "YAML")),
        Some("hs") => Some(("hs", "Haskell")),
        Some("cpp") | Some("cc") => Some(("cpp", "C++")),
        Some("c") => Some(("c", "C")),
        Some("go") => Some(("go", "Go")),
        Some("kt") => Some(("kt", "Kotlin")),
        Some("swift") => Some(("swift", "Swift")),
        Some("java") => Some(("java", "Java")),
        _ => None,
    }
}

pub fn token_from_path(path: &Path) -> &'static str {
    language_detection(path)
        .map(|(token, _)| token)
        .unwrap_or("txt")
}

pub fn language_from_path(path: &Path) -> Option<&'static str> {
    language_detection(path).map(|(_, language)| language)
}

// ── Settings builder ──────────────────────────────────────────────────────────

pub fn settings_for_path(path: &Path) -> Settings {
    Settings {
        theme: Theme::Base16Ocean,
        token: token_from_path(path).to_string(),
    }
}

pub fn default_settings() -> Settings {
    Settings {
        theme: Theme::Base16Ocean,
        token: "txt".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{language_from_path, token_from_path};
    use std::path::Path;

    #[test]
    fn every_registered_extension_has_a_language_name() {
        let extensions = [
            ("rs", "Rust"),
            ("js", "JavaScript"),
            ("ts", "TypeScript"),
            ("py", "Python"),
            ("toml", "TOML"),
            ("json", "JSON"),
            ("md", "Markdown"),
            ("html", "HTML"),
            ("css", "CSS"),
            ("sh", "Shell"),
            ("yaml", "YAML"),
            ("yml", "YAML"),
            ("hs", "Haskell"),
            ("cpp", "C++"),
            ("cc", "C++"),
            ("c", "C"),
            ("go", "Go"),
            ("kt", "Kotlin"),
            ("swift", "Swift"),
            ("java", "Java"),
        ];

        for (extension, expected) in extensions {
            let filename = format!("source.{extension}");
            assert_eq!(language_from_path(Path::new(&filename)), Some(expected));
        }
    }

    #[test]
    fn unregistered_extensions_fall_back_to_plain_text_token() {
        let path = Path::new("source.unknown");

        assert_eq!(language_from_path(path), None);
        assert_eq!(token_from_path(path), "txt");
    }
}
