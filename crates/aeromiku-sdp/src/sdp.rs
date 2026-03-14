// SDP (Session Description Protocol) parsing - RFC 4566

use std::collections::HashMap;

use aeromiku_core::error::{ProtocolError, ProtocolResult};

// RTP encoding name constants (case-insensitive matching used where needed)

pub const RTPMAP_ENCODING_NAME_H265: &str = "H265";
pub const RTPMAP_ENCODING_NAME_H264: &str = "H264";
pub const RTPMAP_ENCODING_NAME_AAC: &str = "MPEG4-GENERIC";
pub const RTPMAP_ENCODING_NAME_G711A: &str = "PCMA";
pub const RTPMAP_ENCODING_NAME_G711U: &str = "PCMU";
pub const RTPMAP_ENCODING_NAME_OPUS: &str = "opus";

// Well-known static payload type numbers (RFC 3551)

pub const MEDIA_DESC_PT_G711U: i32 = 0;
pub const MEDIA_DESC_PT_G711A: i32 = 8;
pub const MEDIA_DESC_PT_MP2: i32 = 14;

// Base (internal) codec type – mirrors Go's `base.AvPacketPt`

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecType {
    Unknown,
    H264,
    H265,
    Aac,
    G711A,
    G711U,
    Opus,
    Mp2,
}

impl std::fmt::Display for CodecType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CodecType::Unknown => write!(f, "unknown"),
            CodecType::H264 => write!(f, "H264"),
            CodecType::H265 => write!(f, "H265"),
            CodecType::Aac => write!(f, "AAC"),
            CodecType::G711A => write!(f, "G711A"),
            CodecType::G711U => write!(f, "G711U"),
            CodecType::Opus => write!(f, "Opus"),
            CodecType::Mp2 => write!(f, "MP2"),
        }
    }
}

// Raw SDP structures – direct parse products

/// Parsed `m=` line.
#[derive(Debug, Clone, Default)]
pub struct MLine {
    /// "audio", "video", "application", etc.
    pub media: String,
    /// Payload type number (first/only PT from the m= line).
    pub pt: i32,
    /// Port (usually 0 in RTSP contexts).
    pub port: u16,
    /// Protocol, e.g. "RTP/AVP".
    pub protocol: String,
}

/// Parsed `a=rtpmap:` line.
#[derive(Debug, Clone, Default)]
pub struct ARtpMap {
    pub payload_type: i32,
    pub encoding_name: String,
    pub clock_rate: i32,
    pub encoding_parameters: String,
}

/// Parsed `a=fmtp:` line.
#[derive(Debug, Clone, Default)]
pub struct AFmtPBase {
    /// Same as payload_type.
    pub format: i32,
    /// name -> value parameters.
    pub parameters: HashMap<String, String>,
}

/// Parsed `a=control:` line.
#[derive(Debug, Clone, Default)]
pub struct AControl {
    pub value: String,
}

/// One media description block: everything between successive `m=` lines.
#[derive(Debug, Clone, Default)]
pub struct MediaDesc {
    pub m: MLine,
    pub rtpmap: ARtpMap,
    pub fmtp: Option<AFmtPBase>,
    pub control: AControl,
}

/// Raw parsed SDP context – list of media descriptions.
#[derive(Debug, Clone, Default)]
pub struct RawContext {
    pub media_desc_list: Vec<MediaDesc>,
}

// High-level "logic" context – enriched with codec identification

/// High-level SDP context with codec identification, clock rates, and optional
/// codec-specific parameter data extracted from fmtp.
#[derive(Debug, Clone)]
pub struct SdpContext {
    /// The raw SDP text.
    pub raw_sdp: String,

    // -- Session-level fields ---
    /// `v=` protocol version (usually "0").
    pub version: String,
    /// `o=` origin line.
    pub origin: String,
    /// `s=` session name.
    pub session_name: String,
    /// `c=` connection info (session-level).
    pub connection: String,
    /// `t=` timing line.
    pub timing: String,
    /// Session-level `a=control:` (if any).
    pub session_control: String,

    // -- Media-level ---
    pub raw: RawContext,

    pub has_audio: bool,
    pub has_video: bool,

    pub audio_clock_rate: i32,
    pub video_clock_rate: i32,

    /// Internal base codec type for the audio track.
    pub audio_codec: CodecType,
    /// Internal base codec type for the video track.
    pub video_codec: CodecType,

    /// Original (SDP/RTP) payload type number for the audio track.
    pub audio_payload_type_origin: i32,
    /// Original (SDP/RTP) payload type number for the video track.
    pub video_payload_type_origin: i32,

    /// `a=control:` value for the audio track.
    pub audio_control: String,
    /// `a=control:` value for the video track.
    pub video_control: String,

    /// AAC Audio Specific Config bytes (decoded from fmtp `config` hex).
    pub asc: Option<Vec<u8>>,
    /// H.265 VPS (decoded from fmtp `sprop-vps` base64).
    pub vps: Option<Vec<u8>>,
    /// H.264/H.265 SPS (decoded from fmtp `sprop-parameter-sets` or `sprop-sps`).
    pub sps: Option<Vec<u8>>,
    /// H.264/H.265 PPS (decoded from fmtp `sprop-parameter-sets` or `sprop-pps`).
    pub pps: Option<Vec<u8>>,
}

