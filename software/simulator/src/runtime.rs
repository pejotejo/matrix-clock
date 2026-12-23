use crate::{art_file::ArtFile, connection::Connection};
use chrono::{DateTime, Local};
use clock::{Clock, LegacySettings, Settings};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::Instant,
};

/// Each boot reads only persisted settings. All other state belongs to this run.
pub struct Runtime {
    pub clock: Clock,
    boot: Instant,
    art: ArtFile,
    link: Connection,
    sync: Option<(i64, u64)>,
    saved: Settings,
    path: PathBuf,
}

impl Runtime {
    pub fn open(name: &str) -> io::Result<Self> {
        let home = std::env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is unset"))?;
        let path = PathBuf::from(home)
            .join(".alarm-clock")
            .join(format!("{name}.json"));
        let saved = load(&path)?;
        let mut clock = Clock::boot(saved.clone(), Some(Local::now().naive_local()));
        let mut art = ArtFile::open(&path.with_extension("art"))?;
        clock.load_art(&mut art).map_err(io::Error::other)?;
        let link = Connection::open(&mut clock)?;
        clock.wifi_view(clock::home_assistant::NetworkView {
            status: "USE ENV VARS".try_into().unwrap(),
            ..Default::default()
        });
        Ok(Self {
            clock,
            art,
            link,
            sync: None,
            boot: Instant::now(),
            saved,
            path,
        })
    }

    pub fn update(&mut self) -> io::Result<()> {
        let ms = self.boot.elapsed().as_millis() as u64;
        let utc = self.link.poll(&mut self.clock, &mut self.art, ms);
        if self.clock.manual_time() {
            self.sync = None;
        }
        if let Some(epoch) = utc {
            self.sync = Some((epoch, ms));
        }
        let sync = self
            .sync
            .and_then(|(epoch, at)| {
                DateTime::from_timestamp_millis(epoch * 1000 + (ms - at) as i64)
            })
            .map(|instant| instant.with_timezone(&Local).naive_local())
            .or_else(|| (!self.clock.manual_time()).then(|| Local::now().naive_local()));
        self.clock.tick(sync, ms);
        let _ = self.clock.refresh_art(&mut self.art);
        if &self.saved != self.clock.settings() {
            save(self.clock.settings(), &self.path)?;
            self.saved.clone_from(self.clock.settings());
        }
        Ok(())
    }
}

fn load(path: &Path) -> io::Result<Settings> {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(e) => return Err(e),
    };
    let settings: Settings = serde_json::from_slice(&data)
        .or_else(|_| serde_json::from_slice::<LegacySettings>(&data).map(Settings::from))?;
    if !settings.valid() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid clock settings",
        ));
    }
    Ok(settings)
}

fn save(settings: &Settings, path: &Path) -> io::Result<()> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let temp = path.with_extension("tmp");
    let mut file = File::create(&temp)?;
    file.write_all(&serde_json::to_vec_pretty(settings)?)?;
    file.sync_all()?;
    fs::rename(temp, path)?;
    File::open(parent)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simulator_settings_from_before_the_face_and_sound_menus_still_load() {
        let old = serde_json::json!({
            "alarms": ([7, 8, 9].map(|hour| serde_json::json!({"hour":hour,"minute":0,"enabled":false}))),
            "brightness":6,"volume":4,"dismissed_minute":null
        });
        let old: LegacySettings = serde_json::from_value(old).unwrap();
        assert!(Settings::from(old) == Settings::default());
    }

    #[test]
    fn retired_face_migrates_to_aurora() {
        let mut saved = serde_json::to_value(Settings::default()).unwrap();
        saved["face"] = "Jewel".into();
        let clock = Clock::boot(serde_json::from_value(saved).unwrap(), None);
        assert_eq!(
            clock::home_assistant::State::from(&clock).face,
            clock::Face::Aurora
        );
    }

    #[test]
    fn saved_settings_round_trip_and_reject_invalid_values() {
        let path = std::env::temp_dir()
            .join(format!("clock-test-{}", std::process::id()))
            .join("device.json");
        let settings = Settings::default();
        save(&settings, &path).unwrap();
        assert!(load(&path).unwrap() == settings);
        let invalid = fs::read_to_string(&path)
            .unwrap()
            .replace("\"hour\": 7", "\"hour\": 255");
        fs::write(&path, invalid).unwrap();
        assert!(matches!(load(&path),Err(e) if e.kind()==io::ErrorKind::InvalidData));
        fs::remove_file(&path).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
}
