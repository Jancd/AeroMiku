# AeroMiku User Guide

AeroMiku is a high-performance live streaming media server written in Rust. It
supports RTMP ingest, multi-protocol output (HTTP-FLV, HTTP-TS, HLS, RTSP), and
a REST control API. It is built as a Cargo workspace of focused, reusable
crates.

## Table of Contents

- [Quick Start](#quick-start)
- [Configuration](#configuration)
- [Supported Protocols](#supported-protocols)
- [API v1 (Resource-Oriented)](#api-v1-resource-oriented)
- [Vision AI API (Preview)](#vision-ai-api-preview)
- [Configurable API Routing](#configurable-api-routing)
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
  "gop_num":      2,
  "api_routing": {
    "overrides": {}
  }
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
| `api_routing.overrides` | `{}` | Map of logical route name to custom path (see [Configurable API Routing](#configurable-api-routing)) |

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

## API v1 (Resource-Oriented)

The new API follows Google Cloud API design conventions. It runs on port 8084
by default. All responses use **camelCase** JSON. Errors follow the standard
`{ "error": { "code", "message", "status" } }` envelope.

### Resource hierarchy

```
/v1/channels/{channelId}
  /inputs/{inputId}
  /sessions/{sessionId}
  /events/{eventId}
/v1/serverInfo
```

### Channels

Channels map to stream groups (identified by `app_name/stream_name`).

| Method | Path | Description |
|--------|------|-------------|
| GET | `/v1/channels` | List all channels |
| GET | `/v1/channels/{channelId}` | Get a single channel |
| POST | `/v1/channels` | Create a channel |
| PATCH | `/v1/channels/{channelId}` | Update a channel |
| DELETE | `/v1/channels/{channelId}` | Delete a channel |

#### List channels

```
GET /v1/channels?pageSize=20&pageToken=&filter=&orderBy=
```

Response:

```json
{
  "items": [
    {
      "name": "channels/live/stream1",
      "appName": "live",
      "streamName": "stream1",
      "state": "STREAMING",
      "audioCodec": "AAC",
      "videoCodec": "H264",
      "resolution": "1920x1080"
    }
  ],
  "nextPageToken": null,
  "totalSize": 1
}
```

#### Get a channel

```
GET /v1/channels/live%2Fstream1
```

### Server info

```
GET /v1/serverInfo
```

Response:

```json
{
  "serverId": "aeromiku-01",
  "binaryInfo": "aeromiku v0.1.0",
  "version": "0.1.0",
  "apiVersion": "v1",
  "notifyVersion": "v1",
  "startTime": "2024-01-15T10:00:00Z",
  "uptimeSeconds": 3600
}
```

### Inputs (publisher sessions on a channel)

| Method | Path | Description |
|--------|------|-------------|
| GET | `/v1/channels/{channelId}/inputs` | List inputs |
| GET | `/v1/channels/{channelId}/inputs/{inputId}` | Get an input |

### Sessions (subscriber/publisher sessions on a channel)

| Method | Path | Description |
|--------|------|-------------|
| GET | `/v1/channels/{channelId}/sessions` | List sessions |
| GET | `/v1/channels/{channelId}/sessions/{sessionId}` | Get a session |
| DELETE | `/v1/channels/{channelId}/sessions/{sessionId}` | Kick a session |

### Events (relay pull, RTP publisher)

| Method | Path | Description |
|--------|------|-------------|
| GET | `/v1/channels/{channelId}/events` | List events |
| GET | `/v1/channels/{channelId}/events/{eventId}` | Get an event |
| POST | `/v1/channels/{channelId}/events` | Create an event |
| DELETE | `/v1/channels/{channelId}/events/{eventId}` | Delete an event |

#### Create a relay pull event

```
POST /v1/channels/live%2Fsource/events
Content-Type: application/json

{
  "eventType": "RELAY_PULL",
  "config": {
    "relayPull": {
      "url": "rtmp://remote-server/live/source",
      "pullRetryNum": 3
    }
  }
}
```

#### Create an RTP publisher event

```
POST /v1/channels/live%2Fcamera01/events
Content-Type: application/json

{
  "eventType": "RTP_PUBLISHER",
  "config": {
    "rtpPublisher": {
      "port": 30000,
      "timeoutMs": 10000,
      "isTcp": false
    }
  }
}
```

### Error responses

All errors follow this format:

```json
{
  "error": {
    "code": 404,
    "message": "channel not found: live/stream1",
    "status": "NOT_FOUND",
    "details": []
  }
}
```

| Status | Code | Meaning |
|--------|------|---------|
| `INVALID_ARGUMENT` | 400 | Bad request parameters |
| `PERMISSION_DENIED` | 403 | Authentication failure |
| `NOT_FOUND` | 404 | Resource does not exist |
| `ALREADY_EXISTS` | 409 | Duplicate resource |
| `INTERNAL` | 500 | Server-side error |
| `UNIMPLEMENTED` | 501 | Endpoint not yet implemented |

## Vision AI API (Preview)

The Vision AI API provides stub endpoints for video analytics, modelled after
Google Vertex AI Vision. All handlers currently return `501 UNIMPLEMENTED`.

### Resource hierarchy

```
/v1/visionai/streams/{streamId}
  /events/{eventId}
  /series
/v1/visionai/analyses/{analysisId}
/v1/visionai/operators/{operatorId}
/v1/visionai/processes/{processId}
```

| Resource | List | Get | Create | Update | Delete |
|----------|------|-----|--------|--------|--------|
| Streams | GET `/v1/visionai/streams` | GET `.../streams/{id}` | POST `.../streams` | PATCH `.../streams/{id}` | DELETE `.../streams/{id}` |
| Events | GET `.../streams/{id}/events` | GET `.../events/{id}` | POST `.../events` | - | DELETE `.../events/{id}` |
| Series | GET `.../streams/{id}/series` | - | - | - | - |
| Analyses | GET `/v1/visionai/analyses` | GET `.../analyses/{id}` | POST `.../analyses` | PATCH `.../analyses/{id}` | DELETE `.../analyses/{id}` |
| Operators | GET `/v1/visionai/operators` | GET `.../operators/{id}` | POST `.../operators` | - | DELETE `.../operators/{id}` |
| Processes | GET `/v1/visionai/processes` | GET `.../processes/{id}` | POST `.../processes` | - | DELETE `.../processes/{id}` |

## Configurable API Routing

API routes can be customized via the `api_routing` config section. Each route
has a logical name (e.g. `livestream.channels.list`) and a default path. You
can override any path:

```json
{
  "api_routing": {
    "overrides": {
      "livestream.channels.list": "/api/v2/streams",
      "livestream.channels.get": "/api/v2/streams/{channelId}"
    }
  }
}
```

### Full route table

| Logical name | Method | Default path |
|--------------|--------|--------------|
| `livestream.channels.list` | GET | `/v1/channels` |
| `livestream.channels.get` | GET | `/v1/channels/{channelId}` |
| `livestream.channels.create` | POST | `/v1/channels` |
| `livestream.channels.update` | PATCH | `/v1/channels/{channelId}` |
| `livestream.channels.delete` | DELETE | `/v1/channels/{channelId}` |
| `livestream.server_info.get` | GET | `/v1/serverInfo` |
| `livestream.inputs.list` | GET | `/v1/channels/{channelId}/inputs` |
| `livestream.inputs.get` | GET | `/v1/channels/{channelId}/inputs/{inputId}` |
| `livestream.sessions.list` | GET | `/v1/channels/{channelId}/sessions` |
| `livestream.sessions.get` | GET | `/v1/channels/{channelId}/sessions/{sessionId}` |
| `livestream.sessions.delete` | DELETE | `/v1/channels/{channelId}/sessions/{sessionId}` |
| `livestream.events.list` | GET | `/v1/channels/{channelId}/events` |
| `livestream.events.get` | GET | `/v1/channels/{channelId}/events/{eventId}` |
| `livestream.events.create` | POST | `/v1/channels/{channelId}/events` |
| `livestream.events.delete` | DELETE | `/v1/channels/{channelId}/events/{eventId}` |
| `visionai.streams.*` | various | `/v1/visionai/streams/...` |
| `visionai.events.*` | various | `/v1/visionai/streams/{streamId}/events/...` |
| `visionai.series.list` | GET | `/v1/visionai/streams/{streamId}/series` |
| `visionai.analyses.*` | various | `/v1/visionai/analyses/...` |
| `visionai.operators.*` | various | `/v1/visionai/operators/...` |
| `visionai.processes.*` | various | `/v1/visionai/processes/...` |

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
