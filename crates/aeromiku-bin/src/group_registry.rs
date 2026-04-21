//! In-memory GroupRegistry placeholder.
//!
//! This provides a concrete `GroupRegistry` implementation backed by a simple
//! `HashMap` so the API handler can query channels.  Real group lifecycle
//! (publisher/subscriber management, codec detection, etc.) will be wired in
//! Phase 2 when the protocol crates drive actual stream sessions.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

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
}

impl std::fmt::Debug for InMemoryGroupRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InMemoryGroupRegistry").finish()
    }
}

impl GroupRegistry for InMemoryGroupRegistry {
    fn get_or_create(&self, stream: &StreamId) -> (Arc<dyn Group>, bool) {
        let mut map = self.groups.lock().unwrap();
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
        let map = self.groups.lock().unwrap();
        map.get(stream).cloned()
    }

    fn remove_if(&self, f: &mut dyn FnMut(&Arc<dyn Group>) -> bool) {
        let mut map = self.groups.lock().unwrap();
        map.retain(|_, g| !f(g));
    }

    fn for_each(&self, f: &mut dyn FnMut(&Arc<dyn Group>)) {
        let map = self.groups.lock().unwrap();
        for g in map.values() {
            f(g);
        }
    }

    fn len(&self) -> usize {
        self.groups.lock().unwrap().len()
    }
}
