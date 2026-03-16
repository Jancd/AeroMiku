# AeroMiku Usage Examples

Practical examples showing how to use AeroMiku for common live streaming
scenarios.

## 1. Basic RTMP Ingest and Playback

Publish a local file as a live stream and play it back with different protocols.

### Start the server

```bash
cargo run --release
```

### Publish with FFmpeg

```bash
# Re-stream a local MP4 file (H.264 + AAC)
ffmpeg -re -i video.mp4 \
  -c:v libx264 -preset veryfast -tune zerolatency \
  -c:a aac -ar 44100 -b:a 128k \
  -f flv rtmp://127.0.0.1:1935/live/demo
```

### Play with different tools

```bash
# RTMP playback
ffplay rtmp://127.0.0.1:1935/live/demo

# HTTP-FLV playback
ffplay http://127.0.0.1:8080/live/demo.flv

# HTTP-TS playback
ffplay http://127.0.0.1:8082/live/demo.ts

# HLS playback
ffplay http://127.0.0.1:8083/live/demo.m3u8

# RTSP playback
ffplay rtsp://127.0.0.1:5544/live/demo
```

## 2. Screen Capture Live Streaming

Capture your screen and stream it in real time.

### macOS

```bash
ffmpeg -f avfoundation -framerate 30 -i "1:0" \
  -c:v libx264 -preset ultrafast -tune zerolatency \
  -c:a aac -b:a 128k \
  -f flv rtmp://127.0.0.1:1935/live/screen
```

### Linux (X11)

```bash
ffmpeg -f x11grab -framerate 30 -video_size 1920x1080 -i :0.0 \
  -f pulse -i default \
  -c:v libx264 -preset ultrafast -tune zerolatency \
  -c:a aac -b:a 128k \
  -f flv rtmp://127.0.0.1:1935/live/screen
```

### Watch

```bash
ffplay http://127.0.0.1:8080/live/screen.flv
```

## 3. Webcam Live Streaming

### macOS

```bash
ffmpeg -f avfoundation -framerate 30 -video_size 1280x720 -i "0:0" \
  -c:v libx264 -preset ultrafast -tune zerolatency \
  -c:a aac -b:a 128k \
  -f flv rtmp://127.0.0.1:1935/live/cam
```

### Linux (V4L2)

```bash
ffmpeg -f v4l2 -framerate 30 -video_size 1280x720 -i /dev/video0 \
  -f alsa -i default \
  -c:v libx264 -preset ultrafast -tune zerolatency \
  -c:a aac -b:a 128k \
  -f flv rtmp://127.0.0.1:1935/live/cam
```

## 4. H.265 (HEVC) Streaming

H.265 provides better compression for the same quality.

```bash
# Publish H.265 stream
ffmpeg -re -i video.mp4 \
  -c:v libx265 -preset ultrafast -tune zerolatency \
  -c:a aac -b:a 128k \
  -f flv rtmp://127.0.0.1:1935/live/hevc_demo

# Play via HTTP-FLV
ffplay http://127.0.0.1:8080/live/hevc_demo.flv
```

## 5. Audio-Only Stream (G.711)

Stream G.711 audio, commonly used in telephony and surveillance.

```bash
ffmpeg -re -i audio.wav \
  -c:a pcm_alaw -ar 8000 -ac 1 \
  -f flv rtmp://127.0.0.1:1935/live/audio_only
```

## 6. Multiple Streams

AeroMiku supports unlimited concurrent streams. Each `app_name/stream_name`
pair is independent.

```bash
# Stream 1
ffmpeg -re -i video1.mp4 -c copy -f flv rtmp://127.0.0.1:1935/live/stream1 &

# Stream 2
ffmpeg -re -i video2.mp4 -c copy -f flv rtmp://127.0.0.1:1935/live/stream2 &

# Stream 3 (different app)
ffmpeg -re -i video3.mp4 -c copy -f flv rtmp://127.0.0.1:1935/sports/match1 &
```

## 7. Custom Configuration

### Minimal config (only change RTMP port)

```json
{
  "rtmp_addr": "0.0.0.0:19350"
}
```

All other fields use defaults.

### Production config

```json
{
  "rtmp_addr":    "0.0.0.0:1935",
  "httpflv_addr": "0.0.0.0:8080",
  "httpts_addr":  "0.0.0.0:8082",
  "hls_addr":     "0.0.0.0:8083",
  "rtsp_addr":    "0.0.0.0:5544",
  "api_addr":     "127.0.0.1:8084",
  "gop_num":      2
}
```

Note: binding `api_addr` to `127.0.0.1` restricts the control API to local
access only.

### Run with config

