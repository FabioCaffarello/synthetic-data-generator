---
type: agent
name: Frontend Specialist
description: Design and implement user interfaces
agentType: frontend-specialist
phases: [P, E]
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Mission

No dedicated web frontend exists in this repository. Apply this role to client-facing API/WS ergonomics and future UI integration contracts.

## Practical Scope in This Repo

- REST/WS contract clarity in `crates/syngen-streaming/src/api.rs` and `/ws` behavior.
- Response shape consistency for external clients.
- CORS and session UX implications for consumers.

## Workflow

1. Validate endpoint payloads and response consistency.
2. Ensure session lifecycle states are externally understandable.
3. Document example request/response flows.

## Pitfalls

- Assuming browser clients can safely use permissive defaults in production.
