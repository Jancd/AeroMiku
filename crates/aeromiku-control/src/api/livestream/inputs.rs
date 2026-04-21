//! Input list/get handlers.

use aeromiku_core::api_error::ApiErrorResponse;
use aeromiku_core::api_model::common::{ListRequest, ListResponse};
use aeromiku_core::api_model::livestream::{Input, InputState};
use aeromiku_core::model::StreamId;

use crate::api::ApiHandler;

pub struct InputsHandler<'a> {
    handler: &'a ApiHandler,
}

impl<'a> InputsHandler<'a> {
    pub(crate) fn new(handler: &'a ApiHandler) -> Self {
        Self { handler }
    }

    /// `GET /v1/channels/{channelId}/inputs`
    ///
    /// Returns the publisher and/or pull sessions attached to a channel as inputs.
    pub fn list(
        &self,
        channel_id: &str,
        req: &ListRequest,
    ) -> Result<ListResponse<Input>, ApiErrorResponse> {
        let stream_id = parse_channel_id(channel_id)?;
        let group = self
            .handler
            .groups()
            .get(&stream_id)
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!("channel '{}' not found", channel_id))
            })?;

        let stat = group.stats(0);
        let mut inputs = Vec::new();

        // Publisher session as input.
        if let Some(ref pub_stat) = stat.stat_pub {
            inputs.push(Input {
                name: format!("channels/{}/inputs/{}", channel_id, pub_stat.session_id),
                session_id: pub_stat.session_id.clone(),
                protocol: pub_stat.protocol.clone(),
                remote_addr: if pub_stat.remote_addr.is_empty() {
                    None
                } else {
                    Some(pub_stat.remote_addr.clone())
                },
                state: InputState::Active,
                bytes: pub_stat.read_bytes_sum,
                bitrate_kbits: pub_stat.read_bitrate_kbits,
                create_time: if pub_stat.start_time.is_empty() {
                    None
                } else {
                    Some(pub_stat.start_time.clone())
                },
            });
        }

        // Pull session as input.
        if let Some(ref pull_stat) = stat.stat_pull {
            inputs.push(Input {
                name: format!("channels/{}/inputs/{}", channel_id, pull_stat.session_id),
                session_id: pull_stat.session_id.clone(),
                protocol: pull_stat.protocol.clone(),
                remote_addr: if pull_stat.remote_addr.is_empty() {
                    None
                } else {
                    Some(pull_stat.remote_addr.clone())
                },
                state: InputState::Active,
                bytes: pull_stat.read_bytes_sum,
                bitrate_kbits: pull_stat.read_bitrate_kbits,
                create_time: if pull_stat.start_time.is_empty() {
                    None
                } else {
                    Some(pull_stat.start_time.clone())
                },
            });
        }

        Ok(ListResponse::paginate(inputs, req.page_size))
    }

    /// `GET /v1/channels/{channelId}/inputs/{inputId}`
    pub fn get(
        &self,
        channel_id: &str,
        input_id: &str,
    ) -> Result<Input, ApiErrorResponse> {
        let list = self.list(channel_id, &ListRequest::default())?;
        list.items
            .into_iter()
            .find(|i| i.session_id == input_id)
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!(
                    "input '{}' not found in channel '{}'",
                    input_id, channel_id
                ))
            })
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
