# syngen (CLI)

Binary crate producing the `syngen` command-line tool.

## Overview

This crate is the main entry point for the synthetic data generator. It uses `clap` for argument parsing and dispatches to subcommand handlers that delegate to `ServiceContainer` in the application layer. All heavy lifting happens in the library crates; this crate handles argument parsing, output formatting, and process exit codes.

## Subcommands

| Command | Description |
|---------|-------------|
| `generate` | Generate synthetic data from a YAML config, export to JSON/CSV/Parquet/Avro |
| `validate` | Validate a YAML config file and report errors (with optional `--verbose`) |
| `schema` | Generate JSON Schema from a YAML config |
| `init` | Scaffold a new YAML config from a built-in template (`e-commerce`, `iot`, `financial`) |
| `serve` | Start the WebSocket + REST streaming server |
| `stream` | Stream generated data to a Kafka topic |

## Key Types

| Type | Description |
|------|-------------|
| `Cli` | Top-level clap parser with subcommand dispatch |
| `GenerateCommand` | Args for `syngen generate` (config, output, row-count, seed, format) |
| `ValidateCommand` | Args for `syngen validate` (config, verbose) |
| `SchemaCommand` | Args for `syngen schema` (config, output) |
| `InitCommand` | Args for `syngen init` (template, output) |
| `ServeCommand` | Args for `syngen serve` (config, host, port, max-sessions, rate-limit) |
| `StreamCommand` | Args for `syngen stream` (config, bootstrap-servers, topic, batch-size) |

## Architecture

`cli` depends on `application`, `core`, `infrastructure`, `streaming`, and `kafka`. It is the outermost layer in the Clean Architecture dependency graph. No other crate depends on it.

## Usage

```bash
# Install from workspace root
cargo install --path cli

# Run directly
cargo run -p syngen -- generate --config examples/configs/getting-started/basic-users.yaml --output /tmp/out
```
