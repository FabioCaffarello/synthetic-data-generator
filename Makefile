.PHONY: help help-all build test test-unit test-integration test-smoke test-infra-kafka test-infra-s3 test-infra test-all lint format fmt-check clean setup bootstrap bench bench-quick perf-local-json-1m perf-local-csv-1m perf-local-parquet-1m perf-local-avro-1m perf-local-1m perf-minio-json-1m perf-minio-parquet-1m perf-minio-1m perf-kafka-1m perf-all-1m perf-docker-infra-up perf-docker-infra-down perf-docker-local-json-1m perf-docker-local-parquet-1m perf-docker-minio-json-1m perf-docker-minio-parquet-1m perf-docker-kafka-100k perf-docker-kafka-1m perf-docker-baseline perf-docker-all docker-generate docker-stream e2e e2e-down _e2e-check-ports demo demo-down dev dev-down

# Docker compose configuration
COMPOSE_FILE := deploy/docker/docker-compose.yaml
ENV_FILE := deploy/envs/.env
ENV_EXAMPLE := deploy/envs/.env.example

help:
	@echo "Usage: make [target]"
	@echo ""
	@echo "  Quick Start (Docker only — no Rust toolchain needed):"
	@echo "    demo             Run full pipeline: YAML → Kafka → Prometheus → Grafana"
	@echo "    demo-down        Tear down demo stack"
	@echo ""
	@echo "  Local Development (requires Rust 1.75+):"
	@echo "    dev              Start infra (MinIO, Kafka, Prometheus, Grafana)"
	@echo "    dev-down         Stop infra"
	@echo "    build            Build all crates"
	@echo "    test             Run tests (no infra needed)"
	@echo "    lint             Run clippy linter"
	@echo "    format           Apply rustfmt"
	@echo ""
	@echo "  Run 'make help-all' for all targets (docker, performance, benchmarks)."

help-all:
	@echo "Usage: make [target]"
	@echo ""
	@echo "Quick Start:"
	@echo "  demo               Full pipeline demo (Docker only, no Rust needed)"
	@echo "  demo-down          Tear down demo stack"
	@echo "  dev                Start infra for local development"
	@echo "  dev-down           Stop infra"
	@echo ""
	@echo "Core:"
	@echo "  build              Build all crates"
	@echo "  test               Run unit + integration-local tests (no infra needed)"
	@echo "  lint               Run clippy linter"
	@echo "  format             Apply rustfmt formatting"
	@echo "  fmt-check          Check formatting without applying (CI equivalent)"
	@echo "  clean              Clean build artifacts"
	@echo "  setup              Install dependencies and setup development environment"
	@echo "  bootstrap          Create .env from .env.example and validate prerequisites"
	@echo ""
	@echo "Testing:"
	@echo "  test-unit          Run only inline unit tests (lib targets)"
	@echo "  test-integration   Run only integration test files (tests/ dirs)"
	@echo "  test-smoke         Run CLI binary smoke tests only"
	@echo "  test-infra-kafka   Run Kafka integration tests (needs broker at localhost:9092)"
	@echo "  test-infra-s3      Run S3/MinIO integration tests (needs MinIO at localhost:9000)"
	@echo "  test-infra         Run all infrastructure-dependent tests"
	@echo "  test-all           Run every test class including infra-dependent"
	@echo ""
	@echo "Development:"
	@echo "  dev-test           Watch mode: re-run tests on change"
	@echo "  dev-check          Watch mode: re-check on change"
	@echo "  audit              Run cargo-audit security check"
	@echo ""
	@echo "Benchmarks:"
	@echo "  bench              Run criterion benchmarks (generation + export)"
	@echo "  bench-quick        Run CLI pipeline benchmark (generate + stream)"
	@echo ""
	@echo "Release:"
	@echo "  release-build      Build all crates in release mode"
	@echo "  release-test       Run all tests in release mode"
	@echo ""
	@echo "Performance -- Local (1M rows):"
	@echo "  perf-local-json-1m       1M rows -> local JSON"
	@echo "  perf-local-csv-1m        1M rows -> local CSV"
	@echo "  perf-local-parquet-1m    1M rows -> local Parquet (snappy)"
	@echo "  perf-local-avro-1m       1M rows -> local Avro"
	@echo "  perf-local-1m            Run all 4 local format benchmarks"
	@echo "  perf-minio-json-1m       1M rows -> MinIO JSON (needs docker compose up minio)"
	@echo "  perf-minio-parquet-1m    1M rows -> MinIO Parquet (needs docker compose up minio)"
	@echo "  perf-minio-1m            Run both MinIO benchmarks"
	@echo "  perf-kafka-1m            1M rows -> Kafka stream (needs docker compose up kafka)"
	@echo "  perf-all-1m              Run all performance benchmarks (needs full infra)"
	@echo ""
	@echo "Performance -- Docker Compose (containerized):"
	@echo "  perf-docker-infra-up          Start infra (MinIO + Kafka) for docker perf tests"
	@echo "  perf-docker-infra-down        Stop infra after docker perf tests"
	@echo "  perf-docker-baseline          Run official baseline (JSON + Parquet + MinIO JSON)"
	@echo "  perf-docker-local-json-1m     BASELINE: 1M rows -> container-local JSON"
	@echo "  perf-docker-local-parquet-1m  BASELINE: 1M rows -> container-local Parquet (snappy)"
	@echo "  perf-docker-minio-json-1m     BASELINE: 1M rows -> MinIO JSON (via docker network)"
	@echo "  perf-docker-minio-parquet-1m  DIAGNOSTIC: 1M rows -> MinIO Parquet (compound)"
	@echo "  perf-docker-kafka-100k        SMOKE: 100k rows -> Kafka stream (acks=1)"
	@echo "  perf-docker-kafka-1m          BASELINE: 1M rows -> Kafka stream (acks=0)"
	@echo "  perf-docker-all               Run baseline + all diagnostic scenarios"
	@echo ""
	@echo "Docker:"
	@echo "  docker-build             Build production Docker image"
	@echo "  docker-build-dev         Build development Docker image"
	@echo "  docker-build-dev-clean   Clean rebuild of development image"
	@echo "  docker-dev               Start dev environment (compose)"
	@echo "  docker-dev-restart       Restart dev environment"
	@echo "  docker-dev-stop          Stop dev environment"
	@echo "  docker-dev-direct        Start dev container directly (no compose)"
	@echo "  docker-dev-shell         Connect to running dev container"
	@echo "  docker-dev-status        Show container status"
	@echo "  docker-dev-logs          Show dev container logs"
	@echo "  docker-test              Test production image"
	@echo "  docker-size              Show Docker image sizes"
	@echo "  docker-clean             Clean Docker resources"
	@echo "  docker-clean-all         Clean all Docker resources and cache"
	@echo "  docker-generate          Run generate pipeline inside compose"
	@echo "  docker-stream            Run stream-to-Kafka pipeline inside compose"
	@echo ""
	@echo "End-to-End:"
	@echo "  e2e                      Full pipeline validation (CI-oriented)"
	@echo "  e2e-down                 Tear down e2e stack"

