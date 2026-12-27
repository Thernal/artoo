//! One read shared by the actions that ask for it at the same time (audit step 10): a GitHub page open wants
//! `pulls/{n}` for its details, checks and merge state and the review threads for its threads and drafts, and asks
//! for each once. An answer is served for 3 seconds, the actions asking together wait for the one in flight, and any
//! write drops all of it, so a read after a change is a fresh one. Only an answer that came in is kept.

use anyhow::Result;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long an answer is served without asking again.
const TTL: Duration = Duration::from_secs(3);

type Slot = Arc<Mutex<Option<(Instant, Value)>>>;

/// The answers by their keys.
struct Shared(Mutex<Option<HashMap<String, Slot>>>);

static SHARED: Shared = Shared::new();

impl Shared {
    const fn new() -> Self {
        Self(Mutex::new(None))
    }

    fn slot(&self, key: &str) -> Slot {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .get_or_insert_with(HashMap::new)
            .entry(key.to_owned())
            .or_default()
            .clone()
    }

    fn of(&self, key: &str, read: impl FnOnce() -> Result<Value>) -> Result<Value> {
        let slot = self.slot(key);
        let mut held = slot.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, value)) = held.as_ref()
            && at.elapsed() < TTL
        {
            return Ok(value.clone());
        }
        let value = read()?;
        *held = Some((Instant::now(), value.clone()));
        Ok(value)
    }

    fn forget(&self) {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(map) = guard.as_mut() {
            map.clear();
        }
    }
}

/// The answer under `key` while it is under 3 seconds old, else what `read` brings. A second caller of the same key
/// waits for the first one's read instead of making its own.
pub fn of(key: &str, read: impl FnOnce() -> Result<Value>) -> Result<Value> {
    SHARED.of(key, read)
}

/// Drops every answer: something was written, so what was read may no longer hold.
pub fn forget() {
    SHARED.forget();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn readers_asking_together_make_one_read_and_a_write_drops_it() {
        // Its own: a write in another test drops what the one every reader shares holds.
        let shared = Shared::new();
        let asked = AtomicUsize::new(0);
        let read = || {
            asked.fetch_add(1, Ordering::SeqCst);
            Ok(Value::from(1))
        };
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| shared.of("shared.test/a", read).unwrap());
            }
        });
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        shared.forget();
        shared.of("shared.test/a", read).unwrap();
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_failed_read_is_not_kept() {
        // Its own: a write in another test drops what the one every reader shares holds.
        let shared = Shared::new();
        assert!(
            shared
                .of("shared.test/b", || Err(anyhow::anyhow!("down")))
                .is_err()
        );
        assert_eq!(
            shared.of("shared.test/b", || Ok(Value::from(2))).unwrap(),
            2
        );
    }
}
