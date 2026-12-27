//! The reviewer's machine-wide settings, as opposed to the review files,
//! which live with the reviewed repository and are shared.
//!
//! One TOML file under the user's config directory: with dirs-lite's
//! favor-xdg-style that is `~/.config/diffie/settings.toml` on Linux and
//! macOS alike (Windows: `%APPDATA%\diffie\settings.toml`). Missing keys
//! default and unknown ones are ignored, so builds can share the file.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The reviewer's split-or-unified choice. Only the manual choice:
    /// the narrow-window fallback is a fallback, never a preference.
    pub mode: Option<LayoutMode>,
    pub window: Option<WindowSettings>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    Split,
    Unified,
}

/// The window's last windowed bounds and the display they were on. The
/// origin alone does not name the screen: macOS reports it relative to the
/// window's own display, so without the display a window left on a second
/// monitor reopens at that offset on the primary one, partly off screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowSettings {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// The display's persistent id; absent in files from older builds and
    /// where the platform has none.
    #[serde(default)]
    pub display: Option<String>,
}

/// A display's bounds, in the coordinate space its windows report.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WindowSettings {
    /// The remembered bounds moved, and shrunk if need be, to lie wholly
    /// on `screen`: displays get unplugged, rearranged and swapped for
    /// smaller ones, and a window out of reach is worse than a moved one.
    pub fn fitted(&self, screen: Screen) -> Self {
        let width = self.width.min(screen.width);
        let height = self.height.min(screen.height);
        Self {
            x: self.x.clamp(screen.x, screen.x + screen.width - width),
            y: self.y.clamp(screen.y, screen.y + screen.height - height),
            width,
            height,
            display: self.display.clone(),
        }
    }
}

pub fn path() -> Option<PathBuf> {
    dirs_lite::config_dir().map(|dir| dir.join("diffie").join("settings.toml"))
}

/// Missing or unreadable settings are the defaults: a broken file must
/// never keep the app from opening. Unreadable ones are only logged.
pub fn load() -> Settings {
    match path() {
        Some(path) => load_from(&path),
        None => Settings::default(),
    }
}

fn load_from(path: &Path) -> Settings {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).unwrap_or_else(|error| {
            tracing::warn!(%error, path = %path.display(), "settings unreadable, using defaults");
            Settings::default()
        }),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, path = %path.display(), "settings unreadable, using defaults");
            }
            Settings::default()
        }
    }
}

impl Settings {
    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or("no config directory on this platform")?;
        self.save_to(&path)
    }

    /// Atomic like the review file: a crash never leaves half a file.
    fn save_to(&self, path: &Path) -> Result<(), String> {
        let text = toml::to_string_pretty(self).map_err(|error| error.to_string())?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temporary = path.with_extension("toml.tmp");
        std::fs::write(&temporary, text).map_err(|error| error.to_string())?;
        std::fs::rename(&temporary, path).map_err(|error| error.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("diffie").join("settings.toml");
        let settings = Settings {
            mode: Some(LayoutMode::Unified),
            window: Some(WindowSettings {
                x: -1440.,
                y: 120.5,
                width: 1440.,
                height: 900.,
                display: Some("37d8832a-2d66-02ca-b9f7-8f30a301b230".into()),
            }),
        };
        settings.save_to(&path).unwrap();
        assert_eq!(load_from(&path), settings);
    }

    const LAPTOP: Screen = Screen {
        x: 0.,
        y: 0.,
        width: 1512.,
        height: 982.,
    };

    fn window(x: f32, y: f32, width: f32, height: f32) -> WindowSettings {
        WindowSettings {
            x,
            y,
            width,
            height,
            display: None,
        }
    }

    #[test]
    fn a_window_that_fits_its_screen_stays_where_it_was() {
        let saved = window(40., 60., 1200., 800.);
        assert_eq!(saved.fitted(LAPTOP), saved);
    }

    #[test]
    fn a_window_hanging_off_the_screen_is_pulled_back_whole() {
        // Left on a wide monitor, reopened on the laptop.
        let fitted = window(1071., 178., 1720., 1130.).fitted(LAPTOP);
        assert_eq!(fitted, window(0., 0., 1512., 982.));
        let fitted = window(1071., 600., 800., 500.).fitted(LAPTOP);
        assert_eq!(fitted, window(712., 482., 800., 500.));
        let fitted = window(-300., -50., 800., 500.).fitted(LAPTOP);
        assert_eq!(fitted, window(0., 0., 800., 500.));
    }

    #[test]
    fn fitting_respects_a_screen_away_from_the_origin() {
        let left = Screen {
            x: -1920.,
            y: 0.,
            width: 1920.,
            height: 1080.,
        };
        let fitted = window(100., 100., 800., 500.).fitted(left);
        assert_eq!(fitted, window(-800., 100., 800., 500.));
    }

    #[test]
    fn a_file_without_a_display_still_reads() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.toml");
        std::fs::write(
            &path,
            "[window]\nx = 1.0\ny = 2.0\nwidth = 3.0\nheight = 4.0",
        )
        .unwrap();
        assert_eq!(load_from(&path).window, Some(window(1., 2., 3., 4.)));
    }

    #[test]
    fn missing_or_broken_settings_are_the_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.toml");
        assert_eq!(load_from(&path), Settings::default());
        std::fs::write(&path, "mode = \"diagonal\"").unwrap();
        assert_eq!(load_from(&path), Settings::default());
    }

    #[test]
    fn partial_and_future_files_still_read() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.toml");
        // Only one key, plus one from a newer build: both must be fine.
        std::fs::write(&path, "mode = \"split\"\nfrom_the_future = true").unwrap();
        let settings = load_from(&path);
        assert_eq!(settings.mode, Some(LayoutMode::Split));
        assert_eq!(settings.window, None);
    }
}