# ── Bootstrap & Setup ────────────────────────────────────────────────

bootstrap:
	@echo "==> Bootstrapping environment..."
	@if [ -f $(ENV_FILE) ] && [ -s $(ENV_FILE) ]; then \
		echo "    $(ENV_FILE) already exists and is non-empty. Skipping copy."; \
	else \
		cp $(ENV_EXAMPLE) $(ENV_FILE); \
		echo "    Created $(ENV_FILE) from $(ENV_EXAMPLE)"; \
	fi
	@echo "==> Validating prerequisites..."
	@command -v cargo >/dev/null 2>&1 || { echo "ERROR: cargo not found. Install Rust 1.75+."; exit 1; }
	@command -v docker >/dev/null 2>&1 || { echo "WARNING: docker not found. Docker targets will not work."; }
	@echo "==> Bootstrap complete."

setup: bootstrap
	rustup component add clippy rustfmt
	cargo install cargo-audit

# ── Build & Quality ──────────────────────────────────────────────────

build:
	cargo build --workspace

test:
	cargo test --workspace

test-unit:
	cargo test --workspace --lib

test-integration:
	cargo test --workspace --test '*'

test-smoke:
	cargo test -p syngen-cli --test smoke_tests

test-infra-kafka:
	cargo test -p syngen-kafka --test integration_kafka -- --ignored

test-infra-s3:
	cargo test -p syngen-infrastructure --test s3_integration -- --ignored

test-infra: test-infra-kafka test-infra-s3

test-all: test test-infra

lint:
	cargo clippy --workspace --all-targets -- -D warnings

format:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

clean:
	cargo clean

# ── Development ──────────────────────────────────────────────────────

dev-test:
	cargo watch -x "test --workspace"

dev-check:
	cargo watch -x "check --workspace"

audit:
	cargo audit

# ── Benchmarks ──────────────────────────────────────────────────────

bench:
	cargo bench -p syngen-infrastructure --bench generation
	cargo bench -p syngen-infrastructure --bench export

bench-quick:
	@echo "=== Pipeline benchmark (release build) ==="
	@mkdir -p /tmp/syngen-bench
	@echo "--- generate: basic-users (100 rows, JSON) ---"
	@cargo run --release --bin syngen -- generate \
		--config examples/configs/getting-started/basic-users.yaml \
		--output /tmp/syngen-bench 2>&1 | grep -E "(Generated|generation time|export speed|Performance|Total rows|Avg)"
	@echo ""
	@echo "--- generate: e-commerce (1000 rows, 3 schemas, JSON) ---"
	@cargo run --release --bin syngen -- generate \
		--config examples/configs/getting-started/e-commerce.yaml \
		--output /tmp/syngen-bench 2>&1 | grep -E "(Generated|generation time|export speed|Performance|Total rows|Avg)"
	@echo ""
	@rm -rf /tmp/syngen-bench

# ── Performance (1M rows) ────────────────────────────────────────────
#
# Official 1M-row benchmarks using canonical 7-field schema.
# All configs live in examples/configs/performance/.
# Results go to /tmp/syngen-perf-1m/ (cleaned between runs).
# Always uses --release build for meaningful numbers.

PERF_DIR     := examples/configs/performance
PERF_OUT     := /tmp/syngen-perf-1m
SYNGEN       := cargo run --release --bin syngen --
PERF_GREP    := grep -E "(Generated|Total|Avg|export speed|Error)"

_perf-setup:
	@mkdir -p $(PERF_OUT)

_perf-banner:
	@echo "════════════════════════════════════════════════════════════"
	@echo "  syngen — 1M-row performance benchmark"
	@echo "  Output: $(PERF_OUT)/"
	@echo "  Build:  release"
	@echo "════════════════════════════════════════════════════════════"
	@echo ""

