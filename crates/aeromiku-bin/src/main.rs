// Copyright 2024, aeromiku contributors. All rights reserved.

//
// Use of this source code is governed by a MIT-style license
// that can be found in the License file.

//! AeroMiku server entry point.
//!
//! This binary wires together the protocol crates, runtime adapters, and
//! control plane, then runs the main event loop.

use std::env;
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::signal;
use tracing::{error, info, warn};

use aeromiku_control::api::ApiHandler;
use aeromiku_control::routing::RouteRegistry;
use aeromiku_core::model::AeroInfo;
use aeromiku_rtmp::chunk_reader::ChunkReader;
use aeromiku_rtmp::handshake::HandshakeServer;

mod config;
mod group_registry;

use config::ServerConfig;
use group_registry::InMemoryGroupRegistry;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        error!("{e}");
        std::process::exit(1);
    }
}

async fn run() -> io::Result<()> {
    // Parse CLI flags
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "-v" || a == "--version") {
        println!("aeromiku v{VERSION}");
        return Ok(());
    }

    let config_path = args
        .windows(2)
        .find(|w| w[0] == "-c" || w[0] == "--config")
        .map(|w| w[1].clone());

    // Init logging
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    // Load config
    let config = match config_path {
        Some(path) => match ServerConfig::load(&path) {
            Ok(c) => c,
            Err(e) => {
                return Err(io::Error::new(
                    e.kind(),
                    format!("failed to load config {path}: {e}"),
                ));
            }
        },
        None => ServerConfig::default(),
    };

    // Build API routing & handler
    let route_registry = RouteRegistry::build(&config.api_routing);
    let groups = Arc::new(InMemoryGroupRegistry::new());
    let aero_info = Arc::new(AeroInfo {
        server_id: "aeromiku-1".to_owned(),
        bin_info: format!("aeromiku v{VERSION}"),
        aero_version: VERSION.to_owned(),
        api_version: "v1".to_owned(),
        notify_version: "v1".to_owned(),
        start_time: String::new(),
    });
    let _api_handler = ApiHandler::new(route_registry, groups, aero_info);

    info!(
        "aeromiku v{VERSION} starting, rtmp={}, httpflv={}, httpts={}",
        config.rtmp_addr, config.httpflv_addr, config.httpts_addr
    );

    // Start RTMP listener
    let rtmp_addr = parse_socket_addr("rtmp_addr", &config.rtmp_addr)?;
    let rtmp_listener = TcpListener::bind(rtmp_addr).await.map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("failed to bind RTMP listener at {rtmp_addr}: {e}"),
        )
    })?;
    info!("RTMP listening on {rtmp_addr}");

    // Main loop
    let shutdown = signal::ctrl_c();
    tokio::pin!(shutdown);

    loop {
        tokio::select! {
            result = rtmp_listener.accept() => {
                match result {
                    Ok((stream, peer)) => {
                        info!("RTMP connection from {peer}");
                        tokio::spawn(async move {
                            if let Err(e) = handle_rtmp_connection(stream).await {
                                warn!("RTMP session {peer} ended: {e}");
                            }
                        });
                    }
                    Err(e) => {
                        error!("RTMP accept error: {e}");
                    }
                }
            }
            _ = &mut shutdown => {
                info!("shutdown signal received, exiting");
                break;
            }
        }
    }

    Ok(())
}

fn parse_socket_addr(name: &str, value: &str) -> io::Result<SocketAddr> {
    value.parse().map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid {name} '{value}': {e}"),
        )
    })
}

/// Handle a single RTMP connection: handshake, chunk parsing loop.
async fn handle_rtmp_connection(mut stream: tokio::net::TcpStream) -> std::io::Result<()> {
    let (mut reader, mut writer) = stream.split();

    // RTMP handshake
    let mut hs = HandshakeServer::new();
    hs.read_c0c1(&mut reader).await?;
    hs.write_s0s1s2(&mut writer).await?;
    hs.read_c2(&mut reader).await?;
    info!("RTMP handshake complete");

    // Chunk parsing loop
    let mut chunk_reader = ChunkReader::new();
    loop {
        let msg = match chunk_reader.read_msg(&mut reader).await {
            Ok(Some(msg)) => msg,
            Ok(None) => continue,
            Err(e) => {
                return Err(e);
            }
        };

        // For now, log and discard. Full session management is Phase 2.
        tracing::trace!(
            type_id = msg.header.msg_type_id,
            len = msg.payload.len(),
            "RTMP message"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::parse_socket_addr;

    #[test]
    fn parse_socket_addr_accepts_valid_addr() {
        let addr = parse_socket_addr("rtmp_addr", "127.0.0.1:1935").unwrap();
        assert_eq!(addr.port(), 1935);
    }

    #[test]
    fn parse_socket_addr_reports_field_and_value() {
        let err = parse_socket_addr("rtmp_addr", "not-an-address").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("rtmp_addr"));
        assert!(msg.contains("not-an-address"));
    }
}
