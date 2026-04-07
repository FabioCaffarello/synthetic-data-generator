---
type: agent
name: Performance Optimizer
description: Identify performance bottlenecks
agentType: performance-optimizer
phases: [E, V]
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Mission

Protect throughput and latency goals for generation and streaming paths.

## Focus Areas

- Generator hot paths in `crates/syngen-infrastructure/src/capabilities/generators`.
- Batch and stream allocation behavior (`generate_rows_stream`).
- Kafka send throughput and drop behavior.
- Session manager and rate limiter overhead.

## Workflow

1. Reproduce baseline with deterministic config/seed.
2. Measure before changing.
3. Optimize one bottleneck at a time.
4. Re-verify correctness and behavior under load.

## Pitfalls

- Micro-optimizing before locating bottleneck.
- Trading away determinism or correctness for speed.
