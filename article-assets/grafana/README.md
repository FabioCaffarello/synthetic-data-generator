# Grafana Screenshots for Article

Captured: 2026-04-24 ~20:50 UTC
Stack: `make docker-dev` (Grafana 11.1.0, Prometheus 2.53.0)
Method: Puppeteer (headless Chrome, 2x DPI, kiosk mode, dark theme)

---

### 01-throughput-generation.png
- **Dashboard**: Syngen -- Perf Runs (uid: `syngen-perf-runs`)
- **Panel**: Throughput by Scenario (rows/s) (id: 2)
- **Type**: Bar gauge (horizontal gradient)
- **Time range**: now-1h -> now
- **Values shown**:
  - generate / basic-users: 50K rows/s
  - generate / perf-local-json-1m: 601K rows/s
  - stream / perf-docker-kafka-stream-1m: 359K rows/s
- **Article placement**: "Where the performance actually comes from" section, after the throughput claims
- **Direct Grafana link**: `http://localhost:3000/d-solo/syngen-perf-runs/syngen-perf-runs?panelId=2&from=now-1h&to=now&theme=dark&kiosk`

---

### 02-kafka-producer-rate.png
- **Dashboard**: Syngen -- Perf Runs (uid: `syngen-perf-runs`)
- **Panel**: Kafka: Sent vs Dropped (id: 7)
- **Type**: Bar gauge (horizontal gradient, green=sent, red=dropped)
- **Time range**: now-1h -> now
- **Values shown**:
  - sent: 964K rows
  - dropped: 36.3K rows
- **Article placement**: "Kafka, with envelopes and pluggable partitioning" section
- **Direct Grafana link**: `http://localhost:3000/d-solo/syngen-perf-runs/syngen-perf-runs?panelId=7&from=now-1h&to=now&theme=dark&kiosk`

---

### 03-kafka-delivery-rate.png
- **Dashboard**: Syngen -- Perf Runs (uid: `syngen-perf-runs`)
- **Panel**: Kafka Delivery Rate (id: 6)
- **Type**: Gauge (percentage, threshold markers)
- **Time range**: now-1h -> now
- **Value shown**: 96.37% delivery rate
- **Article placement**: Same Kafka section, after Sent vs Dropped, to show reliability under extreme load
- **Direct Grafana link**: `http://localhost:3000/d-solo/syngen-perf-runs/syngen-perf-runs?panelId=6&from=now-1h&to=now&theme=dark&kiosk`

---

### 04-latency-efficiency.png
- **Dashboard**: Syngen -- Perf Runs (uid: `syngen-perf-runs`)
- **Panel**: Generation Efficiency (ms/row) (id: 10)
- **Type**: Bar gauge (horizontal gradient)
- **Time range**: now-1h -> now
- **Values shown**:
  - generate / basic-users: 0.0200 ms/row
  - generate / perf-local-json-1m: 0.0017 ms/row
  - stream / perf-docker-kafka-stream-1m: 0.0028 ms/row
- **Article placement**: "Two generation modes" section, showing per-row latency
- **Direct Grafana link**: `http://localhost:3000/d-solo/syngen-perf-runs/syngen-perf-runs?panelId=10&from=now-1h&to=now&theme=dark&kiosk`

---

### 05-kafka-batch-latency.png
- **Dashboard**: Syngen -- Perf Runs (uid: `syngen-perf-runs`)
- **Panel**: Kafka: Batch & Flush Latency (id: 8)
- **Type**: Stat (value and name, green background)
- **Time range**: now-1h -> now
- **Values shown**:
  - batch avg: 204 ms
  - flush: 4 ms
- **Article placement**: Kafka section, showing batch send and flush durations
- **Direct Grafana link**: `http://localhost:3000/d-solo/syngen-perf-runs/syngen-perf-runs?panelId=8&from=now-1h&to=now&theme=dark&kiosk`

---

### 06-wall-time.png
- **Dashboard**: Syngen -- Perf Runs (uid: `syngen-perf-runs`)
- **Panel**: Wall Time per Scenario (seconds) (id: 4)
- **Type**: Bar gauge (horizontal gradient)
- **Time range**: now-1h -> now
- **Values shown**:
  - generate / basic-users: 2.00 ms (tiny workload)
  - generate / perf-local-json-1m: 1.66 s (1M rows)
  - stream / perf-docker-kafka-stream-1m: 2.68 s (1M rows via Kafka)
- **Article placement**: Performance summary section, showing real wall-clock time for 1M rows
- **Direct Grafana link**: `http://localhost:3000/d-solo/syngen-perf-runs/syngen-perf-runs?panelId=4&from=now-1h&to=now&theme=dark&kiosk`

---

### 00-perf-runs-full-dashboard.png
- **Dashboard**: Syngen -- Perf Runs (uid: `syngen-perf-runs`)
- **Panel**: Full dashboard (all panels)
- **Type**: Full dashboard screenshot
- **Time range**: now-1h -> now
- **Article placement**: Optional hero image or appendix showing the full observability stack
- **Direct Grafana link**: `http://localhost:3000/d/syngen-perf-runs/syngen-perf-runs?from=now-1h&to=now&theme=dark&kiosk`

---

### 00-overview-full-dashboard.png
- **Dashboard**: Syngen Overview (uid: `syngen-overview`)
- **Panel**: Full dashboard (all panels)
- **Type**: Full dashboard screenshot
- **Time range**: now-1h -> now
- **Article placement**: Optional overview image showing live server metrics dashboard
- **Direct Grafana link**: `http://localhost:3000/d/syngen-overview/syngen-overview?from=now-1h&to=now&theme=dark&kiosk`
