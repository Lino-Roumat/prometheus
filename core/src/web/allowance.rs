//! How many free searches are left today. The service does not say, so Prometheus counts its own; when the
//! service refuses, that is believed instead.

use crate::problem::{Problem, Result};
use crate::store::{now, Store, PRIVATE};
use serde::{Deserialize, Serialize};

const DAY: i64 = 24 * 3600 * 1000;
/// The service may start its day at another hour, so after a refusal it is asked again now and then.
const AGAIN: i64 = 3600 * 1000;

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug)]
struct Used {
    /// Days since 1970, in world time.
    day: i64,
    searches: u32,
    /// When the service last said there were none left.
    #[serde(default)]
    refused_at: Option<i64>,
}

/// What Settings shows.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Left {
    pub searches: u32,
    pub daily: u32,
    /// When a new day starts.
    pub again_at: i64,
}

fn key() -> String {
    format!("{PRIVATE}web")
}

fn read(store: &Store, at: i64) -> Result<Used> {
    let saved = store.setting(&key())?.and_then(|v| serde_json::from_value::<Used>(v).ok()).unwrap_or_default();
    Ok(if saved.day == at / DAY { saved } else { Used { day: at / DAY, ..Used::default() } })
}

fn write(store: &Store, used: Used) -> Result<()> {
    store.set_setting(&key(), &serde_json::to_value(used)?)
}

pub fn left(store: &Store, daily: u32) -> Result<Left> {
    left_at(store, daily, now())
}

fn left_at(store: &Store, daily: u32, at: i64) -> Result<Left> {
    let used = read(store, at)?;
    let searches = if used.refused_at.is_some() { 0 } else { daily.saturating_sub(used.searches) };
    Ok(Left { searches, daily, again_at: (at / DAY + 1) * DAY })
}

/// Stops a search that would only be refused.
pub fn check(store: &Store) -> Result<()> {
    check_at(store, now())
}

fn check_at(store: &Store, at: i64) -> Result<()> {
    match read(store, at)?.refused_at {
        Some(then) if at - then < AGAIN => Err(Problem::new("web_used_up")),
        _ => Ok(()),
    }
}

/// Counts a search, and believes the service about what is left.
pub fn count(store: &Store, refused: bool) -> Result<()> {
    count_at(store, refused, now())
}

fn count_at(store: &Store, refused: bool, at: i64) -> Result<()> {
    let mut used = read(store, at)?;
    used.refused_at = refused.then_some(at);
    used.searches += !refused as u32;
    write(store, used)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_are_counted_until_the_day_ends() {
        let folder = tempfile::tempdir().unwrap();
        let s = Store::open(&folder.path().join("a.db")).unwrap();
        let noon = 20_000 * DAY + DAY / 2;
        let left = |at| left_at(&s, 100, at).unwrap().searches;
        assert_eq!(left(noon), 100);
        count_at(&s, false, noon).unwrap();
        count_at(&s, false, noon).unwrap();
        assert_eq!(left_at(&s, 100, noon).unwrap(), Left { searches: 98, daily: 100, again_at: 20_001 * DAY });

        count_at(&s, true, noon).unwrap();
        assert_eq!(left(noon), 0);
        assert_eq!(check_at(&s, noon + 1).unwrap_err().code, "web_used_up");
        assert!(check_at(&s, noon + AGAIN).is_ok(), "asked again after a while");
        count_at(&s, false, noon + AGAIN).unwrap();
        assert_eq!(left(noon + AGAIN), 97, "it answered, so there were some left");

        assert_eq!(left(noon + DAY), 100);
        assert!(s.settings().unwrap().as_object().unwrap().is_empty(), "not one of the person's choices");
    }
}
