//! Vision AI API sub-handler (all stubs).

pub mod analyses;
pub mod events;
pub mod operators;
pub mod processes;
pub mod streams;

use crate::api::ApiHandler;

/// Vision AI API sub-handler; borrows the parent [`ApiHandler`] state.
#[derive(Debug)]
pub struct VisionAiApi<'a> {
    handler: &'a ApiHandler,
}

impl<'a> VisionAiApi<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { handler }
    }

    pub fn streams(&self) -> streams::StreamsHandler<'_> {
        streams::StreamsHandler::new(self.handler)
    }

    pub fn events(&self) -> events::VaiEventsHandler<'_> {
        events::VaiEventsHandler::new(self.handler)
    }

    pub fn analyses(&self) -> analyses::AnalysesHandler<'_> {
        analyses::AnalysesHandler::new(self.handler)
    }

    pub fn operators(&self) -> operators::OperatorsHandler<'_> {
        operators::OperatorsHandler::new(self.handler)
    }

    pub fn processes(&self) -> processes::ProcessesHandler<'_> {
        processes::ProcessesHandler::new(self.handler)
    }
}