impl Default for SdpContext {
    fn default() -> Self {
        Self {
            raw_sdp: String::new(),
            version: String::new(),
            origin: String::new(),
            session_name: String::new(),
            connection: String::new(),
            timing: String::new(),
            session_control: String::new(),
            raw: RawContext::default(),
            has_audio: false,
            has_video: false,
            audio_clock_rate: 0,
            video_clock_rate: 0,
            audio_codec: CodecType::Unknown,
            video_codec: CodecType::Unknown,
            audio_payload_type_origin: 0,
            video_payload_type_origin: 0,
            audio_control: String::new(),
            video_control: String::new(),
            asc: None,
            vps: None,
            sps: None,
            pps: None,
        }
    }
}

impl SdpContext {
    /// Returns `true` if the given original payload type matches the audio track.
    pub fn is_audio_payload_type_origin(&self, t: i32) -> bool {
        self.audio_payload_type_origin == t
    }

    /// Returns `true` if the given original payload type matches the video track.
    pub fn is_video_payload_type_origin(&self, t: i32) -> bool {
        self.video_payload_type_origin == t
    }

    /// Returns `true` if the given original payload type matches either track.
    pub fn is_payload_type_origin(&self, t: i32) -> bool {
        self.audio_payload_type_origin == t || self.video_payload_type_origin == t
    }

    /// Whether the audio track can be unpacked (AAC with ASC, or G711, or Opus).
    pub fn is_audio_unpackable(&self) -> bool {
        (self.audio_codec == CodecType::Aac && self.asc.is_some())
            || self.audio_codec == CodecType::G711A
            || self.audio_codec == CodecType::G711U
            || self.audio_codec == CodecType::Opus
    }

    /// Whether the video track can be unpacked (H.264 or H.265).
    pub fn is_video_unpackable(&self) -> bool {
        self.video_codec == CodecType::H264 || self.video_codec == CodecType::H265
    }

    /// Returns `true` if the given URI ends with the audio control string.
    pub fn is_audio_uri(&self, uri: &str) -> bool {
        !self.audio_control.is_empty() && uri.ends_with(&self.audio_control)
    }

    /// Returns `true` if the given URI ends with the video control string.
    pub fn is_video_uri(&self, uri: &str) -> bool {
        !self.video_control.is_empty() && uri.ends_with(&self.video_control)
    }

    pub fn has_audio_control(&self) -> bool {
        !self.audio_control.is_empty()
    }

    pub fn has_video_control(&self) -> bool {
        !self.video_control.is_empty()
    }

    /// Build the full SETUP URI for the audio track.
    pub fn make_audio_setup_uri(&self, base_uri: &str) -> String {
        make_setup_uri(base_uri, &self.audio_control)
    }

    /// Build the full SETUP URI for the video track.
    pub fn make_video_setup_uri(&self, base_uri: &str) -> String {
        make_setup_uri(base_uri, &self.video_control)
    }
}

fn make_setup_uri(base_uri: &str, a_control: &str) -> String {
    if a_control.starts_with("rtsp://") {
        a_control.to_string()
    } else {
        format!("{}/{}", base_uri, a_control)
    }
}

// Parsing – raw layer

/// Parse an `m=` line, e.g. `m=video 0 RTP/AVP 96`.
fn parse_m(line: &str) -> ProtocolResult<MLine> {
    let s = line.strip_prefix("m=").unwrap_or(line);
    let items: Vec<&str> = s.split_whitespace().collect();
    if items.is_empty() {
        return Err(ProtocolError::Sdp("invalid m= line".into()));
    }
    let mut m = MLine {
        media: items[0].to_string(),
        ..Default::default()
    };
    if items.len() > 1 {
        m.port = items[1].parse::<u16>().unwrap_or(0);
    }
    if items.len() > 2 {
        m.protocol = items[2].to_string();
    }
    if items.len() > 3 {
        m.pt = items[3].parse::<i32>().unwrap_or(0);
    }
    Ok(m)
}

/// Parse an `a=rtpmap:` line.
///
/// Format: `a=rtpmap:<payload type> <encoding name>/<clock rate>[/<encoding parameters>]`
fn parse_rtpmap(line: &str) -> ProtocolResult<ARtpMap> {
    // Allow both "a=rtpmap:..." and bare "rtpmap:..."
    let after_colon = match line.split_once(':') {
        Some((_, rest)) => rest,
        None => return Err(ProtocolError::Sdp("invalid rtpmap line".into())),
    };

    let (pt_str, rest) = match after_colon.split_once(' ') {
        Some(pair) => pair,
        None => return Err(ProtocolError::Sdp("invalid rtpmap line".into())),
    };

    let payload_type: i32 = pt_str
        .parse()
        .map_err(|_| ProtocolError::Sdp(format!("invalid rtpmap payload type: {}", pt_str)))?;

    let parts: Vec<&str> = rest.splitn(3, '/').collect();
    match parts.len() {
        2 | 3 => {
            let encoding_name = parts[0].to_string();
            let clock_rate: i32 = parts[1].parse().map_err(|_| {
                ProtocolError::Sdp(format!("invalid rtpmap clock rate: {}", parts[1]))
            })?;
            let encoding_parameters = if parts.len() == 3 {
                parts[2].to_string()
            } else {
                String::new()
            };
            Ok(ARtpMap {
                payload_type,
                encoding_name,
                clock_rate,
                encoding_parameters,
            })
        }
        _ => Err(ProtocolError::Sdp("invalid rtpmap encoding".into())),
    }
}

