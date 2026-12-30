// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.

//! Work a Durable Object still has open after it answered: timers, `fetch()`,
//! TCP, calls to others, `waitUntil()`, and RPC targets somebody else holds.
//!
//! Such an object is not idle. Cloudflare keeps it in memory "until it
//! completes or for up to 15 minutes from when it starts, whichever comes
//! first", for each operation on its own, so an operation started later extends
//! the time. <https://developers.cloudflare.com/durable-objects/concepts/durable-object-lifecycle/>
//! Past the limit nothing is cut: the object only becomes evictable again.
//! Cloudflare names no limit for an RPC target somebody holds. Here it counts
//! as long as an operation, from its last use: a caller that gave up on its
//! call never gives the target back, and nobody would notice.
//!
//! Whatever is open when the object leaves memory after all cannot continue.
//! It ends here, and the log of the app says so.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use tokio::sync::oneshot;

/// How long one operation keeps its object in memory.
pub(crate) fn limit_ms() -> u64 {
    static LIMIT: OnceLock<u64> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        crate::env_vars::positive_or::<u64>("CELLO_OBJECT_WORK_LIMIT_S", 900)
            .expect("validated CELLO_OBJECT_WORK_LIMIT_S")
            .saturating_mul(1000)
    })
}

/// How many answered events of one object may have something open. Each keeps
/// its memory, and an app that starts a `setInterval()` with every request
/// would otherwise take the memory of every other object on the node.
fn max_events() -> usize {
    static MAX: OnceLock<usize> = OnceLock::new();
    *MAX.get_or_init(|| {
        crate::env_vars::positive_or("CELLO_MAX_UNFINISHED_REQUESTS", 5_000)
            .expect("validated CELLO_MAX_UNFINISHED_REQUESTS")
    })
}

/// What one answered event still has open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pending {
    pub operations: usize,
    pub wait_until: bool,
    /// Until when this keeps the object in memory, on the monotonic clock.
    pub until_ms: u64,
}

struct Entry {
    /// The object that must stay. A facet's work keeps its root.
    object: String,
    /// An event changes this at every step, so it does not go through the
    /// table all events share.
    pending: Mutex<Pending>,
}

/// Each with the sender that fires when the object leaves memory. It is
/// dropped unfired with the event.
#[derive(Default)]
struct Entries {
    events: HashMap<u64, (Arc<Entry>, oneshot::Sender<()>)>,
    /// When the log last said that the object takes no more requests.
    refused_ms: Option<u64>,
    /// When it last said that a promise is no longer followed.
    forgot_ms: Option<u64>,
}

/// Whether a line may go to the log of the app again. Once a minute is enough.
fn due(last_ms: &mut Option<u64>) -> bool {
    let now_ms = crate::asyncrt::mono_ms();
    let due = last_ms.is_none_or(|last_ms| now_ms.saturating_sub(last_ms) >= 60_000);
    if due {
        *last_ms = Some(now_ms);
    }
    due
}
/// Keyed by the scope whose storage the event uses, which is what is released.
type Open = HashMap<String, Entries>;

fn open() -> MutexGuard<'static, (u64, Open)> {
    static OPEN: OnceLock<Mutex<(u64, Open)>> = OnceLock::new();
    OPEN.get_or_init(Mutex::default)
        .lock()
        .expect("open work poisoned")
}

impl Entry {
    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().expect("pending work poisoned")
    }
}

/// One answered event. Dropping it says that nothing is open any more.
pub(crate) struct OpenWork {
    scope: String,
    id: u64,
    entry: Arc<Entry>,
    since_ms: u64,
}

impl OpenWork {
    /// The receiver resolves with `Ok` when the object leaves memory.
    pub(crate) fn begin(scope: &str, object: String) -> (Self, oneshot::Receiver<()>) {
        let (end, ended) = oneshot::channel();
        let entry = Arc::new(Entry {
            object,
            pending: Mutex::default(),
        });
        let mut guard = open();
        let (id, scopes) = &mut *guard;
        *id += 1;
        let work = Self {
            scope: scope.to_string(),
            id: *id,
            entry: entry.clone(),
            since_ms: crate::asyncrt::mono_ms(),
        };
        scopes
            .entry(scope.to_string())
            .or_default()
            .events
            .insert(work.id, (entry, end));
        (work, ended)
    }

    pub(crate) fn age(&self) -> Duration {
        Duration::from_millis(crate::asyncrt::mono_ms().saturating_sub(self.since_ms))
    }

    pub(crate) fn update(&self, pending: Pending) {
        *self.entry.pending() = pending;
    }
}

impl Drop for OpenWork {
    fn drop(&mut self) {
        let mut guard = open();
        if let Some(entries) = guard.1.get_mut(&self.scope) {
            entries.events.remove(&self.id);
            if entries.events.is_empty() {
                guard.1.remove(&self.scope);
            }
        }
    }
}