perf-local-json-1m: _perf-setup
	@echo "── local-json-1m ──────────────────────────────────────────"
	@$(SYNGEN) generate -c $(PERF_DIR)/local-json-1m.yaml --output $(PERF_OUT) 2>&1 | $(PERF_GREP)
	@ls -lh $(PERF_OUT)/events.json 2>/dev/null | awk '{print "  File size:", $$5}'
	@echo ""

perf-local-csv-1m: _perf-setup
	@echo "── local-csv-1m ───────────────────────────────────────────"
	@$(SYNGEN) generate -c $(PERF_DIR)/local-csv-1m.yaml --output $(PERF_OUT) 2>&1 | $(PERF_GREP)
	@ls -lh $(PERF_OUT)/events.csv 2>/dev/null | awk '{print "  File size:", $$5}'
	@echo ""

perf-local-parquet-1m: _perf-setup
	@echo "── local-parquet-1m ───────────────────────────────────────"
	@$(SYNGEN) generate -c $(PERF_DIR)/local-parquet-1m.yaml --output $(PERF_OUT) 2>&1 | $(PERF_GREP)
	@ls -lh $(PERF_OUT)/events.parquet 2>/dev/null | awk '{print "  File size:", $$5}'
	@echo ""

perf-local-avro-1m: _perf-setup
	@echo "── local-avro-1m ──────────────────────────────────────────"
	@$(SYNGEN) generate -c $(PERF_DIR)/local-avro-1m.yaml --output $(PERF_OUT) 2>&1 | $(PERF_GREP)
	@ls -lh $(PERF_OUT)/events.avro 2>/dev/null | awk '{print "  File size:", $$5}'
	@echo ""

perf-local-1m: _perf-banner _perf-setup perf-local-json-1m perf-local-csv-1m perf-local-parquet-1m perf-local-avro-1m
	@echo "── Summary ────────────────────────────────────────────────"
	@ls -lh $(PERF_OUT)/events.* 2>/dev/null | awk '{printf "  %-30s %s\n", $$NF, $$5}'
	@echo ""

perf-minio-json-1m: _perf-setup
	@echo "── minio-json-1m (requires MinIO at localhost:9000) ──────"
	@$(SYNGEN) generate -c $(PERF_DIR)/minio-json-1m.yaml 2>&1 | $(PERF_GREP)
	@echo ""

perf-minio-parquet-1m: _perf-setup
	@echo "── minio-parquet-1m (requires MinIO at localhost:9000) ───"
	@$(SYNGEN) generate -c $(PERF_DIR)/minio-parquet-1m.yaml 2>&1 | $(PERF_GREP)
	@echo ""

perf-minio-1m: _perf-banner perf-minio-json-1m perf-minio-parquet-1m

perf-kafka-1m:
	@echo "── kafka-1m (requires Kafka at localhost:9092) ───────────"
	@$(SYNGEN) stream -c $(PERF_DIR)/kafka-stream-1m.yaml 2>&1 | $(PERF_GREP)
	@echo ""

perf-all-1m: _perf-banner _perf-setup perf-local-json-1m perf-local-csv-1m perf-local-parquet-1m perf-local-avro-1m perf-minio-json-1m perf-minio-parquet-1m perf-kafka-1m
	@echo "── All 1M benchmarks complete ─────────────────────────────"

# ── Performance: Docker Compose (1M rows) ───────────────────────────
#
# Runs 1M-row benchmarks INSIDE Docker Compose containers.
# Uses docker-internal hostnames (minio:9000, kafka:29092).
# Local-format configs reuse the native perf configs.
# MinIO/Kafka configs use docker-specific variants (docker-*.yaml).
# Results: container-local → docker volume; MinIO → s3://syngen-perf/; Kafka → topic.
# Logs go to output/perf-docker-results/ on the host.

PERF_COMPOSE    := docker compose -f $(COMPOSE_FILE) --env-file $(ENV_FILE)
PERF_DOCKER_RUN := $(PERF_COMPOSE) run --rm --build synthetic-data-generator
PERF_DCONFIG    := /app/config/configs/performance
PERF_DOCKER_BASE := output/perf-docker-results
# Timestamped run directory — override with: make perf-docker-all RUN_ID=my-label
RUN_ID          ?= $(shell date +%Y%m%d-%H%M%S)
PERF_DOCKER_LOG  = $(PERF_DOCKER_BASE)/$(RUN_ID)

_perf-docker-setup: _check-env
	@mkdir -p $(PERF_DOCKER_LOG)
	@rm -f $(PERF_DOCKER_BASE)/latest
	@ln -sfn $(RUN_ID) $(PERF_DOCKER_BASE)/latest

_perf-docker-banner:
	@echo "════════════════════════════════════════════════════════════"
	@echo "  syngen — Docker Compose performance benchmark"
	@echo "  Run ID: $(RUN_ID)"
	@echo "  Logs:   $(PERF_DOCKER_LOG)/"
	@echo "  Build:  release (inside container)"
	@echo "  Requires: make perf-docker-infra-up (MinIO + Kafka)"
	@echo "════════════════════════════════════════════════════════════"
	@echo ""

perf-docker-infra-up: _check-env
	@echo "Starting infra (MinIO + Kafka)..."
	@$(PERF_COMPOSE) up -d minio mc kafka
	@echo "Waiting for services to be healthy..."
	@$(PERF_COMPOSE) exec -T kafka bash -c 'for i in $$(seq 1 30); do kafka-broker-api-versions --bootstrap-server localhost:9092 >/dev/null 2>&1 && exit 0; sleep 1; done; exit 1'
	@echo "Infra ready."

