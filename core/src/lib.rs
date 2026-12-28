//! Everything DaysLeft works out about dates. Nothing here reads the clock, so every function takes
//! "today" or "now" and gives the same answer on every system.

mod event;
mod lunar;
mod parse;
mod remind;
#[rustfmt::skip]
mod table;
mod text;

pub use event::{Cal, Event, Repeat, next, occurrences};
pub use lunar::{Lunar, days_in_month, from_lunar, to_lunar};
pub use parse::parse;
pub use remind::{Reminder, between, upcoming};
pub use text::{Remaining, date_text, lunar_text, remaining, say};