/// Parse an `a=fmtp:` line.
///
/// Format: `a=fmtp:<format> <name>=<value>[; <name>=<value>]`
fn parse_fmtp(line: &str) -> ProtocolResult<AFmtPBase> {
    let after_colon = match line.split_once(':') {
        Some((_, rest)) => rest,
        None => return Err(ProtocolError::Sdp("invalid fmtp line".into())),
    };

    let (format_str, params_str) = match after_colon.split_once(' ') {
        Some(pair) => pair,
        None => return Err(ProtocolError::Sdp("invalid fmtp line".into())),
    };

    let format: i32 = format_str
        .parse()
        .map_err(|_| ProtocolError::Sdp(format!("invalid fmtp format: {}", format_str)))?;

    // Trim leading/trailing semicolons (edge cases seen in the wild).
    let params_str = params_str.trim_start_matches(';').trim_end_matches(';');

    let mut parameters = HashMap::new();
    for part in params_str.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((k, v)) = part.split_once('=') {
            parameters.insert(k.trim().to_string(), v.trim().to_string());
        } else {
            // Some fmtp parameters are flags without values (e.g. "DecoderTag=h3c-v3 RTCP=0"
            // where "RTCP=0" is actually a separate param but after space-separated split
            // inside a single semicolon-delimited segment this can happen).
            // Best-effort: skip entries that have no '='.
            // However, per spec this is malformed, so warn and continue.
            tracing::warn!("skipping fmtp parameter without '=': {:?}", part);
        }
    }

    Ok(AFmtPBase { format, parameters })
}

/// Parse an `a=control:` line.
fn parse_control(line: &str) -> ProtocolResult<AControl> {
    let value = line
        .strip_prefix("a=control:")
        .ok_or_else(|| ProtocolError::Sdp("invalid control line".into()))?;
    Ok(AControl {
        value: value.to_string(),
    })
}

/// Parse raw SDP lines into a [`RawContext`].
///
/// This handles the retry logic from the Go implementation where multi-line
/// fmtp values are concatenated.
fn parse_raw_context(lines: &[&str]) -> ProtocolResult<RawContext> {
    match parse_raw_context_inner(lines) {
        Ok(ctx) => Ok(ctx),
        Err(_) => {
            // Retry: concatenate continuation lines for fmtp (Go TestCase13).
            let mut merged: Vec<String> = Vec::new();
            let mut i = 0;
            while i < lines.len() {
                if lines[i].starts_with("a=fmtp") {
                    let mut combined = lines[i].to_string();
                    let mut j = i + 1;
                    while j < lines.len()
                        && !lines[j].starts_with("m=")
                        && !lines[j].starts_with("a=")
                    {
                        combined.push_str(lines[j]);
                        j += 1;
                    }
                    merged.push(combined);
                    i = j;
                } else {
                    merged.push(lines[i].to_string());
                    i += 1;
                }
            }
            let refs: Vec<&str> = merged.iter().map(|s| s.as_str()).collect();
            parse_raw_context_inner(&refs)
        }
    }
}

fn parse_raw_context_inner(lines: &[&str]) -> ProtocolResult<RawContext> {
    let mut ctx = RawContext::default();
    let mut current: Option<MediaDesc> = None;

    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if line.starts_with("m=") {
            let m = parse_m(line)?;
            if let Some(md) = current.take() {
                ctx.media_desc_list.push(md);
            }
            current = Some(MediaDesc {
                m,
                ..Default::default()
            });
        }

        if line.starts_with("a=rtpmap") {
            let rtpmap = parse_rtpmap(line)?;
            if let Some(ref mut md) = current {
                md.rtpmap = rtpmap;
            }
        }

        if line.starts_with("a=fmtp") {
            let fmtp = parse_fmtp(line)?;
            if let Some(ref mut md) = current {
                md.fmtp = Some(fmtp);
            }
        }

        if line.starts_with("a=control") {
            let control = parse_control(line)?;
            if let Some(ref mut md) = current {
                md.control = control;
            }
        }
    }

    if let Some(md) = current {
        ctx.media_desc_list.push(md);
    }

    Ok(ctx)
}

// Parsing – logic / high-level layer