/// The objects that must stay in memory at `now_ms`.
pub(crate) fn busy(now_ms: u64) -> Vec<String> {
    let since_ms = now_ms.saturating_sub(limit_ms());
    let mut objects: BTreeSet<String> = crate::stub_table::scopes_with_used_stubs(since_ms);
    objects.extend(
        open()
            .1
            .values()
            .flat_map(|entries| entries.events.values())
            .filter(|(entry, _)| entry.pending().until_ms > now_ms)
            .map(|(entry, _)| entry.object.clone()),
    );
    objects.into_iter().collect()
}

/// What the log of the app calls an object.
fn label(scope: &str, name: Option<&str>) -> String {
    let class = scope.split(':').next().unwrap_or(scope);
    let class = class.split('.').next().unwrap_or(class);
    let name = name.map(|name| format!(" \"{name}\"")).unwrap_or_default();
    format!("Durable Object {class}{name}")
}

/// Whether `scope` may take one more request. The log of the app says once a
/// minute that it does not, and why.
pub(crate) fn admits(scope: &str, name: Option<&str>) -> bool {
    let unfinished = {
        let mut guard = open();
        let Some(entries) = guard.1.get_mut(scope) else {
            return true;
        };
        if entries.events.len() < max_events() {
            return true;
        }
        if !due(&mut entries.refused_ms) {
            return false;
        }
        entries.events.len()
    };
    let message = format!(
        "{} answers 503: {unfinished} earlier requests still have unfinished work (timers, intervals, fetches, \
         waitUntil() promises that never settle), and one object may have at most {}. It takes requests again as \
         soon as some of that work ends. Clear intervals, and let every promise settle.",
        label(scope, name),
        max_events(),
    );
    crate::js::log_for_app("error", message);
    tracing::warn!(
        event = "open_work_refused",
        scope,
        unfinished,
        "refused work for a Durable Object with too many unfinished requests"
    );
    false
}

/// An event of `scope` gave up on a `waitUntil()` promise. Tell the app: the
/// object may leave memory now, and what waits for the promise with it.
pub(crate) fn forgotten(scope: &str, name: impl FnOnce() -> Option<String>) {
    let said = |entries: &mut Entries| !due(&mut entries.forgot_ms);
    if open().1.get_mut(scope).is_none_or(said) {
        return;
    }
    let message = format!(
        "{} no longer follows a waitUntil() promise: it is older than {} minutes and waits for nothing but another \
         request. If one settles it, its work goes on. Otherwise it ends when the object leaves memory. This line \
         comes at most once a minute.",
        label(scope, name().as_deref()),
        limit_ms() as f64 / 60_000.0,
    );
    crate::js::log_for_app("warn", message);
}

/// `scope` leaves memory: end what its events still have open, and tell the
/// app. Silence would look like a bug in the app.
pub(crate) fn end(scope: &str, name: Option<&str>) {
    let Some(entries) = open().1.remove(scope) else {
        return;
    };
    let mut operations = 0;
    let mut promises = 0;
    for (entry, end) in entries.events.into_values() {
        let pending = *entry.pending();
        operations += pending.operations;
        promises += usize::from(pending.wait_until);
        let _ = end.send(());
    }
    if operations + promises == 0 {
        return;
    }
    let object = label(scope, name);
    let minutes = limit_ms() as f64 / 60_000.0;
    let message = format!(
        "{object} left memory with unfinished work, which ends here: {operations} pending \
         operations (timers, fetches, sockets, calls), {promises} waitUntil() promises. One operation keeps an object \
         in memory for at most {minutes} minutes, and a deploy or a stop does not wait for it. Save progress in \
         storage and continue from an alarm."
    );
    crate::js::log_for_app("warn", message);
    tracing::info!(
        event = "open_work_ended",
        scope,
        operations,
        promises,
        "a Durable Object left memory with work still open"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(until_ms: u64) -> Pending {
        Pending {
            operations: 1,
            wait_until: false,
            until_ms,
        }
    }

    #[test]
    fn open_work_keeps_its_object_until_it_ends_or_is_too_old() {
        let (work, mut ended) = OpenWork::begin("Facet:open-work", "Root:open-work".into());
        let busy_at = |now| busy(now).iter().any(|object| object == "Root:open-work");
        assert!(!busy_at(0), "nothing reported yet");
        work.update(pending(1_000));
        assert!(busy_at(999));
        assert!(!busy_at(1_000), "past the limit it no longer counts");
        let (later, _ended) = OpenWork::begin("Facet:open-work", "Root:open-work".into());
        later.update(pending(2_000));
        assert!(busy_at(1_500), "a later operation extends the time");
        drop(later);
        assert!(!busy_at(1_500));
        end("Facet:open-work", None);
        assert_eq!(ended.try_recv(), Ok(()));
        assert!(!busy_at(0));
    }
}
