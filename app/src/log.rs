//! A short log beside the events, for finding out what went wrong on a machine out of reach. It
//! names events by id only, never by what the user called them.

use std::{
    fmt::Display,
    fs::{self, File, OpenOptions},
    io::Write,
    path::Path,
    sync::{Mutex, OnceLock},
};

use jiff::ZonedDateTime;

static FILE: OnceLock<Mutex<File>> = OnceLock::new();
const MOST: u64 = 200_000;

pub fn start(dir: &Path) {
    let path = dir.join("log.txt");
    let full = fs::metadata(&path).is_ok_and(|m| m.len() > MOST);
    if let Ok(file) = OpenOptions::new().create(true).write(true).append(!full).truncate(full).open(path) {
        let _ = FILE.set(Mutex::new(file));
    }
}

pub fn note(text: impl Display) {
    eprintln!("{text}");
    if let Some(file) = FILE.get() {
        let now = ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S").to_string();
        let _ = writeln!(file.lock().unwrap(), "{now} {text}");
    }
}