/// Parse a raw SDP string into a fully-resolved [`SdpContext`].
///
/// This is the main entry point. It performs line-by-line parsing, extracts
/// session-level fields, identifies audio/video codec types from rtpmap
/// encoding names (and falls back to static PT numbers from RFC 3551), and
/// decodes codec-specific parameters (SPS/PPS, VPS, ASC) from fmtp.
pub fn parse_sdp(raw: &str) -> ProtocolResult<SdpContext> {
    // Normalise line endings – accept both \r\n and \n.
    let normalised = raw.replace("\r\n", "\n");
    let all_lines: Vec<&str> = normalised.split('\n').collect();

    // Extract session-level fields before handing off to raw parser
    let mut ctx = SdpContext::default();
    ctx.raw_sdp = raw.to_string();

    for line in &all_lines {
        let line = line.trim();
        if line.starts_with("m=") {
            // Stop session-level scanning once we hit a media line.
            break;
        }
        if let Some(val) = line.strip_prefix("v=") {
            ctx.version = val.to_string();
        } else if let Some(val) = line.strip_prefix("o=") {
            ctx.origin = val.to_string();
        } else if let Some(val) = line.strip_prefix("s=") {
            ctx.session_name = val.to_string();
        } else if let Some(val) = line.strip_prefix("c=") {
            ctx.connection = val.to_string();
        } else if let Some(val) = line.strip_prefix("t=") {
            ctx.timing = val.to_string();
        } else if let Some(val) = line.strip_prefix("a=control:") {
            ctx.session_control = val.to_string();
        }
    }

    // Parse raw media descriptions
    // The raw parser expects \r\n-split lines; we already split on \n above.
    let refs: Vec<&str> = all_lines.iter().copied().collect();
    let raw_ctx = parse_raw_context(&refs)?;

    // Build logic context from raw media descriptions
    for md in &raw_ctx.media_desc_list {
        match md.m.media.as_str() {
            "audio" => {
                ctx.has_audio = true;
                ctx.audio_clock_rate = md.rtpmap.clock_rate;
                ctx.audio_control = md.control.value.clone();
                ctx.audio_payload_type_origin = md.rtpmap.payload_type;

                if md.rtpmap.encoding_name.eq_ignore_ascii_case(RTPMAP_ENCODING_NAME_AAC) {
                    ctx.audio_codec = CodecType::Aac;
                    if let Some(ref fmtp) = md.fmtp {
                        match parse_asc(fmtp) {
                            Ok(asc) => ctx.asc = Some(asc),
                            Err(e) => {
                                tracing::warn!("parse asc from fmtp failed: {}", e);
                            }
                        }
                    } else {
                        tracing::warn!("aac fmtp not present");
                    }
                } else if md
                    .rtpmap
                    .encoding_name
                    .eq_ignore_ascii_case(RTPMAP_ENCODING_NAME_G711A)
                {
                    ctx.audio_codec = CodecType::G711A;
                } else if md
                    .rtpmap
                    .encoding_name
                    .eq_ignore_ascii_case(RTPMAP_ENCODING_NAME_G711U)
                {
                    ctx.audio_codec = CodecType::G711U;
                } else if md
                    .rtpmap
                    .encoding_name
                    .eq_ignore_ascii_case(RTPMAP_ENCODING_NAME_OPUS)
                {
                    ctx.audio_codec = CodecType::Opus;
                } else {
                    // Fallback: identify by static PT numbers (RFC 3551).
                    // e.g. ffmpeg may omit rtpmap but use PT=8 for PCMA.
                    if md.m.pt == MEDIA_DESC_PT_G711U {
                        ctx.audio_codec = CodecType::G711U;
                        ctx.audio_payload_type_origin = MEDIA_DESC_PT_G711U;
                        if ctx.audio_clock_rate == 0 {
                            ctx.audio_clock_rate = 8000;
                        }
                    } else if md.m.pt == MEDIA_DESC_PT_G711A {
                        ctx.audio_codec = CodecType::G711A;
                        ctx.audio_payload_type_origin = MEDIA_DESC_PT_G711A;
                        if ctx.audio_clock_rate == 0 {
                            ctx.audio_clock_rate = 8000;
                        }
                    } else if md.m.pt == MEDIA_DESC_PT_MP2 {
                        ctx.audio_codec = CodecType::Mp2;
                        ctx.audio_payload_type_origin = MEDIA_DESC_PT_MP2;
                        if ctx.audio_clock_rate == 0 {
                            ctx.audio_clock_rate = 8000;
                        }
                    } else {
                        if md.m.pt != 0 {
                            tracing::warn!("unknown audio payload type: pt={}", md.m.pt);
                        }
                        ctx.audio_codec = CodecType::Unknown;
                    }
                }
            }
            "video" => {
                ctx.has_video = true;
                ctx.video_clock_rate = md.rtpmap.clock_rate;
                ctx.video_control = md.control.value.clone();
                ctx.video_payload_type_origin = md.rtpmap.payload_type;

                match md.rtpmap.encoding_name.as_str() {
                    n if n.eq_ignore_ascii_case(RTPMAP_ENCODING_NAME_H264) => {
                        ctx.video_codec = CodecType::H264;
                        if let Some(ref fmtp) = md.fmtp {
                            match parse_sps_pps(fmtp) {
                                Ok((sps, pps)) => {
                                    ctx.sps = Some(sps);
                                    ctx.pps = Some(pps);
                                }
                                Err(e) => {
                                    tracing::warn!("parse sps/pps from fmtp failed: {}", e);
                                }
                            }
                        } else {
                            tracing::warn!("avc fmtp not present");
                        }
                    }
                    n if n.eq_ignore_ascii_case(RTPMAP_ENCODING_NAME_H265) => {
                        ctx.video_codec = CodecType::H265;
                        if let Some(ref fmtp) = md.fmtp {
                            match parse_vps_sps_pps(fmtp) {
                                Ok((vps, sps, pps)) => {
                                    ctx.vps = Some(vps);
                                    ctx.sps = Some(sps);
                                    ctx.pps = Some(pps);
                                }
                                Err(e) => {
                                    tracing::warn!("parse vps/sps/pps from fmtp failed: {}", e);
                                }
                            }
                        } else {
                            tracing::warn!("hevc fmtp not present");
                        }
                    }
                    _ => {
                        ctx.video_codec = CodecType::Unknown;
                    }
                }
            }
            _ => {
                // Ignore application, vzinfo, etc.
            }
        }
    }

    ctx.raw = raw_ctx;
    Ok(ctx)
}

// Codec parameter extraction helpers

/// Decode AAC Audio Specific Config from fmtp `config` hex string.
fn parse_asc(fmtp: &AFmtPBase) -> ProtocolResult<Vec<u8>> {
    let config = fmtp
        .parameters
        .get("config")
        .ok_or_else(|| ProtocolError::Sdp("fmtp missing 'config' for AAC".into()))?;
    if config.len() < 4 || config.len() % 2 != 0 {
        return Err(ProtocolError::Sdp(format!(
            "invalid AAC config hex length: {}",
            config.len()
        )));
    }
    hex_decode(config).map_err(|e| ProtocolError::Sdp(format!("invalid AAC config hex: {}", e)))
}

