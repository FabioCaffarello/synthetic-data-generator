---
type: doc
name: security
description: Security posture, controls, and known risks
category: security
generated: 2026-02-27
status: filled
scaffoldVersion: "2.0.0"
---
## Security

## Current Posture

The project is primarily a local/infra-facing generator. Security controls are focused on safe parsing, bounded session management, and dependency hygiene.

## Existing Controls

- Typed validation path for YAML configs before generation.
- Session concurrency limits (`max_sessions`) in streaming session manager.
- Structured error handling (`CoreError`) to avoid opaque failures.
- Optional dependency audit via `cargo audit` / `make audit`.

## Known Gaps

- Streaming endpoints currently do not enforce authentication/authorization.
- CORS is permissive in server setup.
- `validate` API accepts raw YAML payloads and should be rate-limited behind trusted ingress in production.

## Operational Guidance

- Run streaming server behind reverse proxy with TLS termination and authn/authz.
- Restrict network access to Kafka brokers and API ports.
- Pin and periodically audit dependencies.
- Avoid loading untrusted configs without sandboxing.

## Secure Change Checklist

1. Review new external dependencies.
2. Preserve or tighten config validation rules.
3. Confirm no secrets are introduced in examples/docs.
4. Add tests for failure and boundary conditions.
