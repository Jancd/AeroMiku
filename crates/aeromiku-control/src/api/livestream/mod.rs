//! Livestream API sub-handler.

pub mod channels;
pub mod events;
pub mod inputs;
pub mod server_info;
pub mod sessions;

use std::sync::Arc;

use crate::api::ApiHandler;

pub use channels::ChannelMetadataStore;
pub use events::EventStore;

/// Livestream API sub-handler; borrows the parent [`ApiHandler`] state.
#[derive(Debug)]
pub struct LivestreamApi<'a> {
    handler: &'a ApiHandler,
    event_store: &'a Arc<EventStore>,
    meta_store: &'a Arc<ChannelMetadataStore>,
}

impl<'a> LivestreamApi<'a> {
    pub(crate) fn new(
        handler: &'a ApiHandler,
        event_store: &'a Arc<EventStore>,
        meta_store: &'a Arc<ChannelMetadataStore>,
    ) -> Self {
        Self {
            handler,
            event_store,
            meta_store,
        }
    }

    pub fn channels(&self) -> channels::ChannelsHandler<'_> {
        channels::ChannelsHandler::new(self.handler, self.meta_store, self.event_store)
    }

    pub fn inputs(&self) -> inputs::InputsHandler<'_> {
        inputs::InputsHandler::new(self.handler)
    }

    pub fn events(&self) -> events::EventsHandler<'_> {
        events::EventsHandler::new(self.handler, self.event_store)
    }

    pub fn sessions(&self) -> sessions::SessionsHandler<'_> {
        sessions::SessionsHandler::new(self.handler)
    }

    pub fn server_info(&self) -> server_info::ServerInfoHandler<'_> {
        server_info::ServerInfoHandler::new(self.handler)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use aeromiku_core::api_model::common::ListRequest;
    use aeromiku_core::api_model::livestream::{
        ChannelState, CreateChannelRequest, CreateEventRequest, EventConfig, EventType,
        RelayPullConfig, RtpPublisherConfig,
    };
    use aeromiku_core::error::CoreResult;
    use aeromiku_core::model::{AeroInfo, StatGroup, StatSession, StreamId};
    use aeromiku_core::ports::{Group, GroupRegistry};
    use aeromiku_core::session::{OutProtocol, Session};

    use crate::api::ApiHandler;
    use crate::routing::{ApiRoutingConfig, RouteRegistry};

    // -- Test doubles --------------------------------------------------------

    struct TestGroup {
        stream_id: StreamId,
        stat_pub: Mutex<Option<StatSession>>,
        stat_subs: Mutex<Vec<StatSession>>,
    }

    impl TestGroup {
        fn new(app: &str, stream: &str) -> Self {
            Self {
                stream_id: StreamId::new(app, stream),
                stat_pub: Mutex::new(None),
                stat_subs: Mutex::new(Vec::new()),
            }
        }

        fn with_pub(app: &str, stream: &str, pub_session: StatSession) -> Self {
            Self {
                stream_id: StreamId::new(app, stream),
                stat_pub: Mutex::new(Some(pub_session)),
                stat_subs: Mutex::new(Vec::new()),
            }
        }
    }

    impl Group for TestGroup {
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
        fn del_in_session(&self, session_id: &str) {
            let mut pub_stat = self.stat_pub.lock().unwrap();
            if pub_stat.as_ref().map_or(false, |p| p.session_id == session_id) {
                *pub_stat = None;
            }
        }
        fn add_sub_session(&self, _s: Arc<dyn Session>, _protocol: OutProtocol) {}
        fn del_sub_session(&self, session_id: &str) {
            let mut subs = self.stat_subs.lock().unwrap();
            subs.retain(|s| s.session_id != session_id);
        }
        fn tick(&self) {}
        fn stats(&self, _max_subs: usize) -> StatGroup {
            StatGroup {
                app_name: self.stream_id.app_name.clone(),
                stream_name: self.stream_id.stream_name.clone(),
                stat_pub: self.stat_pub.lock().unwrap().clone(),
                stat_subs: self.stat_subs.lock().unwrap().clone(),
                ..Default::default()
            }
        }
        fn is_inactive(&self) -> bool {
            self.stat_pub.lock().unwrap().is_none()
        }
    }

    struct TestGroupRegistry {
        groups: Mutex<HashMap<StreamId, Arc<dyn Group>>>,
    }

    impl TestGroupRegistry {
        fn new() -> Self {
            Self {
                groups: Mutex::new(HashMap::new()),
            }
        }

        fn add(&self, g: Arc<dyn Group>) {
            let mut map = self.groups.lock().unwrap();
            map.insert(g.stream_id().clone(), g);
        }
    }

    impl GroupRegistry for TestGroupRegistry {
        fn get_or_create(&self, stream: &StreamId) -> (Arc<dyn Group>, bool) {
            let mut map = self.groups.lock().unwrap();
            if let Some(g) = map.get(stream) {
                return (Arc::clone(g), false);
            }
            let g: Arc<dyn Group> = Arc::new(TestGroup::new(&stream.app_name, &stream.stream_name));
            map.insert(stream.clone(), Arc::clone(&g));
            (g, true)
        }
        fn get(&self, stream: &StreamId) -> Option<Arc<dyn Group>> {
            self.groups.lock().unwrap().get(stream).cloned()
        }
        fn remove_if(&self, f: &mut dyn FnMut(&Arc<dyn Group>) -> bool) {
            self.groups.lock().unwrap().retain(|_, g| !f(g));
        }
        fn for_each(&self, f: &mut dyn FnMut(&Arc<dyn Group>)) {
            for g in self.groups.lock().unwrap().values() {
                f(g);
            }
        }
        fn len(&self) -> usize {
            self.groups.lock().unwrap().len()
        }
    }

    fn make_handler(registry: Arc<TestGroupRegistry>) -> ApiHandler {
        let route_registry = RouteRegistry::build(&ApiRoutingConfig::default());
        let aero_info = Arc::new(AeroInfo {
            server_id: "test-1".into(),
            bin_info: "test".into(),
            aero_version: "0.1.0".into(),
            api_version: "v1".into(),
            notify_version: "v1".into(),
            start_time: "2024-01-01T00:00:00Z".into(),
        });
        ApiHandler::new(route_registry, registry, aero_info)
    }

    fn make_stat_session(id: &str, protocol: &str, base_type: &str) -> StatSession {
        StatSession {
            session_id: id.into(),
            protocol: protocol.into(),
            base_type: base_type.into(),
            remote_addr: "127.0.0.1:12345".into(),
            start_time: "2024-01-01T00:00:00Z".into(),
            read_bytes_sum: 1024,
            wrote_bytes_sum: 512,
            bitrate_kbits: 2000,
            read_bitrate_kbits: 2000,
            write_bitrate_kbits: 1000,
        }
    }

    // -- Channels tests -------------------------------------------------------

    #[test]
    fn channels_list_empty() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let api = handler.livestream();
        let result = api.channels().list(&ListRequest::default()).unwrap();
        assert!(result.items.is_empty());
        assert_eq!(result.total_size, Some(0));
    }

    #[test]
    fn channels_create_and_get() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let api = handler.livestream();

        let ch = api
            .channels()
            .create(&CreateChannelRequest {
                app_name: "live".into(),
                stream_name: "test".into(),
                display_name: Some("Test Stream".into()),
            })
            .unwrap();

        assert_eq!(ch.app_name, "live");
        assert_eq!(ch.stream_name, "test");
        assert_eq!(ch.display_name, Some("Test Stream".into()));

        // Get it back — display_name and state should be consistent.
        let fetched = api.channels().get("live/test").unwrap();
        assert_eq!(fetched.app_name, "live");
        assert_eq!(fetched.display_name, Some("Test Stream".into()));
        assert_eq!(ch.state, fetched.state, "create and get must return same state");
        // No publisher attached yet, so state is Stopped.
        assert_eq!(fetched.state, ChannelState::Stopped);

        // List returns 1 with persisted display_name.
        let list = api.channels().list(&ListRequest::default()).unwrap();
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.items[0].display_name, Some("Test Stream".into()));
    }

    #[test]
    fn channels_create_duplicate_fails() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let api = handler.livestream();

        let req = CreateChannelRequest {
            app_name: "live".into(),
            stream_name: "dup".into(),
            display_name: None,
        };
        api.channels().create(&req).unwrap();
        let err = api.channels().create(&req).unwrap_err();
        assert_eq!(err.error.code, 409);
    }

    #[test]
    fn channels_delete() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let api = handler.livestream();

        api.channels()
            .create(&CreateChannelRequest {
                app_name: "live".into(),
                stream_name: "del".into(),
                display_name: None,
            })
            .unwrap();

        api.channels().delete("live/del").unwrap();
        let err = api.channels().get("live/del").unwrap_err();
        assert_eq!(err.error.code, 404);
    }

    #[test]
    fn channels_get_not_found() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let err = handler.livestream().channels().get("no/such").unwrap_err();
        assert_eq!(err.error.code, 404);
    }

    #[test]
    fn channels_update_display_name_persists() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let api = handler.livestream();

        api.channels()
            .create(&CreateChannelRequest {
                app_name: "live".into(),
                stream_name: "upd".into(),
                display_name: None,
            })
            .unwrap();

        let body = serde_json::json!({"displayName": "New Name"});
        let updated = api.channels().update("live/upd", &body).unwrap();
        assert_eq!(updated.display_name, Some("New Name".into()));

        // Subsequent GET should still return the updated display_name.
        let fetched = api.channels().get("live/upd").unwrap();
        assert_eq!(fetched.display_name, Some("New Name".into()));
    }

    #[test]
    fn channels_delete_clears_events() {
        let reg = Arc::new(TestGroupRegistry::new());
        reg.add(Arc::new(TestGroup::new("live", "evt-cleanup")));
        let handler = make_handler(reg);
        let api = handler.livestream();

        // Create an event on the channel.
        let req = CreateEventRequest {
            event_type: EventType::RelayPull,
            config: EventConfig::RelayPull(RelayPullConfig {
                url: "rtmp://src/live/key".into(),
                pull_retry_num: Some(3),
            }),
        };
        api.events().create("live/evt-cleanup", &req).unwrap();
        assert_eq!(
            api.events()
                .list("live/evt-cleanup", &ListRequest::default())
                .unwrap()
                .items
                .len(),
            1
        );

        // Delete the channel.
        api.channels().delete("live/evt-cleanup").unwrap();

        // Re-create the same channel — events should NOT leak from the old one.
        api.channels()
            .create(&CreateChannelRequest {
                app_name: "live".into(),
                stream_name: "evt-cleanup".into(),
                display_name: None,
            })
            .unwrap();

        let events_after = api
            .events()
            .list("live/evt-cleanup", &ListRequest::default())
            .unwrap();
        assert!(
            events_after.items.is_empty(),
            "events should have been cleaned up on channel delete"
        );
    }

    #[test]
    fn channels_delete_clears_metadata() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let api = handler.livestream();

        // Create with display_name.
        api.channels()
            .create(&CreateChannelRequest {
                app_name: "live".into(),
                stream_name: "meta-cleanup".into(),
                display_name: Some("Old Name".into()),
            })
            .unwrap();

        // Delete.
        api.channels().delete("live/meta-cleanup").unwrap();

        // Re-create without display_name — should NOT inherit from deleted channel.
        api.channels()
            .create(&CreateChannelRequest {
                app_name: "live".into(),
                stream_name: "meta-cleanup".into(),
                display_name: None,
            })
            .unwrap();

        let fetched = api.channels().get("live/meta-cleanup").unwrap();
        assert_eq!(
            fetched.display_name, None,
            "metadata should have been cleaned up on channel delete"
        );
    }

    // -- Inputs tests ---------------------------------------------------------

    #[test]
    fn inputs_list_with_publisher() {
        let reg = Arc::new(TestGroupRegistry::new());
        let pub_stat = make_stat_session("pub-1", "RTMP", "PUB");
        let group = Arc::new(TestGroup::with_pub("live", "inp", pub_stat));
        reg.add(group);

        let handler = make_handler(reg);
        let api = handler.livestream();
        let inputs = api
            .inputs()
            .list("live/inp", &ListRequest::default())
            .unwrap();
        assert_eq!(inputs.items.len(), 1);
        assert_eq!(inputs.items[0].session_id, "pub-1");
        assert_eq!(inputs.items[0].protocol, "RTMP");
    }

    #[test]
    fn inputs_get_by_id() {
        let reg = Arc::new(TestGroupRegistry::new());
        let pub_stat = make_stat_session("pub-2", "RTSP", "PUB");
        let group = Arc::new(TestGroup::with_pub("live", "inp2", pub_stat));
        reg.add(group);

        let handler = make_handler(reg);
        let input = handler.livestream().inputs().get("live/inp2", "pub-2").unwrap();
        assert_eq!(input.session_id, "pub-2");
    }

    #[test]
    fn inputs_get_not_found() {
        let reg = Arc::new(TestGroupRegistry::new());
        reg.add(Arc::new(TestGroup::new("live", "empty")));
        let handler = make_handler(reg);
        let err = handler
            .livestream()
            .inputs()
            .get("live/empty", "nope")
            .unwrap_err();
        assert_eq!(err.error.code, 404);
    }

    // -- Sessions tests -------------------------------------------------------

    #[test]
    fn sessions_list_and_get() {
        let reg = Arc::new(TestGroupRegistry::new());
        let pub_stat = make_stat_session("sess-pub", "RTMP", "PUB");
        let group = Arc::new(TestGroup::with_pub("live", "sess", pub_stat));
        reg.add(group);

        let handler = make_handler(reg);
        let api = handler.livestream();

        let list = api
            .sessions()
            .list("live/sess", &ListRequest::default())
            .unwrap();
        assert_eq!(list.items.len(), 1);

        let s = api.sessions().get("live/sess", "sess-pub").unwrap();
        assert_eq!(s.session_id, "sess-pub");
    }

    #[test]
    fn sessions_delete_kicks_publisher() {
        let reg = Arc::new(TestGroupRegistry::new());
        let pub_stat = make_stat_session("kick-me", "RTMP", "PUB");
        let group = Arc::new(TestGroup::with_pub("live", "kick", pub_stat));
        reg.add(group);

        let handler = make_handler(reg);
        handler.livestream().sessions().delete("live/kick", "kick-me").unwrap();

        // After kick, session should be gone.
        let list = handler
            .livestream()
            .sessions()
            .list("live/kick", &ListRequest::default())
            .unwrap();
        assert!(list.items.is_empty());
    }

    // -- Events tests ---------------------------------------------------------

    #[test]
    fn events_create_list_delete() {
        let reg = Arc::new(TestGroupRegistry::new());
        reg.add(Arc::new(TestGroup::new("live", "evt")));

        let handler = make_handler(reg);
        let api = handler.livestream();

        // Create an event.
        let req = CreateEventRequest {
            event_type: EventType::RelayPull,
            config: EventConfig::RelayPull(RelayPullConfig {
                url: "rtmp://src/live/key".into(),
                pull_retry_num: Some(3),
            }),
        };
        let created = api.events().create("live/evt", &req).unwrap();
        assert!(created.name.contains("events/evt-"));

        // List returns 1.
        let list = api
            .events()
            .list("live/evt", &ListRequest::default())
            .unwrap();
        assert_eq!(list.items.len(), 1);

        // Get by id.
        let event_id = created.name.rsplit('/').next().unwrap();
        let got = api.events().get("live/evt", event_id).unwrap();
        assert_eq!(got.name, created.name);

        // Delete.
        api.events().delete("live/evt", event_id).unwrap();
        let list_after = api
            .events()
            .list("live/evt", &ListRequest::default())
            .unwrap();
        assert!(list_after.items.is_empty());
    }

    #[test]
    fn events_on_nonexistent_channel_fails() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let err = handler
            .livestream()
            .events()
            .list("no/such", &ListRequest::default())
            .unwrap_err();
        assert_eq!(err.error.code, 404);
    }

    // -- ServerInfo tests -----------------------------------------------------

    #[test]
    fn server_info_returns_metadata() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let info = handler.livestream().server_info().get().unwrap();
        assert_eq!(info.server_id, "test-1");
        assert_eq!(info.version, "0.1.0");
        assert_eq!(info.api_version, "v1");
        assert_eq!(info.start_time, Some("2024-01-01T00:00:00Z".into()));
    }

    // -- Pagination contract tests --------------------------------------------

    #[test]
    fn channels_list_total_size_preserved_with_page_size() {
        let reg = Arc::new(TestGroupRegistry::new());
        let handler = make_handler(reg);
        let api = handler.livestream();

        // Create 3 channels.
        for i in 0..3 {
            api.channels()
                .create(&CreateChannelRequest {
                    app_name: "live".into(),
                    stream_name: format!("s{}", i),
                    display_name: None,
                })
                .unwrap();
        }

        // Request page_size=1 — items should be 1, total_size should be 3.
        let list = api
            .channels()
            .list(&ListRequest {
                page_size: Some(1),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.total_size, Some(3));
    }

    #[test]
    fn sessions_list_total_size_preserved_with_page_size() {
        let reg = Arc::new(TestGroupRegistry::new());
        let pub_stat = make_stat_session("sess-pub", "RTMP", "PUB");
        let group = Arc::new(TestGroup::with_pub("live", "pg", pub_stat));
        reg.add(group);

        let handler = make_handler(reg);
        // 1 session exists; request page_size=0 to get empty page with correct total.
        let list = handler
            .livestream()
            .sessions()
            .list(
                "live/pg",
                &ListRequest {
                    page_size: Some(0),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(list.items.is_empty());
        assert_eq!(list.total_size, Some(1));
    }

    #[test]
    fn events_create_rejects_mismatched_type_and_config() {
        let reg = Arc::new(TestGroupRegistry::new());
        reg.add(Arc::new(TestGroup::new("live", "mismatch")));
        let handler = make_handler(reg);
        let api = handler.livestream();

        // event_type=RelayPull with RtpPublisher config → INVALID_ARGUMENT.
        let err = api
            .events()
            .create(
                "live/mismatch",
                &CreateEventRequest {
                    event_type: EventType::RelayPull,
                    config: EventConfig::RtpPublisher(RtpPublisherConfig {
                        port: 5004,
                        timeout_ms: None,
                        is_tcp: false,
                    }),
                },
            )
            .unwrap_err();
        assert_eq!(err.error.code, 400);

        // event_type=RtpPublisher with RelayPull config → INVALID_ARGUMENT.
        let err = api
            .events()
            .create(
                "live/mismatch",
                &CreateEventRequest {
                    event_type: EventType::RtpPublisher,
                    config: EventConfig::RelayPull(RelayPullConfig {
                        url: "rtmp://src/live/key".into(),
                        pull_retry_num: None,
                    }),
                },
            )
            .unwrap_err();
        assert_eq!(err.error.code, 400);

        // Matching pair should succeed.
        api.events()
            .create(
                "live/mismatch",
                &CreateEventRequest {
                    event_type: EventType::RelayPull,
                    config: EventConfig::RelayPull(RelayPullConfig {
                        url: "rtmp://src/live/key".into(),
                        pull_retry_num: None,
                    }),
                },
            )
            .unwrap();
    }
}