/// Decode H.264 SPS and PPS from fmtp `sprop-parameter-sets` (base64, comma-separated).
fn parse_sps_pps(fmtp: &AFmtPBase) -> ProtocolResult<(Vec<u8>, Vec<u8>)> {
    let sprop = fmtp
        .parameters
        .get("sprop-parameter-sets")
        .ok_or_else(|| ProtocolError::Sdp("fmtp missing 'sprop-parameter-sets'".into()))?;

    let (sps_b64, pps_b64) = sprop
        .split_once(',')
        .ok_or_else(|| ProtocolError::Sdp("sprop-parameter-sets missing comma separator".into()))?;

    let sps = base64_decode(sps_b64.trim())
        .map_err(|e| ProtocolError::Sdp(format!("invalid SPS base64: {}", e)))?;
    let pps = base64_decode(pps_b64.trim())
        .map_err(|e| ProtocolError::Sdp(format!("invalid PPS base64: {}", e)))?;

    Ok((sps, pps))
}

/// Decode H.265 VPS, SPS, and PPS from fmtp `sprop-vps`, `sprop-sps`, `sprop-pps`.
fn parse_vps_sps_pps(fmtp: &AFmtPBase) -> ProtocolResult<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let vps_b64 = fmtp
        .parameters
        .get("sprop-vps")
        .ok_or_else(|| ProtocolError::Sdp("fmtp missing 'sprop-vps'".into()))?;
    let sps_b64 = fmtp
        .parameters
        .get("sprop-sps")
        .ok_or_else(|| ProtocolError::Sdp("fmtp missing 'sprop-sps'".into()))?;
    let pps_b64 = fmtp
        .parameters
        .get("sprop-pps")
        .ok_or_else(|| ProtocolError::Sdp("fmtp missing 'sprop-pps'".into()))?;

    let vps = base64_decode(vps_b64)
        .map_err(|e| ProtocolError::Sdp(format!("invalid VPS base64: {}", e)))?;
    let sps = base64_decode(sps_b64)
        .map_err(|e| ProtocolError::Sdp(format!("invalid SPS base64: {}", e)))?;
    let pps = base64_decode(pps_b64)
        .map_err(|e| ProtocolError::Sdp(format!("invalid PPS base64: {}", e)))?;

    Ok((vps, sps, pps))
}

// Minimal base64 / hex helpers (no external crate needed)

/// Standard base64 decode (RFC 4648 alphabet, with padding).
fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    fn val(c: u8) -> Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("invalid base64 char: {}", c as char)),
        }
    }

    let input = input.trim_end_matches('=');
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);

    let chunks = bytes.len() / 4;
    let rem = bytes.len() % 4;

    for i in 0..chunks {
        let b0 = val(bytes[i * 4])?;
        let b1 = val(bytes[i * 4 + 1])?;
        let b2 = val(bytes[i * 4 + 2])?;
        let b3 = val(bytes[i * 4 + 3])?;
        out.push((b0 << 2) | (b1 >> 4));
        out.push((b1 << 4) | (b2 >> 2));
        out.push((b2 << 6) | b3);
    }

    if rem == 2 {
        let b0 = val(bytes[chunks * 4])?;
        let b1 = val(bytes[chunks * 4 + 1])?;
        out.push((b0 << 2) | (b1 >> 4));
    } else if rem == 3 {
        let b0 = val(bytes[chunks * 4])?;
        let b1 = val(bytes[chunks * 4 + 1])?;
        let b2 = val(bytes[chunks * 4 + 2])?;
        out.push((b0 << 2) | (b1 >> 4));
        out.push((b1 << 4) | (b2 >> 2));
    }

    Ok(out)
}

