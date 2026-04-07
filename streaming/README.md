# synthetic_data_streaming

WebSocket + REST streaming server for the syngen synthetic data generator.

## Overview

This crate provides a real-time streaming server built on Axum. Clients connect via WebSocket to receive generated synthetic data as JSON messages. The server also exposes REST endpoints for health checks and metrics. Session management, rate limiting, and CORS are built in.

## Key Types

| Type | Description |
|------|-------------|
| `ServerConfig` | Configuration for host, port, max sessions, rate limit, and CORS origins |
| `SessionManager` | Tracks active WebSocket sessions and enforces the max-sessions limit |
| `RateLimiter` | Token-bucket rate limiter controlling rows-per-second delivery |
| `WebSocketSink` | Implements `StreamingSinkPort` for WebSocket delivery |
| `AppState` | Shared server state holding the session manager, config, and cancellation token |

## REST Endpoints

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/health` | Health check returning server status |
| `GET` | `/metrics` | Generation and session metrics |
| `GET` | `/ws` | WebSocket upgrade endpoint for streaming |

## Architecture

`streaming` depends only on `core` and `infrastructure`. It implements `StreamingSinkPort` from core via `WebSocketSink`. The CLI's `serve` subcommand constructs a `ServerConfig` and starts the Axum server defined here.

## Usage

```bash
syngen serve \
  --config examples/configs/getting-started/basic-users.yaml \
  --host 0.0.0.0 --port 8080 \
  --max-sessions 10 --rate-limit 1000
```

Connect with any WebSocket client to `ws://localhost:8080/ws` to receive streaming rows.
