//! The events and the settings, as two JSON files. events.json can be copied to another machine;
//! state.json belongs to this one.

use std::{env, fs, io, path::PathBuf};

use days_core::{Cal, Event, Repeat};
use jiff::civil::{DateTime, Time, time};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{log::note, spot::Area};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bar {
    #[default]
    Full,
    Time,
    Days,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub pin: Option<String>,
    pub bar: Bar,
    /// "08:00"
    pub hour: String,
    pub solid: bool,
    /// On Windows, the widget stays above the other windows.
    pub float: bool,
    /// On Windows, where the widget lies while it is small.
    pub home: Option<Area>,
    /// When the app last knew it was running. Reminders due since then may have been missed.
    pub last_alive: Option<DateTime>,
    pub welcomed: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            pin: Some("tet".into()),
            bar: Bar::Full,
            hour: "08:00".into(),
            solid: false,
            float: false,
            home: None,
            last_alive: None,
            welcomed: false,
        }
    }
}

impl State {
    pub fn time(&self) -> Time {
        self.hour.parse().unwrap_or(time(8, 0, 0, 0))
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u32,
    events: Vec<Event>,
}

pub struct Store {
    pub dir: PathBuf,
    pub events: Vec<Event>,
    pub state: State,
    /// The event deleted last, and whether it was pinned.
    pub undo: Option<(Event, bool)>,
    /// What went wrong with the files, in words for the reader.
    pub problem: Option<String>,
}

impl Store {
    /// DAYSLEFT_DIR names another folder, for trying a build without touching the real events.
    pub fn open(dir: PathBuf) -> io::Result<Store> {
        let dir = env::var_os("DAYSLEFT_DIR").map_or(dir, PathBuf::from);
        fs::create_dir_all(&dir)?;
        let mut store = Store { dir, events: Vec::new(), state: State::default(), undo: None, problem: None };
        if let Ok(Some(state)) = store.read("state.json") {
            store.state = state;
        }
        match store.read::<Saved>("events.json") {
            Ok(Some(saved)) => store.events = saved.events,
            Ok(None) => {
                store.events = first_events();
                store.save_events();
            }
            Err(_) => store.set_aside(),
        }
        Ok(store)
    }

    fn read<T: DeserializeOwned>(&self, name: &str) -> io::Result<Option<T>> {
        match fs::read(self.dir.join(name)) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Keeps a file that cannot be read under another name, so that the next save does not lose it.
    fn set_aside(&mut self) {
        let copy = format!("events-unreadable-{}.json", jiff::ZonedDateTime::now().strftime("%Y-%m-%dT%H%M%S"));
        self.problem = Some(match fs::copy(self.dir.join("events.json"), self.dir.join(&copy)) {
            Ok(_) => format!("Không đọc được danh sách sự kiện. Bản cũ được giữ lại trong file {copy}."),
            Err(e) => format!("Không đọc được danh sách sự kiện ({e})."),
        });
    }

    /// Writes beside the file and then swaps, so a crash leaves the old file or the new one.
    fn write(&self, name: &str, value: &impl Serialize) -> io::Result<()> {
        let part = self.dir.join(format!("{name}.part"));
        fs::write(&part, serde_json::to_vec_pretty(value)?)?;
        fs::rename(part, self.dir.join(name))
    }

    pub fn save_events(&mut self) {
        let saved = Saved { version: 1, events: self.events.clone() };
        self.problem = self.write("events.json", &saved).err().map(|e| format!("Không lưu được sự kiện ({e})."));
    }

    pub fn remove(&mut self, id: &str) {
        let Some(i) = self.events.iter().position(|e| e.id == id) else { return };
        let pinned = self.state.pin.as_deref() == Some(id);
        self.undo = Some((self.events.remove(i), pinned));
        if pinned {
            self.state.pin = None;
        }
    }

    /// Puts back the event deleted last, on the menu bar too if it was there. Returns its id.
    pub fn restore(&mut self) -> Option<String> {
        let (event, pinned) = self.undo.take()?;
        let id = event.id.clone();
        if pinned {
            self.state.pin = Some(id.clone());
        }
        self.events.push(event);
        Some(id)
    }

    pub fn save_state(&self) {
        if let Err(e) = self.write("state.json", &self.state) {
            note(format!("state.json: {e}"));
        }
    }
}

fn first_events() -> Vec<Event> {
    let day = |id: &str, name: &str, calendar, day, month, remind: &[u16]| Event {
        id: id.into(),
        name: name.into(),
        short: (id == "tet").then(|| "Tết".into()),
        calendar,
        day,
        month,
        repeat: Repeat::Yearly,
        remind: remind.into(),
        ..Event::default()
    };
    vec![
        day("tet", "Tết Nguyên đán", Cal::Lunar, 1, 1, &[30, 7, 1, 0]),
        day("tet-duong", "Tết Dương lịch", Cal::Solar, 1, 1, &[1]),
        day("gio-to", "Giỗ Tổ Hùng Vương", Cal::Lunar, 10, 3, &[7, 1]),
        day("30-4", "Ngày Thống nhất", Cal::Solar, 30, 4, &[7, 1]),
        day("quoc-khanh", "Quốc khánh", Cal::Solar, 2, 9, &[7, 1]),
        day("trung-thu", "Trung thu", Cal::Lunar, 15, 8, &[7, 1]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("daysleft-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn events_come_back_after_a_restart() {
        let dir = folder("restart");
        let mut store = Store::open(dir.clone()).unwrap();
        assert_eq!(store.events.len(), 6);
        store.events.remove(1);
        store.save_events();
        store.state.pin = Some("30-4".into());
        store.save_state();
        let again = Store::open(dir.clone()).unwrap();
        assert_eq!((again.events.len(), again.state.pin.as_deref()), (5, Some("30-4")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_deleted_event_can_be_brought_back() {
        let dir = folder("undo");
        let mut store = Store::open(dir.clone()).unwrap();
        let tet = store.events[0].clone();
        store.remove("tet");
        assert_eq!((store.events.len(), store.state.pin.as_deref()), (5, None));
        assert_eq!(store.restore().as_deref(), Some("tet"));
        assert_eq!((store.events.last(), store.state.pin.as_deref()), (Some(&tet), Some("tet")));
        assert_eq!(store.restore(), None);
        store.remove("no such event");
        assert_eq!(store.events.len(), 6);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_broken_file_is_kept() {
        let dir = folder("broken");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("events.json"), "{ not json").unwrap();
        let mut store = Store::open(dir.clone()).unwrap();
        assert!(store.problem.is_some() && store.events.is_empty());
        store.save_events();
        let kept = fs::read_dir(&dir).unwrap().flatten().find(|f| f.file_name().to_string_lossy().starts_with("events-unreadable")).unwrap();
        assert_eq!(fs::read_to_string(kept.path()).unwrap(), "{ not json");
        fs::remove_dir_all(dir).unwrap();
    }
}