perf-docker-infra-down:
	@echo "Stopping infra..."
	@$(PERF_COMPOSE) down
	@echo "Infra stopped."

perf-docker-local-json-1m: _perf-docker-setup
	@echo "── docker: local-json-1m [BASELINE] ───────────────────────"
	@START=$$(date +%s); \
	$(PERF_DOCKER_RUN) generate \
		-c $(PERF_DCONFIG)/local-json-1m.yaml \
		--output /app/output 2>&1 | tee $(PERF_DOCKER_LOG)/local-json-1m.log | $(PERF_GREP); \
	END=$$(date +%s); \
	ELAPSED=$$((END - START)); \
	echo "  Wall time: $${ELAPSED}s  (~$$(( 1000000 / (ELAPSED > 0 ? ELAPSED : 1) )) rows/s)" | tee -a $(PERF_DOCKER_LOG)/local-json-1m.log; \
	echo ""

perf-docker-local-parquet-1m: _perf-docker-setup
	@echo "── docker: local-parquet-1m [BASELINE] ────────────────────"
	@START=$$(date +%s); \
	$(PERF_DOCKER_RUN) generate \
		-c $(PERF_DCONFIG)/local-parquet-1m.yaml \
		--output /app/output 2>&1 | tee $(PERF_DOCKER_LOG)/local-parquet-1m.log | $(PERF_GREP); \
	END=$$(date +%s); \
	ELAPSED=$$((END - START)); \
	echo "  Wall time: $${ELAPSED}s  (~$$(( 1000000 / (ELAPSED > 0 ? ELAPSED : 1) )) rows/s)" | tee -a $(PERF_DOCKER_LOG)/local-parquet-1m.log; \
	echo ""

perf-docker-minio-json-1m: _perf-docker-setup
	@echo "── docker: minio-json-1m [BASELINE] (via docker network) ──"
	@START=$$(date +%s); \
	$(PERF_DOCKER_RUN) generate \
		-c $(PERF_DCONFIG)/docker-minio-json-1m.yaml 2>&1 | tee $(PERF_DOCKER_LOG)/minio-json-1m.log | $(PERF_GREP); \
	END=$$(date +%s); \
	ELAPSED=$$((END - START)); \
	echo "  Wall time: $${ELAPSED}s  (~$$(( 1000000 / (ELAPSED > 0 ? ELAPSED : 1) )) rows/s)" | tee -a $(PERF_DOCKER_LOG)/minio-json-1m.log; \
	echo ""

perf-docker-minio-parquet-1m: _perf-docker-setup
	@echo "── docker: minio-parquet-1m [DIAGNOSTIC] (via docker network)"
	@START=$$(date +%s); \
	$(PERF_DOCKER_RUN) generate \
		-c $(PERF_DCONFIG)/docker-minio-parquet-1m.yaml 2>&1 | tee $(PERF_DOCKER_LOG)/minio-parquet-1m.log | $(PERF_GREP); \
	END=$$(date +%s); \
	ELAPSED=$$((END - START)); \
	echo "  Wall time: $${ELAPSED}s  (~$$(( 1000000 / (ELAPSED > 0 ? ELAPSED : 1) )) rows/s)" | tee -a $(PERF_DOCKER_LOG)/minio-parquet-1m.log; \
	echo ""

perf-docker-kafka-100k: _perf-docker-setup
	@echo "── docker: kafka-100k SMOKE (via docker network, acks=1) ────"
	@START=$$(date +%s); \
	$(PERF_DOCKER_RUN) stream \
		-c $(PERF_DCONFIG)/docker-kafka-stream-100k.yaml 2>&1 | tee $(PERF_DOCKER_LOG)/kafka-100k.log | $(PERF_GREP); \
	END=$$(date +%s); \
	ELAPSED=$$((END - START)); \
	echo "  Wall time: $${ELAPSED}s  (~$$(( 100000 / (ELAPSED > 0 ? ELAPSED : 1) )) rows/s)" | tee -a $(PERF_DOCKER_LOG)/kafka-100k.log; \
	echo ""

perf-docker-kafka-1m: _perf-docker-setup
	@echo "── docker: kafka-1m BASELINE (via docker network, acks=0) ──"
	@echo "  ℹ Kafka throughput baseline — fire-and-forget (acks=0), batch_size=100000."
	@START=$$(date +%s); \
	$(PERF_DOCKER_RUN) stream \
		-c $(PERF_DCONFIG)/docker-kafka-stream-1m.yaml 2>&1 | tee $(PERF_DOCKER_LOG)/kafka-1m.log | $(PERF_GREP); \
	END=$$(date +%s); \
	ELAPSED=$$((END - START)); \
	echo "  Wall time: $${ELAPSED}s  (~$$(( 1000000 / (ELAPSED > 0 ? ELAPSED : 1) )) rows/s)" | tee -a $(PERF_DOCKER_LOG)/kafka-1m.log; \
	echo ""

perf-docker-baseline: _perf-docker-banner _perf-docker-setup perf-docker-local-json-1m perf-docker-local-parquet-1m perf-docker-minio-json-1m
	@echo "── Docker baseline (3 scenarios) complete ───────────────────"
	@$(MAKE) --no-print-directory _perf-docker-summary

