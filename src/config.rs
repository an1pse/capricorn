use serde::Deserialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    pub applications: ApplicationConfig,
    pub search: SearchConfig,
    pub font: FontConfig,
    pub theme: ThemeConfig,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct ApplicationConfig {
    pub search_dirs: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct SearchConfig {
    pub max_results: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct FontConfig {
    pub family: String,
    pub size: f64,
    pub bold: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub background: String,
    pub foreground: String,
    pub border: String,
    pub muted: String,
    pub selection_background: String,
    pub selection_foreground: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            applications: ApplicationConfig::default(),
            search: SearchConfig::default(),
            font: FontConfig::default(),
            theme: ThemeConfig::default(),
        }
    }
}

impl Default for ApplicationConfig {
    fn default() -> Self {
        Self {
            search_dirs: vec![
                "/Applications".into(),
                "/System/Applications".into(),
                "~/Applications".into(),
            ],
        }
    }
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self { max_results: 8 }
    }
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: "SF Pro".into(),
            size: 15.0,
            bold: false,
        }
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            background: "#1c1c1c".into(),
            foreground: "#f3f3f3".into(),
            border: "#333333".into(),
            muted: "#a3a3a3".into(),
            selection_background: "#f3f3f3".into(),
            selection_foreground: "#1c1c1c".into(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            eprintln!("Could not determine the home folder; using default settings.");
            return Self::default();
        };

        match fs::read_to_string(&path) {
            Ok(contents) => match toml::from_str::<Self>(&contents) {
                Ok(config) => config,
                Err(error) => {
                    eprintln!(
                        "Could not parse {} ({error}); using default settings.",
                        path.display()
                    );
                    Self::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                eprintln!(
                    "Could not read {} ({error}); using default settings.",
                    path.display()
                );
                Self::default()
            }
        }
    }

    pub fn application_search_dirs(&self) -> Vec<PathBuf> {
        self.applications
            .search_dirs
            .iter()
            .map(|directory| expand_home(directory))
            .collect()
    }
}

fn config_path() -> Option<PathBuf> {
    home_dir().map(|home| {
        let new_path = home.join(".config").join("capricorn").join("config.toml");
        let previous_path = home
            .join("Library")
            .join("Application Support")
            .join("Capricorn")
            .join("config.toml");
        if new_path.exists() {
            new_path
        } else if previous_path.exists() {
            previous_path
        } else {
            new_path
        }
    })
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

fn expand_home(value: &str) -> PathBuf {
    if value == "~" {
        return home_dir().unwrap_or_else(|| PathBuf::from(value));
    }

    if let Some(remainder) = value.strip_prefix("~/") {
        if let Some(home) = home_dir() {
            return home.join(remainder);
        }
    }

    Path::new(value).to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(contents: &str) -> Config {
        toml::from_str(contents).expect("config should parse")
    }

    #[test]
    fn empty_file_uses_all_defaults() {
        let config = parse("");
        let defaults = Config::default();
        assert_eq!(
            config.applications.search_dirs,
            defaults.applications.search_dirs
        );
        assert_eq!(config.search.max_results, 8);
        assert_eq!(config.font.family, "SF Pro");
        assert_eq!(config.theme.background, "#1c1c1c");
    }

    #[test]
    fn partial_sections_keep_defaults_for_missing_fields() {
        let config = parse(
            r##"
            [font]
            size = 18.0

            [theme]
            muted = "#83a598"
            "##,
        );
        assert_eq!(config.font.size, 18.0);
        assert_eq!(config.font.family, "SF Pro");
        assert_eq!(config.theme.muted, "#83a598");
        assert_eq!(config.theme.background, "#1c1c1c");
        assert_eq!(config.search.max_results, 8);
    }

    #[test]
    fn rejects_fields_with_wrong_types() {
        assert!(toml::from_str::<Config>("[search]\nmax_results = \"eight\"").is_err());
    }

    #[test]
    fn example_config_matches_defaults() {
        let example = parse(include_str!("../config.example.toml"));
        let defaults = Config::default();

        assert_eq!(
            example.applications.search_dirs,
            defaults.applications.search_dirs
        );
        assert_eq!(example.search.max_results, defaults.search.max_results);
        assert_eq!(example.font.family, defaults.font.family);
        assert_eq!(example.font.size, defaults.font.size);
        assert_eq!(example.font.bold, defaults.font.bold);

        let (theme, default_theme) = (&example.theme, &defaults.theme);
        assert_eq!(theme.background, default_theme.background);
        assert_eq!(theme.foreground, default_theme.foreground);
        assert_eq!(theme.border, default_theme.border);
        assert_eq!(theme.muted, default_theme.muted);
        assert_eq!(
            theme.selection_background,
            default_theme.selection_background
        );
        assert_eq!(
            theme.selection_foreground,
            default_theme.selection_foreground
        );
    }

    #[test]
    fn default_theme_is_neutral() {
        let config = Config::default();
        assert_eq!(config.theme.background, "#1c1c1c");
        assert_eq!(config.theme.foreground, "#f3f3f3");
        assert_eq!(config.theme.border, "#333333");
        assert_eq!(config.theme.muted, "#a3a3a3");
        assert_eq!(config.theme.selection_background, "#f3f3f3");
        assert_eq!(config.theme.selection_foreground, "#1c1c1c");
        assert!(!config.font.bold);
    }

    #[test]
    fn files_with_removed_settings_still_load() {
        let config = parse(
            r##"
            [window]
            width = 900.0

            [theme]
            accent = "#fabd2f"
            input_background = "#3c3836"
            selection_background = "#d79921"
            "##,
        );
        assert_eq!(config.theme.selection_background, "#d79921");
        assert_eq!(config.theme.background, "#1c1c1c");
    }

    #[test]
    fn expands_tilde_to_home_folder() {
        let Some(home) = home_dir() else {
            return;
        };
        assert_eq!(expand_home("~"), home);
        assert_eq!(expand_home("~/Applications"), home.join("Applications"));
    }

    #[test]
    fn leaves_other_paths_unexpanded() {
        assert_eq!(expand_home("/Applications"), PathBuf::from("/Applications"));
        assert_eq!(expand_home("~other/Apps"), PathBuf::from("~other/Apps"));
        assert_eq!(expand_home("relative/~"), PathBuf::from("relative/~"));
    }

    #[test]
    fn search_dirs_are_expanded() {
        let Some(home) = home_dir() else {
            return;
        };
        let config = parse(
            r#"
            [applications]
            search_dirs = ["/Applications", "~/Applications"]
            "#,
        );
        assert_eq!(
            config.application_search_dirs(),
            [PathBuf::from("/Applications"), home.join("Applications")]
        );
    }
}
