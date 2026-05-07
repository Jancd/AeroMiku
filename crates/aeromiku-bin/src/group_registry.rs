//! In-memory GroupRegistry placeholder.
//!
//! This provides a concrete `GroupRegistry` implementation backed by a simple
//! `HashMap` so the API handler can query channels.  Real group lifecycle
//! (publisher/subscriber management, codec detection, etc.) will be wired in
//! Phase 2 when the protocol crates drive actual stream sessions.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use aeromiku_core::error::CoreResult;
use aeromiku_core::model::{StatGroup, StreamId};
use aeromiku_core::ports::{Group, GroupRegistry};
use aeromiku_core::session::{OutProtocol, Session};

/// A minimal group that only tracks its `StreamId` and stats.
struct StubGroup {
    stream_id: StreamId,
}

impl Group for StubGroup {
    fn stream_id(&self) -> &StreamId {
        &self.stream_id
    }

    fn add_rtmp_pub(&self, _s: Arc<dyn Session>) -> CoreResult<()> {
        Ok(())
    }

    fn add_rtsp_pub(&self, _s: Arc<dyn Session>) -> CoreResult<()> {
        Ok(())
    }

    fn add_customize_pub(&self, _s: Arc<dyn Session>) -> CoreResult<()> {
        Ok(())
    }

    fn del_in_session(&self, _session_id: &str) {}

    fn add_sub_session(&self, _s: Arc<dyn Session>, _protocol: OutProtocol) {}

    fn del_sub_session(&self, _session_id: &str) {}

    fn tick(&self) {}

    fn stats(&self, _max_subs: usize) -> StatGroup {
        StatGroup {
            app_name: self.stream_id.app_name.clone(),
            stream_name: self.stream_id.stream_name.clone(),
            ..Default::default()
        }
    }

    fn is_inactive(&self) -> bool {
        true
    }
}

/// In-memory group registry backed by `HashMap<StreamId, Arc<dyn Group>>`.
pub struct InMemoryGroupRegistry {
    groups: Mutex<HashMap<StreamId, Arc<dyn Group>>>,
}

impl InMemoryGroupRegistry {
    pub fn new() -> Self {
        Self {
            groups: Mutex::new(HashMap::new()),
        }
    }

    fn groups(&self) -> MutexGuard<'_, HashMap<StreamId, Arc<dyn Group>>> {
        self.groups
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl std::fmt::Debug for InMemoryGroupRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InMemoryGroupRegistry").finish()
    }
}

impl GroupRegistry for InMemoryGroupRegistry {
    fn get_or_create(&self, stream: &StreamId) -> (Arc<dyn Group>, bool) {
        let mut map = self.groups();
        if let Some(g) = map.get(stream) {
            return (Arc::clone(g), false);
        }
        let g: Arc<dyn Group> = Arc::new(StubGroup {
            stream_id: stream.clone(),
        });
        map.insert(stream.clone(), Arc::clone(&g));
        (g, true)
    }

    fn get(&self, stream: &StreamId) -> Option<Arc<dyn Group>> {
        let map = self.groups();
        map.get(stream).cloned()
    }

    fn remove_if(&self, f: &mut dyn FnMut(&Arc<dyn Group>) -> bool) {
        let snapshot: Vec<(StreamId, Arc<dyn Group>)> = {
            let map = self.groups();
            map.iter()
                .map(|(stream, group)| (stream.clone(), Arc::clone(group)))
                .collect()
        };
        let removals: Vec<(StreamId, Arc<dyn Group>)> =
            snapshot.into_iter().filter(|(_, group)| f(group)).collect();

        if removals.is_empty() {
            return;
        }

        let mut map = self.groups();
        for (stream, group) in removals {
            if map
                .get(&stream)
                .is_some_and(|current| Arc::ptr_eq(current, &group))
            {
                map.remove(&stream);
            }
        }
    }

    fn for_each(&self, f: &mut dyn FnMut(&Arc<dyn Group>)) {
        let groups: Vec<Arc<dyn Group>> = {
            let map = self.groups();
            map.values().cloned().collect()
        };
        for group in groups {
            f(&group);
        }
    }

    fn len(&self) -> usize {
        self.groups().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static PANIC_HOOK_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn for_each_allows_reading_registry_inside_callback() {
        let registry = InMemoryGroupRegistry::new();
        registry.get_or_create(&StreamId::new("live", "stream"));

        let mut seen_len = 0;
        registry.for_each(&mut |_| {
            seen_len = registry.len();
        });

        assert_eq!(seen_len, 1);
    }

    #[test]
    fn remove_if_allows_reading_registry_inside_callback() {
        let registry = InMemoryGroupRegistry::new();
        registry.get_or_create(&StreamId::new("live", "stream"));

        registry.remove_if(&mut |_| registry.len() == 1);

        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn registry_recovers_after_poisoned_lock() {
        let registry = Arc::new(InMemoryGroupRegistry::new());
        registry.get_or_create(&StreamId::new("live", "stream"));

        let _hook_guard = PANIC_HOOK_LOCK.lock().unwrap();
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));

        let poisoned = Arc::clone(&registry);
        let result = std::thread::spawn(move || {
            let _guard = poisoned.groups.lock().unwrap();
            panic!("poison registry lock");
        })
        .join();
        std::panic::set_hook(default_hook);

        assert!(result.is_err());
        assert_eq!(registry.len(), 1);
        assert!(registry.get(&StreamId::new("live", "stream")).is_some());
    }
}
