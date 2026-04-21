//! Session list/get/delete (kick) handlers.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::livestream::SessionResource;
use aeromiku_core::model::StreamId;

use crate::api::ApiHandler;

pub struct SessionsHandler<'a> {
    handler: &'a ApiHandler,
}

impl<'a> SessionsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { handler }
    }

    /// `GET /v1/channels/{channelId}/sessions`
    ///
    /// Returns all sessions (publisher, subscribers, pull) attached to the channel.
    pub fn list(
        &self,
        channel_id: &str,
        req: &ListRequest,
    ) -> Result<ListResponse<SessionResource>, ApiErrorResponse> {
        let stream_id = parse_channel_id(channel_id)?;
        let group = self
            .handler
            .groups()
            .get(&stream_id)
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!("channel '{}' not found", channel_id))
            })?;

        let stat = group.stats(usize::MAX);
        let mut sessions = Vec::new();

        // Publisher session.
        if let Some(ref pub_stat) = stat.stat_pub {
            let mut sr = SessionResource::from(pub_stat);
            sr.name = format!("channels/{}/sessions/{}", channel_id, pub_stat.session_id);
            sessions.push(sr);
        }

        // Pull session.
        if let Some(ref pull_stat) = stat.stat_pull {
            let mut sr = SessionResource::from(pull_stat);
            sr.name = format!("channels/{}/sessions/{}", channel_id, pull_stat.session_id);
            sessions.push(sr);
        }

        // Subscriber sessions.
        for sub_stat in &stat.stat_subs {
            let mut sr = SessionResource::from(sub_stat);
            sr.name = format!("channels/{}/sessions/{}", channel_id, sub_stat.session_id);
            sessions.push(sr);
        }

        Ok(ListResponse::paginate(sessions, req.page_size))
    }

    /// `GET /v1/channels/{channelId}/sessions/{sessionId}`
    pub fn get(
        &self,
        channel_id: &str,
        session_id: &str,
    ) -> Result<SessionResource, ApiErrorResponse> {
        // Fetch without page_size limit so all sessions are visible.
        let list = self.list(channel_id, &ListRequest::default())?;
        list.items
            .into_iter()
            .find(|s| s.session_id == session_id)
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!(
                    "session '{}' not found in channel '{}'",
                    session_id, channel_id
                ))
            })
    }

    /// `DELETE /v1/channels/{channelId}/sessions/{sessionId}` (kick)
    pub fn delete(
        &self,
        channel_id: &str,
        session_id: &str,
    ) -> Result<(), ApiErrorResponse> {
        let stream_id = parse_channel_id(channel_id)?;
        let group = self
            .handler
            .groups()
            .get(&stream_id)
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!("channel '{}' not found", channel_id))
            })?;

        // Fetch the full (uncapped) session snapshot.
        let stat = group.stats(usize::MAX);
        let exists = stat
            .stat_pub
            .as_ref()
            .map_or(false, |p| p.session_id == session_id)
            || stat
                .stat_pull
                .as_ref()
                .map_or(false, |p| p.session_id == session_id)
            || stat.stat_subs.iter().any(|s| s.session_id == session_id);

        if !exists {
            return Err(ApiErrorResponse::not_found(format!(
                "session '{}' not found in channel '{}'",
                session_id, channel_id
            )));
        }

        // Kick: attempt to remove as both input and subscriber.
        group.del_in_session(session_id);
        group.del_sub_session(session_id);

        Ok(())
    }
}

fn parse_channel_id(channel_id: &str) -> Result<StreamId, ApiErrorResponse> {
    let parts: Vec<&str> = channel_id.splitn(2, '/').collect();
    if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
        return Err(ApiErrorResponse::invalid_argument(format!(
            "channel_id must be in 'app_name/stream_name' format, got '{}'",
            channel_id
        )));
    }
    Ok(StreamId::new(parts[0], parts[1]))
}
