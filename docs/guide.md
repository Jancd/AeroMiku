# AeroMiku User Guide

AeroMiku is a high-performance live streaming media server written in Rust. It
supports RTMP ingest, multi-protocol output (HTTP-FLV, HTTP-TS, HLS, RTSP), and
a REST control API. It is built as a Cargo workspace of focused, reusable
crates.

## Table of Contents

- [Quick Start](#quick-start)
- [Configuration](#configuration)
- [Supported Protocols](#supported-protocols)
- [HTTP Control API](#http-control-api)
- [Authentication](#authentication)
- [Architecture Overview](#architecture-overview)
- [Crate Map](#crate-map)
- [Codec Support](#codec-support)

## Quick Start

### Build

```bash
cargo build --release
```

The server binary is produced at `target/release/aeromiku`.

### Run with defaults

```bash
./target/release/aeromiku
```

This starts the RTMP listener on `0.0.0.0:1935` with default settings.

### Run with a config file

```bash
./target/release/aeromiku -c config.json
```

### Check version

```bash
./target/release/aeromiku -v
```

### Publish a test stream

Using FFmpeg to publish an RTMP stream:

```bash
ffmpeg -re -i input.mp4 -c copy -f flv rtmp://127.0.0.1:1935/live/stream1
```

### Subscribe

| Protocol | URL |
|----------|-----|
| RTMP     | `rtmp://127.0.0.1:1935/live/stream1` |
| HTTP-FLV | `http://127.0.0.1:8080/live/stream1.flv` |
| HTTP-TS  | `http://127.0.0.1:8082/live/stream1.ts` |
| HLS      | `http://127.0.0.1:8083/live/stream1.m3u8` |
| RTSP     | `rtsp://127.0.0.1:5544/live/stream1` |

## Configuration

AeroMiku reads a JSON config file. Every field has a sensible default and can be
omitted.

```json
{
  "rtmp_addr":    "0.0.0.0:1935",
  "httpflv_addr": "0.0.0.0:8080",
  "httpts_addr":  "0.0.0.0:8082",
  "hls_addr":     "0.0.0.0:8083",
  "rtsp_addr":    "0.0.0.0:5544",
  "api_addr":     "0.0.0.0:8084",
  "gop_num":      2
}
```

| Field | Default | Description |
|-------|---------|-------------|
| `rtmp_addr` | `0.0.0.0:1935` | RTMP listen address |
| `httpflv_addr` | `0.0.0.0:8080` | HTTP-FLV listen address |
| `httpts_addr` | `0.0.0.0:8082` | HTTP-TS listen address |
| `hls_addr` | `0.0.0.0:8083` | HLS listen address |
| `rtsp_addr` | `0.0.0.0:5544` | RTSP listen address |
| `api_addr` | `0.0.0.0:8084` | HTTP control API listen address |
| `gop_num` | `2` | Number of GOPs to cache for new subscribers |

### GOP Cache

The `gop_num` setting controls how many Groups of Pictures are buffered. When a
new subscriber connects, the server immediately sends the cached GOPs so the
player can start rendering without waiting for the next keyframe. A value of `2`
is a good balance between startup latency and memory usage.

## Supported Protocols

### RTMP (publish and subscribe)

- **Port:** 1935 (default)
- **URL format:** `rtmp://host:port/{app_name}/{stream_name}`
- **Codecs:** H.264, H.265, AAC, Opus, G.711A/U
- **Features:** Chunked message transport, AMF0 signaling, complex/simple
  handshake

### HTTP-FLV (subscribe only)

- **Port:** 8080 (default)
- **URL format:** `http://host:port/{app_name}/{stream_name}.flv`
- **Description:** Streams an FLV byte stream over a long-lived HTTP connection.
  Low latency, widely supported by web players (flv.js, mpegts.js).

### HTTP-TS (subscribe only)

- **Port:** 8082 (default)
- **URL format:** `http://host:port/{app_name}/{stream_name}.ts`
- **Description:** Streams raw 188-byte MPEG-TS packets over HTTP. Useful for
  pipelines that consume TS directly.

### HLS (subscribe only)

- **Port:** 8083 (default)
- **URL format:** `http://host:port/{app_name}/{stream_name}.m3u8`
- **Description:** Apple HTTP Live Streaming. Generates M3U8 playlists and TS
  fragment files. Higher latency (typically 3-10 s) but near-universal player
  compatibility.
- **Fragment defaults:** 3 s duration, 6 fragments in the playlist, files written
  to `/tmp/aero/hls/`.

### RTSP (publish and subscribe)

- **Port:** 5544 (default)
- **URL format:** `rtsp://host:port/{app_name}/{stream_name}`
- **Transport:** TCP interleaved or UDP (RTP/RTCP)
- **Publish:** ANNOUNCE / RECORD flow
- **Subscribe:** DESCRIBE / SETUP / PLAY flow
- **Codecs:** H.264, H.265, AAC, G.711A/U

### GB28181 (publish only)

- **Description:** Chinese national standard (GB/T 28181) for surveillance
  camera integration. Receives RTP streams containing PS (Program Stream)
  containers and extracts elementary audio/video.

## HTTP Control API

The control API runs on port 8084 by default.

### Query stream status

```
GET /api/stat/group?stream_name=stream1
```

Response:

```json
{
  "error_code": 0,
  "desp": "succ",
  "data": {
    "stream_name": "stream1",
    "app_name": "live",
    "audio_codec": "AAC",
    "video_codec": "H264",
    "video_width": 1920,
    "video_height": 1080,
    "stat_pub": {
      "session_id": "RTMPPUBSUB1",
      "protocol": "RTMP",
      "remote_addr": "192.168.1.5:52301",
      "read_bytes_sum": 1048576,
      "bitrate_kbits": 2500
    },
    "stat_subs": []
  }
}
```

### List all streams

```
GET /api/stat/all_group
```

### Server info

```
GET /api/stat/aero_info
```

### Start a relay pull

Pull a remote RTMP stream into the server:

```
POST /api/ctrl/start_relay_pull
Content-Type: application/json

{
  "url": "rtmp://remote-server/live/source",
  "pull_retry_num": 3
}
```

### Stop a relay pull

```
POST /api/ctrl/stop_relay_pull
Content-Type: application/json

{
  "stream_name": "source"
}
```

### Kick a session

```
POST /api/ctrl/kick_session
Content-Type: application/json

{
  "stream_name": "stream1",
  "session_id": "FLVSUB3"
}
```

### Start an RTP publisher (GB28181)

```
POST /api/ctrl/start_rtp_pub
Content-Type: application/json

{
  "stream_name": "camera01",
  "port": 30000,
  "timeout_ms": 10000,
  "is_tcp": false
}
```

## Authentication

AeroMiku supports simple secret-based authentication via the `aero_secret` URL
query parameter.

Publish with authentication:

```
rtmp://host:1935/live/stream1?aero_secret=my_shared_secret
```

Subscribe with authentication:

```
http://host:8080/live/stream1.flv?aero_secret=my_shared_secret
```

When enabled, every publish and subscribe request must include the correct
`aero_secret` value or it will be rejected.

## Architecture Overview

```
                     +-----------+
                     |  Publisher |
                     +-----+-----+
                           |
                      RTMP / RTSP / GB28181
                           |
                   +-------v--------+
                   |   AeroMiku     |
                   |                |
                   |  +----------+  |      +------------+
                   |  | Remuxer  |-------->| HTTP-FLV   |---> Subscriber
                   |  |          |  |      +------------+
                   |  | GOP Cache|  |      +------------+
                   |  |          |-------->| HTTP-TS    |---> Subscriber
                   |  +----------+  |      +------------+
                   |       |        |      +------------+
                   |       +-------------->| HLS        |---> Subscriber
                   |       |        |      +------------+
                   |       +-------------->| RTSP       |---> Subscriber
                   |       |        |      +------------+
                   |       +-------------->| RTMP       |---> Subscriber
                   |                |      +------------+
                   +-------+--------+
                           |
                    HTTP Control API
```

**Data flow:**

1. A publisher connects via RTMP, RTSP, or GB28181 and sends audio/video.
2. The server parses the protocol framing and extracts RTMP messages or AvPackets.
3. The remuxer converts between formats as needed (RTMP <-> AvPacket).
4. The GOP cache stores recent keyframes for fast subscriber startup.
5. Subscribers connect via any supported output protocol and receive the stream.

## Crate Map

| Crate | Purpose |
|-------|---------|
| `aeromiku-bin` | Server binary, CLI, config loading, main event loop |
| `aeromiku-core` | Shared types: AvPacket, RtmpMsg, error types, traits |
| `aeromiku-runtime` | Tokio runtime adapters (spawn, timer, clock, channels) |
| `aeromiku-codecs` | AAC, H.264 (AVC), H.265 (HEVC) parsing |
| `aeromiku-rtmp` | RTMP handshake, chunk reader, message writer, AMF0 |
| `aeromiku-http-flv` | HTTP-FLV subscriber session and FLV container |
| `aeromiku-http-ts` | HTTP-TS subscriber session |
| `aeromiku-hls` | HLS muxer, M3U8 playlist, TS fragment management |
| `aeromiku-rtsp` | RTSP publish/subscribe sessions, SDP integration |
| `aeromiku-rtp-rtcp` | RTP/RTCP packet parsing, RTP unpacker |
| `aeromiku-sdp` | SDP (Session Description Protocol) parser |
| `aeromiku-mpegts` | MPEG-TS muxer/demuxer, PAT/PMT/PES |
| `aeromiku-remux` | Format conversion, GOP cache, dummy audio filter |
| `aeromiku-gb28181` | GB/T 28181 surveillance protocol, PS unpacker |
| `aeromiku-control` | HTTP API, event notifications, authentication |

## Codec Support

### Video

| Codec | RTMP | RTSP | HTTP-FLV | HTTP-TS | HLS |
|-------|------|------|----------|---------|-----|
| H.264 (AVC) | Yes | Yes | Yes | Yes | Yes |
| H.265 (HEVC) | Yes | Yes | Yes | Yes | Yes |

### Audio

| Codec | RTMP | RTSP | HTTP-FLV | HTTP-TS | HLS |
|-------|------|------|----------|---------|-----|
| AAC | Yes | Yes | Yes | Yes | Yes |
| Opus | Yes | - | Yes | - | - |
| G.711A (PCMA) | Yes | Yes | Yes | - | - |
| G.711U (PCMU) | Yes | Yes | Yes | - | - |
