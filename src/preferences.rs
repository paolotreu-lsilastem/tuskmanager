use std::env;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::monitor::UpdateSpeed;

const MAX_FILE_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupView {
    #[default]
    Processes,
    Performance,
    Details,
    Services,
}

impl StartupView {
    pub const ALL: [Self; 4] = [
        Self::Processes,
        Self::Performance,
        Self::Details,
        Self::Services,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    System,
    Light,
    Dark,
}

impl AppTheme {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "Follow system",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct DetailColumns {
    pub cpu: bool,
    pub memory: bool,
    pub parent_pid: bool,
    pub started: bool,
}

impl Default for DetailColumns {
    fn default() -> Self {
        Self {
            cpu: true,
            memory: true,
            parent_pid: true,
            started: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub update_speed: UpdateSpeed,
    pub startup_view: StartupView,
    pub theme: AppTheme,
    pub always_on_top: bool,
    pub detail_columns: DetailColumns,
}

pub fn settings_path() -> io::Result<PathBuf> {
    let directory = if let Some(override_dir) = env::var_os("TUSKMANAGER_CONFIG_DIR") {
        let directory = PathBuf::from(override_dir);
        if !directory.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "TUSKMANAGER_CONFIG_DIR must be an absolute path",
            ));
        }
        directory
    } else {
        default_directory().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "The per-user configuration directory is unavailable",
            )
        })?
    };
    Ok(directory.join("settings.json"))
}

fn absolute_env_dir(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

#[cfg(windows)]
fn default_directory() -> Option<PathBuf> {
    absolute_env_dir("LOCALAPPDATA").map(|dir| dir.join("TuskManager"))
}

#[cfg(not(windows))]
fn default_directory() -> Option<PathBuf> {
    absolute_env_dir("XDG_CONFIG_HOME")
        .or_else(|| absolute_env_dir("HOME").map(|home| home.join(".config")))
        .map(|dir| dir.join("tuskmanager"))
}

pub fn load(path: &Path) -> io::Result<Preferences> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Preferences::default()),
        Err(error) => return Err(error),
    };
    let mut contents = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut contents)?;
    if contents.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The settings file is too large",
        ));
    }
    serde_json::from_slice(&contents)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn save(path: &Path, preferences: &Preferences) -> io::Result<()> {
    let directory = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "The settings file needs a parent directory",
        )
    })?;
    fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer_pretty(&mut file, preferences).map_err(io::Error::other)?;
    file.write_all(b"\n")?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_settings_and_replaces_the_previous_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("profile/settings.json");
        assert_eq!(load(&path).unwrap(), Preferences::default());

        let customized = Preferences {
            update_speed: UpdateSpeed::Low,
            startup_view: StartupView::Details,
            theme: AppTheme::Dark,
            always_on_top: true,
            detail_columns: DetailColumns {
                memory: false,
                ..DetailColumns::default()
            },
        };
        save(&path, &customized).unwrap();
        assert_eq!(load(&path).unwrap(), customized);
        save(&path, &Preferences::default()).unwrap();
        assert_eq!(load(&path).unwrap(), Preferences::default());
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn defaults_missing_fields_and_rejects_invalid_or_oversized_input() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        fs::write(&path, br#"{"detail_columns":{"started":false}}"#).unwrap();
        let loaded = load(&path).unwrap();
        assert!(!loaded.detail_columns.started);
        assert!(loaded.detail_columns.memory);
        assert_eq!(loaded.update_speed, UpdateSpeed::Normal);
        assert_eq!(loaded.theme, AppTheme::System);

        fs::write(&path, br#"{"update_speed":"unknown"}"#).unwrap();
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
        fs::write(&path, vec![b' '; MAX_FILE_BYTES as usize + 1]).unwrap();
        assert_eq!(load(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
