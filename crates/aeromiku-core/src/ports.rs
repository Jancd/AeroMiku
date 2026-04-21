use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use crate::error::CoreResult;
use crate::model::{AvPacket, AeroInfo, RtmpMsg, StatGroup, StreamId};
use crate::session::{OutProtocol, Session};

// Runtime abstractions (implemented by aeromiku-runtime)

pub trait SpawnHandle: Send + Sync {
    fn spawn(&self, fut: Pin<Box<dyn Future<Output = ()> + Send>>);
}

pub trait Timer: Send + Sync {
    fn sleep(&self, d: Duration) -> Pin<Box<dyn Future<Output = ()> + Send>>;
}

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> u64;
}

// Channel abstraction

pub trait CommandSender<T: Send>: Send + Sync {
    fn send(&self, cmd: T) -> CoreResult<()>;
}

// Input ingestion traits

pub trait RtmpIngest: Send + Sync {
    fn on_rtmp_msg(&self, msg: RtmpMsg);
}

pub trait AvPacketIngest: Send + Sync {
    fn on_av_packet(&self, pkt: AvPacket);
}

// Group trait

pub trait Group: Send + Sync {
    fn stream_id(&self) -> &StreamId;

    fn add_rtmp_pub(&self, s: Arc<dyn Session>) -> CoreResult<()>;
    fn add_rtsp_pub(&self, s: Arc<dyn Session>) -> CoreResult<()>;
    fn add_customize_pub(&self, s: Arc<dyn Session>) -> CoreResult<()>;
    fn del_in_session(&self, session_id: &str);

    fn add_sub_session(&self, s: Arc<dyn Session>, protocol: OutProtocol);
    fn del_sub_session(&self, session_id: &str);

    fn tick(&self);
    fn stats(&self, max_subs: usize) -> StatGroup;
    fn is_inactive(&self) -> bool;
}

// Group registry

pub trait GroupRegistry: Send + Sync {
    fn get_or_create(&self, stream: &StreamId) -> (Arc<dyn Group>, bool);
    fn get(&self, stream: &StreamId) -> Option<Arc<dyn Group>>;
    fn remove_if(&self, f: &mut dyn FnMut(&Arc<dyn Group>) -> bool);
    fn for_each(&self, f: &mut dyn FnMut(&Arc<dyn Group>));
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// Protocol server observer traits

pub trait RtmpServerObserver: Send + Sync {
    fn on_connect(&self, s: Arc<dyn Session>, app: &str, tc_url: &str);
    fn on_new_pub(&self, s: Arc<dyn Session>) -> CoreResult<()>;
    fn on_del_pub(&self, s: Arc<dyn Session>);
    fn on_new_sub(&self, s: Arc<dyn Session>) -> CoreResult<()>;
    fn on_del_sub(&self, s: Arc<dyn Session>);
}

pub trait RtspServerObserver: Send + Sync {
    fn on_new_pub(&self, s: Arc<dyn Session>) -> CoreResult<()>;
    fn on_del_pub(&self, s: Arc<dyn Session>);
    fn on_new_sub_describe(&self, s: Arc<dyn Session>) -> CoreResult<Option<Vec<u8>>>;
    fn on_new_sub_play(&self, s: Arc<dyn Session>) -> CoreResult<()>;
    fn on_del_sub(&self, s: Arc<dyn Session>);
}

// Control plane traits

pub trait Authenticator: Send + Sync {
    fn on_pub_start(&self, info: &PubStartInfo) -> CoreResult<()>;
    fn on_sub_start(&self, info: &SubStartInfo) -> CoreResult<()>;
    fn on_hls(&self, stream_name: &str, raw_query: &str) -> CoreResult<()>;
}

pub trait NotifySink: Send + Sync {
    fn on_server_start(&self, info: AeroInfo);
    fn on_update(&self, info: UpdateInfo);
    fn on_pub_start(&self, info: PubStartInfo);
    fn on_pub_stop(&self, info: PubStopInfo);
    fn on_sub_start(&self, info: SubStartInfo);
    fn on_sub_stop(&self, info: SubStopInfo);
    fn on_relay_pull_start(&self, info: PullStartInfo);
    fn on_relay_pull_stop(&self, info: PullStopInfo);
    fn on_rtmp_connect(&self, info: RtmpConnectInfo);
}

// Notification event types

#[derive(Debug, Clone)]
pub struct PubStartInfo {
    pub session_id: String,
    pub protocol: String,
    pub url: String,
    pub app_name: String,
    pub stream_name: String,
    pub url_param: String,
    pub remote_addr: String,
    pub has_in_session: bool,
    pub has_out_session: bool,
}

#[derive(Debug, Clone)]
pub struct PubStopInfo {
    pub session_id: String,
    pub protocol: String,
    pub url: String,
    pub app_name: String,
    pub stream_name: String,
    pub url_param: String,
    pub remote_addr: String,
    pub has_in_session: bool,
    pub has_out_session: bool,
}

#[derive(Debug, Clone)]
pub struct SubStartInfo {
    pub session_id: String,
    pub protocol: String,
    pub url: String,
    pub app_name: String,
    pub stream_name: String,
    pub url_param: String,
    pub remote_addr: String,
    pub has_in_session: bool,
    pub has_out_session: bool,
}

#[derive(Debug, Clone)]
pub struct SubStopInfo {
    pub session_id: String,
    pub protocol: String,
    pub url: String,
    pub app_name: String,
    pub stream_name: String,
    pub url_param: String,
    pub remote_addr: String,
    pub has_in_session: bool,
    pub has_out_session: bool,
}

#[derive(Debug, Clone)]
pub struct PullStartInfo {
    pub session_id: String,
    pub protocol: String,
    pub url: String,
    pub app_name: String,
    pub stream_name: String,
    pub url_param: String,
    pub remote_addr: String,
}

#[derive(Debug, Clone)]
pub struct PullStopInfo {
    pub session_id: String,
    pub protocol: String,
    pub url: String,
    pub app_name: String,
    pub stream_name: String,
    pub url_param: String,
    pub remote_addr: String,
}

#[derive(Debug, Clone)]
pub struct RtmpConnectInfo {
    pub session_id: String,
    pub remote_addr: String,
    pub app: String,
    pub flash_ver: String,
    pub tc_url: String,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub groups: Vec<StatGroup>,
}
