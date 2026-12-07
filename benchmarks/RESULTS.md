# phoneoxide Benchmark Results

Measured in release mode (`maturin develop --release`) on **Windows 11 (AMD64)** (32 logical cores, Python `3.12.10`), comparing **`phoneoxide 0.1.0`** against **`phonenumbers 9.0.45`** using unique non-repeating international numbers across 20 countries (zero caching) and isolated subprocess `psutil` RSS + `tracemalloc` snapshots.

## Isolated Subprocess Startup, RSS Lifecycle & Python Heap

| Lifecycle Stage | `phonenumbers 9.0.45` | `phoneoxide 0.1.0` | Difference |
| :--- | ---: | ---: | ---: |
| **Cold import** *(median 5 runs)* | 60.86 ms (`+2.32 MB` RSS) | **16.18 ms** (`+1.53 MB` RSS) | **3.8x faster** |
| **1st parse (`US`)** | 2.010 ms (`+2.34 MB` RSS) | **0.073 ms** (`+1.73 MB` RSS) | **27.5x faster** |
| **50-country diverse sweep** | 317.70 ms (`+3.80 MB` RSS) | **9.69 ms** (`+3.59 MB` RSS) | **32.8x faster** |
| **100,000 unique stress** | `+1.98 MB` RSS (6,927.0 ms) | **`+3.32 MB` RSS** (1,839.5 ms) | **-0.27 MB steady-state delta** |
| **Peak Python heap (`tracemalloc`, 50 countries)** | 1,687.1 KB | **577.4 KB** | **2.9x smaller** |

## Uncached Throughput (`100,000` Unique International Numbers, 20 Countries)

| Workload | `phonenumbers` *(1T)* | `phoneoxide` *(1T)* | `phoneoxide` Batch *(Rayon MT)* |
| :--- | ---: | ---: | ---: |
| **`parse`** | 91,071.5 /s | **2,444,431.9 /s** *(26.8x)* | **5,033,117.9 /s** *(55.3x)* |
| **`parse` + `is_valid_number`** | 57,269.1 /s | **681,396.6 /s** *(11.9x)* | **4,445,234.7 /s** *(77.6x)* |
| **`parse` + `format_number(E164)`** | 89,088.1 /s | **1,393,897.2 /s** *(15.6x)* | **4,043,818.8 /s** *(45.4x)* |

## Text Extraction (`PhoneNumberMatcher`) & ReDoS Resilience

| Workload | `phonenumbers 9.0.45` | `phoneoxide 0.1.0` | Speedup |
| :--- | ---: | ---: | ---: |
| **`PhoneNumberMatcher` (200 multilingual CRM/log docs)** | 22.80 ms (8,770.9 docs/s) | **1.89 ms** (105,803.3 docs/s) | **12.1x** |
| **ReDoS adversarial payload suite** | 26.41 ms | **5.00 ms** | **5.3x** |

## Reproduce

```bash
maturin develop --release
python benchmarks/bench.py
```
