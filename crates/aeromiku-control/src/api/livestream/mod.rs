//! Livestream API sub-handler.

pub mod channels;
pub mod events;
pub mod inputs;
pub mod server_info;
pub mod sessions;

use crate::api::ApiHandler;

/// Livestream API sub-handler; borrows the parent [`ApiHandler`] state.
#[derive(Debug)]
pub struct LivestreamApi<'a> {
    handler: &'a ApiHandler,
}

impl<'a> LivestreamApi<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { handler }
    }

    pub fn channels(&self) -> channels::ChannelsHandler<'_> {
        channels::ChannelsHandler::new(self.handler)
    }

    pub fn inputs(&self) -> inputs::InputsHandler<'_> {
        inputs::InputsHandler::new(self.handler)
    }

    pub fn events(&self) -> events::EventsHandler<'_> {
        events::EventsHandler::new(self.handler)
    }

    pub fn sessions(&self) -> sessions::SessionsHandler<'_> {
        sessions::SessionsHandler::new(self.handler)
    }

    pub fn server_info(&self) -> server_info::ServerInfoHandler<'_> {
        server_info::ServerInfoHandler::new(self.handler)
    }
}
