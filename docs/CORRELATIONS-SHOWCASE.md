# Correlations Showcase

Canonical demonstration of syngen's correlation engine. This document is the single reference
for what correlations do, how to run them, and how to verify the output.

Config: [`examples/configs/advanced/correlations-showcase.yaml`](../examples/configs/advanced/correlations-showcase.yaml)
Spec: [`docs/YAML-CONFIG-REFERENCE.md` — Correlations](YAML-CONFIG-REFERENCE.md#correlations)

---

## What This Demonstrates

A single `sensors` schema with three correlation types chained together:

```
temperature (normal dist, mean=22, std=8)
    │
    ├── [linear]  voltage = 0.02 * temperature + N(0, 0.005)
    │       │
    │       └── [derived]  voltage_mv = voltage * 1000
    │
zone (categorical: north/south/east/west)
    │
    └── [categorical]  alert_level ~ N(mean, std) per zone
```

**Key technical claims:**
1. **Linear**: target tracks source with configurable coefficient and gaussian noise
2. **Derived**: exact arithmetic transformation, zero error
3. **Categorical distribution**: per-category normal sampling with distinct mean/std_dev
4. **Chaining**: multi-hop dependency (temperature → voltage → voltage_mv) resolved via topological sort
5. **Deterministic**: seed=42 produces identical output across runs

---

## How to Run

```bash
syngen generate -c examples/configs/advanced/correlations-showcase.yaml
```

Output: `output/sensors.json` (5000 rows) + `output/sensors.schema.json`

Override output directory:

```bash
syngen generate -c examples/configs/advanced/correlations-showcase.yaml -o /tmp/corr-test
```

---

## Expected Output

Each row contains 6 fields. Sample (seed=42):

```json
{
  "sensor_id": "a1b588c6-8c08-52f9-b0d8-9e5b1401840d",
  "zone": "north",
  "temperature": 25.82,
  "voltage": 0.5154,
  "voltage_mv": 515.3,
  "alert_level": 5.00
}
```

### Statistical Properties (5000 rows, seed=42)

**Linear correlation** — `voltage ≈ 0.02 * temperature + noise`:

| Metric | Value |
|--------|-------|
| Mean absolute error | 0.0040 |
| Max absolute error | 0.0185 |
| Expected noise (std_dev) | 0.005 |

**Derived correlation** — `voltage_mv = voltage * 1000`:

| Metric | Value |
|--------|-------|
| Exact matches | 5000/5000 (100%) |

**Categorical distribution** — `alert_level` sampled from per-zone normal:

| Zone | n | Observed mean | Expected mean | Observed std | Expected std |
|------|---|---------------|---------------|--------------|--------------|
| north | 1255 | 3.01 | 3.0 | 1.47 | 1.5 |
| south | 1268 | 1.48 | 1.5 | 0.51 | 0.5 |
| east | 1262 | 2.01 | 2.0 | 1.01 | 1.0 |
| west | 1215 | 4.05 | 4.0 | 2.08 | 2.0 |

### Chain Verification (temperature → voltage → voltage_mv)

```
temp=25.82 → voltage=0.5153 (0.02*25.82=0.5164, Δ=0.0011) → voltage_mv=515.3 ✓
temp=25.81 → voltage=0.5115 (0.02*25.81=0.5162, Δ=0.0047) → voltage_mv=511.5 ✓
temp=13.98 → voltage=0.2902 (0.02*13.98=0.2796, Δ=0.0106) → voltage_mv=290.2 ✓
```

The delta between expected and actual voltage is the gaussian noise term (N(0, 0.005)).

---

## Verification Script

Run after generation to verify statistical properties:

```bash
python3 -c "
import json
from collections import defaultdict

with open('output/sensors.json') as f:
    data = json.load(f)

# Linear: voltage ≈ 0.02 * temperature
errors = [abs(r['voltage'] - 0.02 * r['temperature']) for r in data]
print(f'Linear — mean error: {sum(errors)/len(errors):.4f} (expect ~0.005)')

# Derived: voltage_mv = voltage * 1000
exact = sum(1 for r in data if abs(r['voltage_mv'] - r['voltage'] * 1000) < 0.001)
print(f'Derived — exact matches: {exact}/{len(data)}')

# Categorical: alert_level by zone
by_zone = defaultdict(list)
for r in data:
    by_zone[r['zone']].append(r['alert_level'])
expected = {'north': 3.0, 'south': 1.5, 'east': 2.0, 'west': 4.0}
for zone in sorted(expected):
    vals = by_zone[zone]
    mean = sum(vals) / len(vals)
    print(f'Categorical — {zone}: mean={mean:.2f} (expect ~{expected[zone]})')
"
```

---

## How It Works

The correlation engine uses a **two-pass row generation** strategy:

1. **Topological sort** — Kahn's algorithm orders fields by dependency: independent fields first, then dependent fields in chain order
2. **Pass 1** — Generate independent fields (`sensor_id`, `zone`, `temperature`) using their normal generators
3. **Pass 2** — For each dependent field in topological order, apply the correlation rule using the source value already in the row
4. **Fallback** — If a correlation cannot be applied (e.g., unmapped categorical value), the field falls back to independent generation

This means `voltage` is generated *after* `temperature` (its source), and `voltage_mv` is generated *after* `voltage` (its source). Circular dependencies are rejected at startup.

**Performance note**: When correlations are active, batch/columnar generation is disabled. Rows are generated one at a time to ensure source values are available. For 5000 rows this adds negligible overhead (~0.004 ms/row).

---

## Other Configs Using Correlations

| Config | Correlation types used | Context |
|--------|----------------------|---------|
| [`distributions-correlations.yaml`](../examples/configs/advanced/distributions-correlations.yaml) | Categorical distribution | Combined with per-field distributions (Poisson, LogNormal) |
| [`e-commerce.yaml`](../examples/configs/getting-started/e-commerce.yaml) | Categorical distribution | Multi-schema with FK references |

These demonstrate correlations in realistic scenarios. This showcase isolates the capability for clear demonstration.
