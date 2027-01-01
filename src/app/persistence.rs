use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
struct LocalSettings {
    sidebar_width: f32,
    panel_height: f32,
}

impl Default for LocalSettings {
    fn default() -> Self {
        Self {
            sidebar_width: 184.0,
            panel_height: 166.0,
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    ProjectDirs::from("com", "noelpinto", "stark-code")
        .map(|directories| directories.config_dir().join("settings.json"))
}

pub fn load_sidebar_width() -> f32 {
    let Some(path) = settings_path() else {
        eprintln!("Could not locate the application config directory; using default sidebar width");
        return LocalSettings::default().sidebar_width;
    };

    match load_sidebar_width_from(&path) {
        Ok(width) => width,
        Err(error) => {
            eprintln!(
                "Could not load sidebar width from {}: {error}",
                path.display()
            );
            LocalSettings::default().sidebar_width
        }
    }
}

pub fn load_panel_height() -> f32 {
    let Some(path) = settings_path() else {
        eprintln!("Could not locate the application config directory; using default panel height");
        return LocalSettings::default().panel_height;
    };

    match load_panel_height_from(&path) {
        Ok(height) => height,
        Err(error) => {
            eprintln!(
                "Could not load panel height from {}: {error}",
                path.display()
            );
            LocalSettings::default().panel_height
        }
    }
}

pub fn save_sidebar_width(width: f32) -> io::Result<()> {
    let path = settings_path()
        .ok_or_else(|| io::Error::other("could not locate the application config directory"))?;
    save_sidebar_width_to(&path, width)
}

pub fn save_panel_height(height: f32) -> io::Result<()> {
    let path = settings_path()
        .ok_or_else(|| io::Error::other("could not locate the application config directory"))?;
    save_panel_height_to(&path, height)
}

fn load_sidebar_width_from(path: &Path) -> io::Result<f32> {
    let settings = load_settings_from(path)?;
    if settings.sidebar_width.is_finite() && settings.sidebar_width >= 180.0 {
        Ok(settings.sidebar_width)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "sidebar width must be a finite value of at least 180 pixels",
        ))
    }
}

fn load_panel_height_from(path: &Path) -> io::Result<f32> {
    let settings = load_settings_from(path)?;
    if settings.panel_height.is_finite() && settings.panel_height >= 100.0 {
        Ok(settings.panel_height)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "panel height must be a finite value of at least 100 pixels",
        ))
    }
}

fn load_settings_from(path: &Path) -> io::Result<LocalSettings> {
    match fs::read(path) {
        Ok(contents) => serde_json::from_slice(&contents)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(LocalSettings::default()),
        Err(error) => Err(error),
    }
}

fn save_sidebar_width_to(path: &Path, width: f32) -> io::Result<()> {
    if !width.is_finite() || width < 180.0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "sidebar width must be a finite value of at least 180 pixels",
        ));
    }
    let mut settings = load_settings_from(path)?;
    settings.sidebar_width = width;
    save_settings_to(path, &settings)
}

fn save_panel_height_to(path: &Path, height: f32) -> io::Result<()> {
    if !height.is_finite() || height < 100.0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "panel height must be a finite value of at least 100 pixels",
        ));
    }
    let mut settings = load_settings_from(path)?;
    settings.panel_height = height;
    save_settings_to(path, &settings)
}

fn save_settings_to(path: &Path, settings: &LocalSettings) -> io::Result<()> {
    let contents = serde_json::to_vec_pretty(&settings)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "settings path does not have a parent directory",
        )
    })?;
    fs::create_dir_all(parent)?;
    fs::write(path, contents)
}

#[cfg(test)]
mod tests {
    use super::{
        load_panel_height_from, load_sidebar_width_from, save_panel_height_to,
        save_sidebar_width_to,
    };

    #[test]
    fn saved_sidebar_width_loads_after_restart() {
        let directory = tempfile::tempdir().expect("create settings directory");
        let path = directory.path().join("settings.json");

        save_sidebar_width_to(&path, 317.0).expect("persist sidebar width");
        save_panel_height_to(&path, 280.0).expect("persist panel height");

        assert_eq!(
            load_sidebar_width_from(&path).expect("load persisted sidebar width"),
            317.0
        );
        assert_eq!(
            load_panel_height_from(&path).expect("load persisted panel height"),
            280.0
        );
    }

    #[test]
    fn missing_settings_use_the_default_sidebar_width() {
        let directory = tempfile::tempdir().expect("create settings directory");
        let path = directory.path().join("settings.json");

        assert_eq!(load_sidebar_width_from(&path).unwrap(), 184.0);
        assert_eq!(load_panel_height_from(&path).unwrap(), 166.0);
    }
}
