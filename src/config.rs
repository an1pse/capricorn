use serde::Deserialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    pub applications: ApplicationConfig,
    pub search: SearchConfig,
    pub window: WindowConfig,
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
pub struct WindowConfig {
    pub width: f64,
    pub height: f64,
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
    pub accent: String,
    pub input_background: String,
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
            window: WindowConfig::default(),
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

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 760.0,
            height: 320.0,
        }
    }
}

impl Default for FontConfig {
    fn default() -> Self {
        Self {
            family: "SF Pro".into(),
            size: 15.0,
            bold: true,
        }
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            background: "#282828".into(),
            foreground: "#ebdbb2".into(),
            accent: "#fe8019".into(),
            input_background: "#3c3836".into(),
            border: "#665c54".into(),
            muted: "#a89984".into(),
            selection_background: "#fe8019".into(),
            selection_foreground: "#282828".into(),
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
                Ok(mut config) => {
                    // Older config files wrote the former default Gruvbox yellow
                    // values explicitly. Move those defaults to the new orange accent.
                    if config.theme.accent.eq_ignore_ascii_case("#fabd2f") {
                        config.theme.accent = "#fe8019".into();
                    }
                    if config
                        .theme
                        .selection_background
                        .eq_ignore_ascii_case("#d79921")
                    {
                        config.theme.selection_background = config.theme.accent.clone();
                    }
                    config
                }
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
        let new_path = home
            .join(".config")
            .join("capricorn")
            .join("config.toml");
        let previous_path = home
            .join("Library")
            .join("Application Support")
            .join("Capricorn")
            .join("config.toml");
        let legacy_path = home
            .join("Library")
            .join("Application Support")
            .join("MacOS Launcher")
            .join("config.toml");

        if new_path.exists() {
            new_path
        } else if previous_path.exists() {
            previous_path
        } else if legacy_path.exists() {
            legacy_path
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