/// Simple hex decode.
fn hex_decode(input: &str) -> Result<Vec<u8>, String> {
    if input.len() % 2 != 0 {
        return Err("odd-length hex string".into());
    }
    let mut out = Vec::with_capacity(input.len() / 2);
    let bytes = input.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let hi = hex_nibble(bytes[i])?;
        let lo = hex_nibble(bytes[i + 1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(format!("invalid hex char: {}", b as char)),
    }
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;

    // Golden SDP from the Go test suite.
    const GOLDEN_SDP: &str = "v=0\r\n\
        o=- 0 0 IN IP6 ::1\r\n\
        s=No Name\r\n\
        c=IN IP6 ::1\r\n\
        t=0 0\r\n\
        a=tool:libavformat 57.83.100\r\n\
        m=video 0 RTP/AVP 96\r\n\
        b=AS:212\r\n\
        a=rtpmap:96 H264/90000\r\n\
        a=fmtp:96 packetization-mode=1; sprop-parameter-sets=Z2QAIKzZQMApsBEAAAMAAQAAAwAyDxgxlg==,aOvssiw=; profile-level-id=640020\r\n\
        a=control:streamid=0\r\n\
        m=audio 0 RTP/AVP 97\r\n\
        b=AS:30\r\n\
        a=rtpmap:97 MPEG4-GENERIC/44100/2\r\n\
        a=fmtp:97 profile-level-id=1;mode=AAC-hbr;sizelength=13;indexlength=3;indexdeltalength=3; config=1210\r\n\
        a=control:streamid=1\r\n";

    #[test]
    fn test_parse_golden_sdp() {
        let ctx = parse_sdp(GOLDEN_SDP).unwrap();

        assert!(ctx.has_audio);
        assert!(ctx.has_video);
        assert_eq!(ctx.audio_clock_rate, 44100);
        assert_eq!(ctx.video_clock_rate, 90000);
        assert!(ctx.is_audio_payload_type_origin(97));
        assert!(ctx.is_video_payload_type_origin(96));
        assert_eq!(ctx.audio_codec, CodecType::Aac);
        assert_eq!(ctx.video_codec, CodecType::H264);
        assert_eq!(ctx.audio_control, "streamid=1");
        assert_eq!(ctx.video_control, "streamid=0");
        assert!(ctx.asc.is_some());
        assert!(ctx.vps.is_none());
        assert!(ctx.sps.is_some());
        assert!(ctx.pps.is_some());

        // Verify SPS bytes match the Go golden.
        let expected_sps: Vec<u8> = vec![
            0x67, 0x64, 0x00, 0x20, 0xAC, 0xD9, 0x40, 0xC0, 0x29, 0xB0, 0x11, 0x00, 0x00, 0x03,
            0x00, 0x01, 0x00, 0x00, 0x03, 0x00, 0x32, 0x0F, 0x18, 0x31, 0x96,
        ];
        assert_eq!(ctx.sps.unwrap(), expected_sps);

        let expected_pps: Vec<u8> = vec![0x68, 0xEB, 0xEC, 0xB2, 0x2C];
        assert_eq!(ctx.pps.unwrap(), expected_pps);

        // ASC
        assert_eq!(ctx.asc.unwrap(), vec![0x12, 0x10]);
    }

    #[test]
    fn test_parse_rtpmap() {
        let r = parse_rtpmap("a=rtpmap:96 H264/90000").unwrap();
        assert_eq!(r.payload_type, 96);
        assert_eq!(r.encoding_name, "H264");
        assert_eq!(r.clock_rate, 90000);
        assert!(r.encoding_parameters.is_empty());

        let r = parse_rtpmap("a=rtpmap:97 MPEG4-GENERIC/44100/2").unwrap();
        assert_eq!(r.payload_type, 97);
        assert_eq!(r.encoding_name, "MPEG4-GENERIC");
        assert_eq!(r.clock_rate, 44100);
        assert_eq!(r.encoding_parameters, "2");

        let r = parse_rtpmap("a=rtpmap:96 H265/90000").unwrap();
        assert_eq!(r.payload_type, 96);
        assert_eq!(r.encoding_name, "H265");
        assert_eq!(r.clock_rate, 90000);
    }

    #[test]
    fn test_parse_fmtp() {
        let f = parse_fmtp(
            "a=fmtp:96 packetization-mode=1; sprop-parameter-sets=Z2QAIKzZQMApsBEAAAMAAQAAAwAyDxgxlg==,aOvssiw=; profile-level-id=640020"
        ).unwrap();
        assert_eq!(f.format, 96);
        assert_eq!(f.parameters.get("packetization-mode").unwrap(), "1");
        assert_eq!(
            f.parameters.get("sprop-parameter-sets").unwrap(),
            "Z2QAIKzZQMApsBEAAAMAAQAAAwAyDxgxlg==,aOvssiw="
        );
        assert_eq!(f.parameters.get("profile-level-id").unwrap(), "640020");

        let f = parse_fmtp(
            "a=fmtp:97 profile-level-id=1;mode=AAC-hbr;sizelength=13;indexlength=3;indexdeltalength=3; config=1210"
        ).unwrap();
        assert_eq!(f.format, 97);
        assert_eq!(f.parameters.get("mode").unwrap(), "AAC-hbr");
        assert_eq!(f.parameters.get("config").unwrap(), "1210");
    }

    #[test]
    fn test_parse_fmtp_leading_semicolon() {
        // TestCase11 – leading semicolon
        let f = parse_fmtp(
            "a=fmtp:96 ;packetization-mode=1;sprop-parameter-sets=Z00AKpY1QPAET8s3AQEBQAABwgAAV+Qh,aO4xsg=="
        ).unwrap();
        assert_eq!(f.format, 96);
        assert_eq!(f.parameters.get("packetization-mode").unwrap(), "1");
    }

    #[test]
    fn test_parse_fmtp_trailing_semicolon() {
        // TestCase12 – trailing semicolon
        let f = parse_fmtp(
            "a=fmtp:104 profile-level-id=15; streamtype=5; mode=AAC-hbr; config=1408;SizeLength=13; IndexLength=3; IndexDeltaLength=3; Profile=1;"
        ).unwrap();
        assert_eq!(f.format, 104);
        assert_eq!(f.parameters.get("config").unwrap(), "1408");
        assert_eq!(f.parameters.get("Profile").unwrap(), "1");
    }

    #[test]
    fn test_session_level_fields() {
        let ctx = parse_sdp(GOLDEN_SDP).unwrap();
        assert_eq!(ctx.version, "0");
        assert_eq!(ctx.origin, "- 0 0 IN IP6 ::1");
        assert_eq!(ctx.session_name, "No Name");
        assert_eq!(ctx.connection, "IN IP6 ::1");
        assert_eq!(ctx.timing, "0 0");
    }

    #[test]
    fn test_case2_h265_video_only() {
        let sdp = "v=0\r\n\
            o=- 2252316233 2252316233 IN IP4 0.0.0.0\r\n\
            s=Media Server\r\n\
            c=IN IP4 0.0.0.0\r\n\
            t=0 0\r\n\
            a=control:*\r\n\
            a=packetization-supported:DH\r\n\
            a=rtppayload-supported:DH\r\n\
            a=range:npt=now-\r\n\
            m=video 0 RTP/AVP 98\r\n\
            a=control:trackID=0\r\n\
            a=framerate:25.000000\r\n\
            a=rtpmap:98 H265/90000\r\n\
            a=fmtp:98 profile-id=1;sprop-sps=QgEBAWAAAAMAsAAAAwAAAwBaoAWCAJBY2uSTL5A=;sprop-pps=RAHA8vA8kA==;sprop-vps=QAEMAf//AWAAAAMAsAAAAwAAAwBarAk=\r\n\
            a=recvonly\r\n";
        let ctx = parse_sdp(sdp).unwrap();
        assert!(!ctx.has_audio);
        assert!(ctx.has_video);
        assert_eq!(ctx.video_clock_rate, 90000);
        assert!(ctx.is_video_payload_type_origin(98));
        assert_eq!(ctx.video_codec, CodecType::H265);
        assert_eq!(ctx.video_control, "trackID=0");
        assert!(ctx.asc.is_none());
        assert!(ctx.vps.is_some());
        assert!(ctx.sps.is_some());
        assert!(ctx.pps.is_some());
    }

    #[test]
    fn test_case4_g711a_by_rtpmap() {
        let sdp = "v=0\r\n\
            o=- 1109162014219182 0 IN IP4 0.0.0.0\r\n\
            s=HIK Media Server V3.4.103\r\n\
            i=HIK Media Server Session Description : standard\r\n\
            e=NONE\r\n\
            c=IN IP4 0.0.0.0\r\n\
            t=0 0\r\n\
            a=control:*\r\n\
            b=AS:1034\r\n\
            a=range:npt=now-\r\n\
            m=video 0 RTP/AVP 96\r\n\
            i=Video Media\r\n\
            a=rtpmap:96 H264/90000\r\n\
            a=fmtp:96 profile-level-id=4D0014;packetization-mode=0;sprop-parameter-sets=Z2QAIK2EAQwgCGEAQwgCGEAQwgCEO1AoA803AQEBQAAAAwBAAAAMoQ==,aO48sA==\r\n\
            a=control:trackID=video\r\n\
            b=AS:1024\r\n\
            m=audio 0 RTP/AVP 8\r\n\
            i=Audio Media\r\n\
            a=rtpmap:8 PCMA/8000\r\n\
            a=control:trackID=audio\r\n\
            b=AS:10\r\n";
        let ctx = parse_sdp(sdp).unwrap();
        assert!(ctx.has_audio);
        assert!(ctx.has_video);
        assert_eq!(ctx.audio_clock_rate, 8000);
        assert_eq!(ctx.video_clock_rate, 90000);
        assert!(ctx.is_audio_payload_type_origin(8));
        assert!(ctx.is_video_payload_type_origin(96));
        assert_eq!(ctx.video_codec, CodecType::H264);
        assert_eq!(ctx.audio_control, "trackID=audio");
        assert_eq!(ctx.video_control, "trackID=video");
        assert!(ctx.asc.is_none());
        assert!(ctx.vps.is_none());
        assert!(ctx.sps.is_some());
        assert!(ctx.pps.is_some());
    }

    #[test]
    fn test_case6_h265_with_g711a_fallback() {
        let sdp = "v=0\r\n\
            o=- 1109162014219182 0 IN IP4 0.0.0.0\r\n\
            s=HIK Media Server V3.4.96\r\n\
            i=HIK Media Server Session Description : standard\r\n\
            e=NONE\r\n\
            c=IN IP4 0.0.0.0\r\n\
            t=0 0\r\n\
            a=control:*\r\n\
            b=AS:2058\r\n\
            a=range:npt=now-\r\n\
            m=video 0 RTP/AVP 96\r\n\
            i=Video Media\r\n\
            a=rtpmap:96 H265/90000\r\n\
            a=control:trackID=video\r\n\
            b=AS:2048\r\n\
            m=audio 0 RTP/AVP 8\r\n\
            i=Audio Media\r\n\
            a=rtpmap:8 PCMA/8000\r\n\
            a=control:trackID=audio\r\n\
            b=AS:10\r\n";
        let ctx = parse_sdp(sdp).unwrap();
        assert_eq!(ctx.audio_clock_rate, 8000);
        assert_eq!(ctx.video_clock_rate, 90000);
        assert_eq!(ctx.audio_codec, CodecType::G711A);
        assert_eq!(ctx.video_codec, CodecType::H265);
        assert_eq!(ctx.audio_payload_type_origin, 8);
        assert_eq!(ctx.video_payload_type_origin, 96);
        assert_eq!(ctx.audio_control, "trackID=audio");
        assert_eq!(ctx.video_control, "trackID=video");
        assert!(ctx.asc.is_none());
        assert!(ctx.vps.is_none());
        assert!(ctx.sps.is_none());
        assert!(ctx.pps.is_none());
        assert!(ctx.has_audio);
        assert!(ctx.has_video);
    }

    #[test]
    fn test_case18_g711a_by_static_pt() {
        // Audio track has m=audio PT=8 with no rtpmap encoding name match,
        // but rtpmap line says PCMA => G711A by encoding name.
        // Actually this test has no rtpmap at all for audio, just m= PT 8.
        let sdp = "v=0\r\n\
            o=- 0 0 IN IP4 127.0.0.1\r\n\
            s=No Name\r\n\
            c=IN IP4 127.0.0.1\r\n\
            t=0 0\r\n\
            a=tool:libavformat LIBAVFORMAT_VERSION\r\n\
            m=video 0 RTP/AVP 96\r\n\
            a=rtpmap:96 H264/90000\r\n\
            a=fmtp:96 packetization-mode=1; sprop-parameter-sets=Z2QAFqyyAUBf8uAiAAADAAIAAAMAPB4sXJA=,aOvDyyLA; profile-level-id=640016\r\n\
            a=control:streamid=0\r\n\
            m=audio 0 RTP/AVP 8\r\n\
            b=AS:64\r\n\
            a=control:streamid=1\r\n";
        let ctx = parse_sdp(sdp).unwrap();
        assert!(ctx.is_audio_payload_type_origin(8));
        assert!(ctx.is_audio_unpackable());
        assert_eq!(ctx.audio_codec, CodecType::G711A);
    }

    #[test]
    fn test_control_uri_rtsp_prefix() {
        let sdp = "v=0\r\n\
            o=- 1001 1 IN IP4 192.168.0.221\r\n\
            s=VCP IPC Realtime stream\r\n\
            m=video 0 RTP/AVP 105\r\n\
            c=IN IP4 192.168.0.221\r\n\
            a=control:rtsp://192.168.0.221/media/video1/video\r\n\
            a=rtpmap:105 H264/90000\r\n\
            a=fmtp:105 profile-level-id=64002a; packetization-mode=1; sprop-parameter-sets=Z2QAKq2EAQwgCGEAQwgCGEAQwgCEO1A8ARPyzcBAQFAAAD6AAAnECEA=,aO4xshs=\r\n\
            a=recvonly\r\n";
        let ctx = parse_sdp(sdp).unwrap();
        assert_eq!(
            ctx.video_control,
            "rtsp://192.168.0.221/media/video1/video"
        );
        // When control is a full rtsp:// URI, make_setup_uri returns it as-is.
        assert_eq!(
            ctx.make_video_setup_uri("rtsp://192.168.0.221/stream"),
            "rtsp://192.168.0.221/media/video1/video"
        );
    }

    #[test]
    fn test_make_setup_uri_relative() {
        let ctx = parse_sdp(GOLDEN_SDP).unwrap();
        assert_eq!(
            ctx.make_video_setup_uri("rtsp://host/stream"),
            "rtsp://host/stream/streamid=0"
        );
        assert_eq!(
            ctx.make_audio_setup_uri("rtsp://host/stream"),
            "rtsp://host/stream/streamid=1"
        );
    }

    #[test]
    fn test_is_audio_video_uri() {
        let ctx = parse_sdp(GOLDEN_SDP).unwrap();
        assert!(ctx.is_audio_uri("rtsp://host/stream/streamid=1"));
        assert!(!ctx.is_audio_uri("rtsp://host/stream/streamid=0"));
        assert!(ctx.is_video_uri("rtsp://host/stream/streamid=0"));
        assert!(!ctx.is_video_uri("rtsp://host/stream/streamid=1"));
    }

    #[test]
    fn test_pcmu_by_rtpmap() {
        let sdp = "v=0\r\n\
            o=08154911501886160101 1672977368 1672977368 IN IP4 192.168.8.105\r\n\
            s=Unnamed\r\n\
            t=0 0\r\n\
            c=IN IP4 127.0.0.1\r\n\
            m=video 0 RTP/AVP 99\r\n\
            a=rtpmap:99 H264/90000\r\n\
            a=control:trackID=1\r\n\
            m=audio 0 RTP/AVP 0\r\n\
            a=rtpmap:0 PCMU/8000\r\n\
            a=control:trackID=2\r\n";
        let ctx = parse_sdp(sdp).unwrap();
        assert_eq!(ctx.audio_codec, CodecType::G711U);
    }

    #[test]
    fn test_base64_roundtrip() {
        // Known value: "aOvssiw=" decodes to [0x68, 0xEB, 0xEC, 0xB2, 0x2C]
        let decoded = base64_decode("aOvssiw=").unwrap();
        assert_eq!(decoded, vec![0x68, 0xEB, 0xEC, 0xB2, 0x2C]);
    }

    #[test]
    fn test_hex_roundtrip() {
        let decoded = hex_decode("1210").unwrap();
        assert_eq!(decoded, vec![0x12, 0x10]);
    }

    #[test]
    fn test_session_control() {
        let sdp = "v=0\r\n\
            o=- 2252316233 2252316233 IN IP4 0.0.0.0\r\n\
            s=Media Server\r\n\
            c=IN IP4 0.0.0.0\r\n\
            t=0 0\r\n\
            a=control:*\r\n\
            m=video 0 RTP/AVP 96\r\n\
            a=rtpmap:96 H264/90000\r\n\
            a=control:trackID=0\r\n";
        let ctx = parse_sdp(sdp).unwrap();
        assert_eq!(ctx.session_control, "*");
    }

    #[test]
    fn test_newline_only_separator() {
        // Some producers use \n instead of \r\n.
        let sdp = "v=0\n\
            o=- 0 0 IN IP4 0.0.0.0\n\
            s=Test\n\
            t=0 0\n\
            m=video 0 RTP/AVP 96\n\
            a=rtpmap:96 H264/90000\n\
            a=control:track1\n";
        let ctx = parse_sdp(sdp).unwrap();
        assert!(ctx.has_video);
        assert_eq!(ctx.video_codec, CodecType::H264);
        assert_eq!(ctx.video_control, "track1");
    }
}