```bash
./target/release/aeromiku -c /etc/aeromiku/config.json
```

## 8. HTTP API Usage

### List all active channels (v1)

```bash
curl -s http://127.0.0.1:8084/v1/channels | jq .
```

### Get a specific channel

```bash
curl -s http://127.0.0.1:8084/v1/channels/live%2Fdemo | jq .
```

### Get server info

```bash
curl -s http://127.0.0.1:8084/v1/serverInfo | jq .
```

### Create a relay pull event

```bash
curl -X POST http://127.0.0.1:8084/v1/channels/live%2Fsource/events \
  -H 'Content-Type: application/json' \
  -d '{
    "eventType": "RELAY_PULL",
    "config": {
      "relayPull": {
        "url": "rtmp://remote-server/live/source",
        "pullRetryNum": 3
      }
    }
  }'
```

### Delete a relay pull event

```bash
curl -X DELETE http://127.0.0.1:8084/v1/channels/live%2Fsource/events/evt-1
```

### Kick a subscriber session

```bash
curl -X DELETE http://127.0.0.1:8084/v1/channels/live%2Fdemo/sessions/FLVSUB3
```

### Create an RTP publisher event (GB28181)

```bash
curl -X POST http://127.0.0.1:8084/v1/channels/live%2Fcamera01/events \
  -H 'Content-Type: application/json' \
  -d '{
    "eventType": "RTP_PUBLISHER",
    "config": {
      "rtpPublisher": {
        "port": 30000,
        "timeoutMs": 10000,
        "isTcp": false
      }
    }
  }'
```

## 9. Web Player Integration

### HTML5 player with flv.js

```html
<!DOCTYPE html>
<html>
<head>
  <title>AeroMiku Player</title>
  <script src="https://cdn.jsdelivr.net/npm/flv.js@latest/dist/flv.min.js"></script>
</head>
<body>
  <video id="player" controls autoplay muted style="width:800px"></video>
  <script>
    if (flvjs.isSupported()) {
      const player = flvjs.createPlayer({
        type: 'flv',
        url: 'http://127.0.0.1:8080/live/demo.flv'
      });
      player.attachMediaElement(document.getElementById('player'));
      player.load();
      player.play();
    }
  </script>
</body>
</html>
```

### HTML5 player with mpegts.js (lower latency)

```html
<!DOCTYPE html>
<html>
<head>
  <title>AeroMiku Player</title>
  <script src="https://cdn.jsdelivr.net/npm/mpegts.js@latest/dist/mpegts.js"></script>
</head>
<body>
  <video id="player" controls autoplay muted style="width:800px"></video>
  <script>
    if (mpegts.isSupported()) {
      const player = mpegts.createPlayer({
        type: 'flv',
        url: 'http://127.0.0.1:8080/live/demo.flv'
      });
      player.attachMediaElement(document.getElementById('player'));
      player.load();
      player.play();
    }
  </script>
</body>
</html>
```

### HLS player with hls.js

```html
<!DOCTYPE html>
<html>
<head>
  <title>AeroMiku HLS Player</title>
  <script src="https://cdn.jsdelivr.net/npm/hls.js@latest"></script>
</head>
<body>
  <video id="player" controls autoplay muted style="width:800px"></video>
  <script>
    const video = document.getElementById('player');
    if (Hls.isSupported()) {
      const hls = new Hls();
      hls.loadSource('http://127.0.0.1:8083/live/demo.m3u8');
      hls.attachMedia(video);
      hls.on(Hls.Events.MANIFEST_PARSED, () => video.play());
    } else if (video.canPlayType('application/vnd.apple.mpegurl')) {
      // Safari native HLS
      video.src = 'http://127.0.0.1:8083/live/demo.m3u8';
      video.play();
    }
  </script>
</body>
</html>
```

## 10. Using Individual Crates as Libraries

AeroMiku's crates can be used independently in your own Rust projects.

### Parse AAC AudioSpecificConfig

```rust
use aeromiku_codecs::aac::AscContext;

fn main() {
    // AAC-LC, 44100 Hz, stereo
    let raw = [0x12u8, 0x10];
    let asc = AscContext::parse(&raw).unwrap();

    println!("Object type: {}", asc.audio_object_type);   // 2 (AAC-LC)
    println!("Sample rate: {} Hz", asc.sampling_frequency().unwrap()); // 44100
    println!("Channels: {}", asc.channel_configuration);   // 2 (stereo)

    // Generate an ADTS header for a 512-byte AAC frame
    let header = asc.pack_adts_header(512);
    println!("ADTS header: {:02X?}", header);
}
```

### Convert AVCC NALUs to Annex B