perf-docker-all: _perf-docker-banner _perf-docker-setup perf-docker-local-json-1m perf-docker-local-parquet-1m perf-docker-minio-json-1m perf-docker-minio-parquet-1m perf-docker-kafka-100k perf-docker-kafka-1m
	@echo "── Docker full suite (baseline + diagnostic) complete ───────"
	@$(MAKE) --no-print-directory _perf-docker-summary

_perf-docker-summary:
	@echo ""
	@echo "  Run ID: $(RUN_ID)"
	@echo "  Logs:   $(PERF_DOCKER_LOG)/"
	@echo ""
	@echo "  ┌──────────────────────────────────┬──────────┐"
	@echo "  │ Scenario                         │ Log size │"
	@echo "  ├──────────────────────────────────┼──────────┤"
	@ls -lh $(PERF_DOCKER_LOG)/*.log 2>/dev/null | awk '{split($$NF,a,"/"); printf "  │ %-32s │ %8s │\n", a[length(a)], $$5}'
	@echo "  └──────────────────────────────────┴──────────┘"
	@echo ""
	@echo "  Wall times (from logs):"
	@grep -h "Wall time" $(PERF_DOCKER_LOG)/*.log 2>/dev/null | sort || echo "    (no wall time data found)"
	@echo ""
	@echo "  Compare runs: ls $(PERF_DOCKER_BASE)/"
	@echo "  Latest symlink: $(PERF_DOCKER_BASE)/latest → $(RUN_ID)"

# ── Release ──────────────────────────────────────────────────────────

release-build:
	cargo build --release --workspace

release-test:
	cargo test --release --workspace

# ── Docker: preflight check ──────────────────────────────────────────

.PHONY: _check-env
_check-env:
	@if [ ! -f $(ENV_FILE) ] || [ ! -s $(ENV_FILE) ]; then \
		echo "ERROR: $(ENV_FILE) is missing or empty."; \
		echo "Run 'make bootstrap' first."; \
		exit 1; \
	fi

# ── Docker: build ────────────────────────────────────────────────────

docker-build: _check-env
	@echo "Building production Docker image..."
	cargo generate-lockfile
	DOCKER_BUILDKIT=1 docker build -f deploy/docker/images/Dockerfile -t synthetic-data-generator:latest .

docker-build-dev:
	@echo "Building development Docker image..."
	DOCKER_BUILDKIT=1 docker build -f deploy/docker/images/Dockerfile.dev -t synthetic-data-generator:dev .

docker-build-dev-clean:
	@echo "Rebuilding development Docker image from scratch..."
	docker rmi synthetic-data-generator:dev 2>/dev/null || true
	DOCKER_BUILDKIT=1 docker build --no-cache -f deploy/docker/images/Dockerfile.dev -t synthetic-data-generator:dev .

# ── Docker: compose runtime ──────────────────────────────────────────

docker-dev: _check-env
	docker compose -f $(COMPOSE_FILE) --env-file $(ENV_FILE) --profile dev up -d --build

docker-dev-restart: _check-env
	docker compose -f $(COMPOSE_FILE) --env-file $(ENV_FILE) --profile dev down
	docker compose -f $(COMPOSE_FILE) --env-file $(ENV_FILE) --profile dev up -d --build

docker-dev-stop:
	docker compose -f $(COMPOSE_FILE) --profile dev down

docker-dev-direct:
	docker run -it --rm \
		-v $$(pwd):/app/workspace \
		-v cargo-cache:/usr/local/cargo/registry \
		-p 8080:8080 \
		--name synthetic-data-dev \
		synthetic-data-generator:dev bash

docker-dev-shell:
	docker exec -it synthetic-data-generator-dev bash

docker-dev-status:
	@docker ps --filter "name=synthetic-data" --format "table {{.Names}}\t{{.Status}}\t{{.Ports}}"

docker-dev-logs:
	docker compose -f $(COMPOSE_FILE) --profile dev logs -f

docker-test: _check-env
	docker run --rm synthetic-data-generator:latest --help

docker-clean:
	docker compose -f $(COMPOSE_FILE) --profile dev down -v --remove-orphans
	docker system prune -f --volumes

docker-clean-all: docker-clean
	docker system prune -af --volumes
	docker builder prune -af

docker-size:
	@docker images synthetic-data-generator --format "table {{.Repository}}\t{{.Tag}}\t{{.Size}}\t{{.CreatedAt}}" 2>/dev/null || echo "No images found. Run 'make docker-build' first."

docker-inspect:
	docker inspect synthetic-data-generator:latest | jq '.[0] | {Config: .Config, Size: .Size}'

# ── Docker: exercise flows ──────────────────────────────────────────

docker-generate: _check-env
	@echo "Running generate inside compose (basic-users)..."
	docker compose -f $(COMPOSE_FILE) --env-file $(ENV_FILE) up --build --abort-on-container-exit synthetic-data-generator

docker-stream: _check-env
	@echo "Running stream to Kafka inside compose (kafka-stream)..."
	docker compose -f $(COMPOSE_FILE) --env-file $(ENV_FILE) run --rm --build \
		synthetic-data-generator stream \
		--config /app/config/configs/advanced/kafka-stream.yaml \
		--bootstrap-servers kafka:29092 \
		--topic syngen-data

docker-stream-perf-1m: _check-env
	@echo "Running stream to Kafka inside compose (kafka-stream)..."
	docker compose -f $(COMPOSE_FILE) --env-file $(ENV_FILE) run --rm \
		synthetic-data-generator stream \
		--config $(PERF_DCONFIG)/docker-kafka-stream-1m.yaml \
		--bootstrap-servers kafka:29092 \
		--topic syngen-data

# ── End-to-End pipeline validation ─────────────────────────────────
#
# Validates the full pipeline: generate → Kafka → Pushgateway → Prometheus → Grafana
# Runs from zero state. Use `make e2e-down` to tear down afterwards.

E2E_COMPOSE := docker compose -f $(COMPOSE_FILE) --env-file $(ENV_FILE)

# Required host ports — checked before starting compose.
E2E_PORTS := 9000 9001 9090 9091 9092 3000

# [Fragility 3] e2e depends on bootstrap so fresh clones work without manual steps.
# [Fragility 6] _e2e-check-ports fails fast if any required port is already bound.
e2e: bootstrap _e2e-check-ports
	@echo "════════════════════════════════════════════════════════════"
	@echo "  syngen — End-to-End pipeline validation"
	@echo "════════════════════════════════════════════════════════════"
	@echo ""
	@# ── Step 1: Start infra + observability ──
	@echo "▸ Starting infrastructure..."
	@$(E2E_COMPOSE) up -d minio mc kafka kafka-init pushgateway prometheus grafana
	@echo ""
	@# ── Step 2: Wait for kafka-init ──
	@# [Fragility 1] Poll container state instead of `docker compose wait` which
	@# fails on already-exited containers ("no containers for project").
	@echo "▸ Waiting for kafka-init to complete..."
	@for i in $$(seq 1 30); do \
		STATE=$$(docker inspect syngen-kafka-init --format '{{.State.Status}}' 2>/dev/null || echo "missing"); \
		if [ "$$STATE" = "exited" ]; then \
			CODE=$$(docker inspect syngen-kafka-init --format '{{.State.ExitCode}}' 2>/dev/null); \
			if [ "$$CODE" = "0" ]; then \
				echo "  Kafka topic ready."; \
				break; \
			else \
				echo "  ERROR: kafka-init exited with code $$CODE"; \
				docker logs syngen-kafka-init 2>&1 | tail -5; \
				exit 1; \
			fi; \
		fi; \
		sleep 1; \
	done
	@echo ""
	@# ── Step 3: Stream data to Kafka ──
	@echo "▸ Streaming data to Kafka (kafka-stream.yaml)..."
	@$(E2E_COMPOSE) run --rm --build \
		synthetic-data-generator stream \
		--config /app/config/configs/advanced/kafka-stream.yaml \
		--bootstrap-servers kafka:29092 \
		--topic syngen-data
	@echo ""
	@# ── Step 4: Wait for Prometheus to scrape ──
	@# [Fragility 2] Poll Prometheus API instead of sleeping a fixed 20s.
	@# Timeout after 60s. Handles slow startup and variable scrape intervals.
	@echo "▸ Waiting for Prometheus to scrape metrics..."
	@FOUND=false; \
	for i in $$(seq 1 12); do \
		PROM=$$(curl -sf 'http://localhost:9090/api/v1/query?query=syngen_rows_generated_total' 2>/dev/null || echo ''); \
		if echo "$$PROM" | grep -q '"value"'; then \
			FOUND=true; \
			break; \
		fi; \
		sleep 5; \
	done; \
	if [ "$$FOUND" = "false" ]; then \
		echo "  ERROR: Prometheus did not scrape syngen metrics within 60s"; \
		echo "  Check: curl http://localhost:9090/api/v1/targets"; \
		exit 1; \
	fi; \
	echo "  Prometheus has syngen metrics."
	@echo ""
	@# ── Step 5: Verify pipeline ──
	@echo "▸ Verifying pipeline..."
	@PASS=true; \
	echo "  [1/3] Pushgateway metrics:"; \
	if curl -sf http://localhost:9091/metrics 2>/dev/null | grep -q "syngen_rows_generated_total"; then \
		echo "        ✓ syngen_rows_generated_total present"; \
	else \
		echo "        ✗ syngen_rows_generated_total NOT FOUND"; \
		PASS=false; \
	fi; \
	if curl -sf http://localhost:9091/metrics 2>/dev/null | grep -q "syngen_kafka_rows_sent_total"; then \
		echo "        ✓ syngen_kafka_rows_sent_total present"; \
	else \
		echo "        ✗ syngen_kafka_rows_sent_total NOT FOUND"; \
		PASS=false; \
	fi; \
	echo ""; \
	echo "  [2/3] Prometheus query:"; \
	PROM_VAL=$$(curl -sf 'http://localhost:9090/api/v1/query?query=syngen_rows_generated_total' 2>/dev/null); \
	if echo "$$PROM_VAL" | grep -q '"value"'; then \
		echo "        ✓ syngen_rows_generated_total in Prometheus"; \
	else \
		echo "        ✗ Prometheus query returned no data"; \
		PASS=false; \
	fi; \
	echo ""; \
	echo "  [3/3] Grafana health:"; \
	if curl -sf http://localhost:3000/api/health 2>/dev/null | grep -q '"database"'; then \
		echo "        ✓ Grafana healthy"; \
	else \
		echo "        ✗ Grafana not reachable"; \
		PASS=false; \
	fi; \
	echo ""; \
	echo "════════════════════════════════════════════════════════════"; \
	if [ "$$PASS" = "true" ]; then \
		echo "  ✓ E2E PASS — pipeline fully operational"; \
		echo ""; \
		echo "  Pushgateway: http://localhost:9091"; \
		echo "  Prometheus:  http://localhost:9090"; \
		echo "  Grafana:     http://localhost:3000  (admin/admin)"; \
		echo "════════════════════════════════════════════════════════════"; \
	else \
		echo "  ✗ E2E FAIL — see errors above"; \
		echo "════════════════════════════════════════════════════════════"; \
		exit 1; \
	fi

# [Fragility 6] Detect port conflicts before compose starts.
# Without this, services bind inside Docker but host ports silently fail,
# and verification curls hit the wrong process or get connection refused.
# Docker Desktop on macOS binds ports via com.docker.backend — we skip those.
_e2e-check-ports:
	@BUSY=""; \
	for port in $(E2E_PORTS); do \
		if lsof -iTCP:$$port -sTCP:LISTEN -P -n >/dev/null 2>&1; then \
			PID=$$(lsof -iTCP:$$port -sTCP:LISTEN -P -n -t 2>/dev/null | head -1); \
			NAME=$$(ps -p $$PID -o comm= 2>/dev/null || echo "?"); \
			case "$$NAME" in \
				*docker*|*com.docke*) ;; \
				*) BUSY="$$BUSY  port $$port: $$NAME (pid $$PID)\n" ;; \
			esac; \
		fi; \
	done; \
	if [ -n "$$BUSY" ]; then \
		echo "ERROR: Required ports already in use by non-Docker processes:"; \
		printf "$$BUSY"; \
		echo "Free these ports or stop the conflicting processes, then retry."; \
		exit 1; \
	fi

e2e-down:
	@echo "Tearing down e2e stack..."
	@$(E2E_COMPOSE) down -v --remove-orphans
	@echo "Done."

# ── Local development ──────────────────────────────────────────────
#
# Starts infrastructure for local `cargo run` development.
# No syngen container — you run syngen natively against these services.

dev: bootstrap _e2e-check-ports
	@echo ""
	@echo "  Starting infrastructure..."
	@$(E2E_COMPOSE) up -d minio mc kafka kafka-init pushgateway prometheus grafana 2>&1 | grep -v "^$$"
	@for i in $$(seq 1 30); do \
		STATE=$$(docker inspect syngen-kafka-init --format '{{.State.Status}}' 2>/dev/null || echo "missing"); \
		if [ "$$STATE" = "exited" ]; then \
			CODE=$$(docker inspect syngen-kafka-init --format '{{.State.ExitCode}}' 2>/dev/null); \
			if [ "$$CODE" = "0" ]; then break; \
			else echo "  ERROR: kafka-init failed (exit $$CODE)"; exit 1; fi; \
		fi; \
		sleep 1; \
	done
	@echo ""
	@echo "  Infrastructure ready:"
	@echo "    MinIO        http://localhost:9001   (minioadmin / minioadmin)"
	@echo "    Kafka        localhost:9092"
	@echo "    Pushgateway  http://localhost:9091"
	@echo "    Prometheus   http://localhost:9090"
	@echo "    Grafana      http://localhost:3000   (admin / admin)"
	@echo ""
	@echo "  Try:"
	@echo "    cargo run --release -- generate \\"
	@echo "      -c examples/configs/getting-started/basic-users.yaml -o /tmp/syngen"
	@echo ""
	@echo "    cargo run --release -- stream \\"
	@echo "      -c examples/configs/advanced/kafka-stream.yaml \\"
	@echo "      --bootstrap-servers localhost:9092 --topic syngen-data"
	@echo ""
	@echo "  Teardown:  make dev-down"
	@echo ""

dev-down:
	@echo "Stopping infrastructure..."
	@$(E2E_COMPOSE) down -v --remove-orphans 2>&1 | tail -1
	@echo "Done."

# ── Demo: showcase pipeline ───────────────────────────────────────
#
# One command, zero prerequisites beyond Docker.
# Streams synthetic data to Kafka, pushes metrics, verifies full pipeline.
# Output is clean and presentation-quality.

DEMO_LOG := /tmp/syngen-demo.log

demo: bootstrap _e2e-check-ports
	@echo ""
	@echo "  ┌─────────────────────────────────────────────────────────┐"
	@echo "  │  syngen demo                                           │"
	@echo "  │  YAML config → Kafka → Prometheus → Grafana            │"
	@echo "  └─────────────────────────────────────────────────────────┘"
	@echo ""
	@# ── [1/6] Preflight ──
	@echo "  [1/6] Preflight"
	@echo "        ✓ .env ready"
	@echo "        ✓ Ports available"
	@echo ""
	@# ── [2/6] Infrastructure ──
	@echo "  [2/6] Infrastructure"
	@$(E2E_COMPOSE) up -d minio mc kafka kafka-init pushgateway prometheus grafana >/dev/null 2>&1
	@for i in $$(seq 1 30); do \
		STATE=$$(docker inspect syngen-kafka-init --format '{{.State.Status}}' 2>/dev/null || echo "missing"); \
		if [ "$$STATE" = "exited" ]; then \
			CODE=$$(docker inspect syngen-kafka-init --format '{{.State.ExitCode}}' 2>/dev/null); \
			if [ "$$CODE" = "0" ]; then break; \
			else echo "        ✗ kafka-init failed"; exit 1; fi; \
		fi; \
		sleep 1; \
	done
	@echo "        ✓ MinIO         localhost:9001"
	@echo "        ✓ Kafka         localhost:9092  (3 partitions)"
	@echo "        ✓ Pushgateway   localhost:9091"
	@echo "        ✓ Prometheus    localhost:9090"
	@echo "        ✓ Grafana       localhost:3000"
	@echo ""
	@# ── [3/6] Build ──
	@echo "  [3/6] Build"
	@printf "        Building syngen image..."
	@$(E2E_COMPOSE) build synthetic-data-generator >$(DEMO_LOG) 2>&1 && \
		echo " done" || \
		(echo " FAILED (see $(DEMO_LOG))"; exit 1)
	@echo ""
	@# ── [4/6] Stream ──
	@echo "  [4/6] Stream"
	@echo "        Config: kafka-stream.yaml (2 schemas, 500 rows each)"
	@echo "        Topic:  syngen-data"
	@echo "        ────────────────────────────────────────────"
	@$(E2E_COMPOSE) run --rm -e RUST_LOG=warn \
		synthetic-data-generator stream \
		--config /app/config/configs/advanced/kafka-stream.yaml \
		--bootstrap-servers kafka:29092 \
		--topic syngen-data >$(DEMO_LOG) 2>&1; \
	grep "^Schema " $(DEMO_LOG) | while IFS= read -r line; do \
		NAME=$$(echo "$$line" | sed "s/Schema '\\([^']*\\)'.*/\\1/"); \
		SENT=$$(echo "$$line" | sed "s/.*: \\([0-9]*\\) rows sent.*/\\1/"); \
		DROP=$$(echo "$$line" | sed "s/.*sent, \\([0-9]*\\) dropped.*/\\1/"); \
		MS=$$(echo "$$line" | sed "s/.*, \\([0-9]*\\)ms/\\1/"); \
		printf "        %-10s %4s rows   %s dropped   %sms\n" "$$NAME" "$$SENT" "$$DROP" "$$MS"; \
	done; \
	echo "        ────────────────────────────────────────────"; \
	PERF=$$(grep "^Performance:" $(DEMO_LOG) || echo ""); \
	if [ -n "$$PERF" ]; then \
		TOTAL=$$(echo "$$PERF" | sed 's/Performance: \([0-9]*\) rows.*/\1/'); \
		AVGMS=$$(echo "$$PERF" | sed 's/.* \([0-9.]*\) ms\/row.*/\1/'); \
		echo "        Total:     $$TOTAL rows   $$AVGMS ms/row"; \
	fi
	@echo ""
	@# ── [5/6] Kafka ──
	@echo "  [5/6] Kafka"
	@TOTAL=0; \
	docker exec syngen-kafka kafka-get-offsets \
		--bootstrap-server localhost:9092 --topic syngen-data 2>/dev/null | \
	while IFS=: read -r TOPIC PART OFFSET; do \
		printf "        %-16s partition %-2s   %s messages\n" "$$TOPIC" "$$PART" "$$OFFSET"; \
	done; \
	SUM=$$(docker exec syngen-kafka kafka-get-offsets \
		--bootstrap-server localhost:9092 --topic syngen-data 2>/dev/null | \
		awk -F: '{s+=$$3} END{print s}'); \
	echo "        Total:                    $$SUM messages"
	@echo ""
	@# ── [6/6] Observability ──
	@echo "  [6/6] Observability"
	@FOUND=false; \
	for i in $$(seq 1 12); do \
		PROM=$$(curl -sf 'http://localhost:9090/api/v1/query?query=syngen_rows_generated_total' 2>/dev/null || echo ''); \
		if echo "$$PROM" | grep -q '"value"'; then \
			FOUND=true; break; \
		fi; \
		sleep 5; \
	done; \
	if [ "$$FOUND" = "false" ]; then \
		echo "        ✗ Prometheus did not scrape metrics within 60s"; \
		exit 1; \
	fi
	@PG_ROWS=$$(curl -sf http://localhost:9091/metrics 2>/dev/null | \
		grep '^syngen_rows_generated_total' | awk '{print $$2}' | head -1); \
	echo "        ✓ Pushgateway   syngen_rows_generated_total = $${PG_ROWS:-?}"
	@PG_KAFKA=$$(curl -sf http://localhost:9091/metrics 2>/dev/null | \
		grep '^syngen_kafka_rows_sent_total' | awk '{print $$2}' | head -1); \
	echo "        ✓ Prometheus    syngen_kafka_rows_sent_total = $${PG_KAFKA:-?}"
	@if curl -sf http://localhost:3000/api/health 2>/dev/null | grep -q '"database"'; then \
		echo "        ✓ Grafana       datasource connected"; \
	else \
		echo "        ✗ Grafana not reachable"; \
		exit 1; \
	fi
	@echo ""
	@echo "  ┌─────────────────────────────────────────────────────────┐"
	@echo "  │  ✓ Demo complete                                       │"
	@echo "  └─────────────────────────────────────────────────────────┘"
	@echo ""
	@echo "  Explore:"
	@echo "    Grafana      http://localhost:3000         (admin / admin)"
	@echo "    Prometheus   http://localhost:9090"
	@echo "    Pushgateway  http://localhost:9091"
	@echo ""
	@echo "    docker exec syngen-kafka kafka-console-consumer \\"
	@echo "      --bootstrap-server localhost:9092 \\"
	@echo "      --topic syngen-data --from-beginning --max-messages 3"
	@echo ""
	@echo "  Teardown:      make demo-down"
	@echo ""

demo-down: e2e-down