```rust
use aeromiku_codecs::h2645;

fn main() {
    // Two NALUs in AVCC format (4-byte length prefix)
    let avcc = vec![
        0x00, 0x00, 0x00, 0x02, 0x67, 0x42,  // NALU 1: SPS
        0x00, 0x00, 0x00, 0x02, 0x68, 0xCE,  // NALU 2: PPS
    ];

    let annexb = h2645::avcc_to_annexb(&avcc).unwrap();
    // Result: 00 00 00 01 67 42 00 00 00 01 68 CE
    println!("Annex B: {:02X?}", annexb);
}
```

### Iterate RTP packets

```rust
use aeromiku_rtp_rtcp::rtp::{parse_rtp_header, RtpPacket};

fn handle_rtp_data(data: &[u8]) {
    let header = parse_rtp_header(data).unwrap();
    println!(
        "seq={} ts={} pt={} ssrc={}",
        header.seq, header.timestamp, header.payload_type, header.ssrc
    );
}
```

### Pack MPEG-TS frames

```rust
use aeromiku_mpegts::muxer::{TsFrame, TsMuxer};

fn mux_video_frame(payload: &[u8], pts_ms: u64) {
    let mut muxer = TsMuxer::new();
    let frame = TsFrame {
        pts: pts_ms * 90,  // Convert ms to 90kHz clock
        dts: pts_ms * 90,
        is_video: true,
        is_key_frame: true,
        pid: 0x100,
        payload: payload.to_vec().into(),
    };

    let ts_packets = muxer.pack(&frame);
    // ts_packets contains 188-byte aligned TS packets
    println!("Packed into {} TS packets", ts_packets.len() / 188);
}
```

### Parse SDP

```rust
use aeromiku_sdp::sdp::SdpContext;

fn parse_rtsp_sdp(sdp_text: &str) {
    let ctx = SdpContext::parse(sdp_text).unwrap();
    for media in &ctx.media_descs {
        println!(
            "Media: {} codec={}",
            media.media_type,
            media.encoding_name
        );
    }
}
```

## 11. Stream Recording with FFmpeg

Record a live stream from AeroMiku to a local file:

```bash
# Record to MP4
ffmpeg -i rtmp://127.0.0.1:1935/live/demo -c copy output.mp4

# Record HTTP-FLV to FLV file
ffmpeg -i http://127.0.0.1:8080/live/demo.flv -c copy output.flv

# Record to TS file
ffmpeg -i http://127.0.0.1:8082/live/demo.ts -c copy output.ts
```

## 12. Relay Between Servers

Use the v1 API to pull streams from a remote AeroMiku (or any RTMP server)
and redistribute locally:

```bash
# Pull from a remote server (v1 API)
curl -X POST http://127.0.0.1:8084/v1/channels/live%2Fsource/events \
  -H 'Content-Type: application/json' \
  -d '{
    "eventType": "RELAY_PULL",
    "config": {
      "relayPull": {
        "url": "rtmp://remote-host:1935/live/source"
      }
    }
  }'

# The stream is now available locally:
ffplay http://127.0.0.1:8080/live/source.flv
```

## 13. Monitoring Script

A simple shell script to periodically check stream status using the v1 API:

```bash
#!/bin/bash
API="http://127.0.0.1:8084"

while true; do
  echo "=== $(date) ==="
  curl -s "$API/v1/channels" | jq -r '
    .items[]? |
    "\(.appName)/\(.streamName) " +
    "video=\(.videoCodec // "n/a") audio=\(.audioCodec // "n/a") " +
    "state=\(.state)"
  '
  echo
  sleep 5
done
```

## 14. Vision AI API Usage (Preview)

All Vision AI endpoints currently return `501 UNIMPLEMENTED`. These examples
show the expected request format for when the feature is implemented.

### List streams

```bash
curl -s http://127.0.0.1:8084/v1/visionai/streams | jq .
```

### Create a stream

```bash
curl -X POST http://127.0.0.1:8084/v1/visionai/streams \
  -H 'Content-Type: application/json' \
  -d '{"displayName": "Camera Feed 1", "labels": {"location": "entrance"}}'
```

### Create an analysis

```bash
curl -X POST http://127.0.0.1:8084/v1/visionai/analyses \
  -H 'Content-Type: application/json' \
  -d '{"displayName": "Person Detection Pipeline"}'
```

### Create a process (run an analysis)

```bash
curl -X POST http://127.0.0.1:8084/v1/visionai/processes \
  -H 'Content-Type: application/json' \
  -d '{
    "displayName": "Run Person Detection",
    "analysis": "visionai/analyses/person-detection"
  }'
```
