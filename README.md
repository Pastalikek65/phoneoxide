# phoneoxide

[![CI](https://github.com/Pastalikek65/phoneoxide/actions/workflows/ci.yml/badge.svg)](https://github.com/Pastalikek65/phoneoxide/actions/workflows/ci.yml)
[![GitHub release](https://img.shields.io/github/v/release/Pastalikek65/phoneoxide?label=release)](https://github.com/Pastalikek65/phoneoxide/releases)
[![Python 3.9–3.14](https://img.shields.io/badge/python-3.9%20%7C%203.10%20%7C%203.11%20%7C%203.12%20%7C%203.13%20%7C%203.14-3776ab.svg)](pyproject.toml)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-ea580c.svg)](Cargo.toml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

**Zero-ReDoS, low-memory phone number parser, validator, formatter, and matcher written in Rust — a drop-in accelerator for Python's [`phonenumbers`](https://github.com/daviddrysdale/python-phonenumbers).**

```bash
# Python — build & install from source with maturin (requires Rust 1.88+)
git clone https://github.com/Pastalikek65/phoneoxide.git
cd phoneoxide
pip install maturin && maturin develop --release

# Pure Rust crate directly from GitHub (zero Python dependencies)
cargo add --git https://github.com/Pastalikek65/phoneoxide phoneoxide-core
```

`phoneoxide` compiles Google's `libphonenumber` (`v9.0.45`) XML metadata directly into flat `.rodata` static tables at build time and executes all pattern matching over linear-time finite automata (`regex-automata` with `nfa-backtrack` excluded at the Cargo feature level), exposed to Python via **PyO3 (`abi3-py39`) + maturin** with `#![forbid(unsafe_code)]`.

- **11.9x – 26.8x faster** uncached single-threaded `parse` / `validate` / `format` across **100,000 unique international numbers** (20 countries) — and **45.4x – 77.6x faster** with GIL-free Rayon batch APIs (**5.03M parses/s**, **4.45M validations/s**, **4.04M E.164 formats/s**)
- **3.8x faster cold import & 27.5x faster 1st parse** (`16.18 ms` / `+1.53 MB` RSS cold import vs `60.86 ms` / `+2.32 MB`; `0.073 ms` 1st parse vs `2.010 ms`; **2.9x smaller peak Python heap** at `577.4 KB` vs `1,687.1 KB` across 50 countries, with **zero steady-state leak** over 100k unique inputs)
- **Zero ReDoS by construction** — linear-time automata only (zero backtracking regex engine linked in) and **12.1x faster `PhoneNumberMatcher`** on multilingual text
- **160 Python tests + 46 Rust tests + `mypy --strict` + `mypy.stubtest` passing cleanly** — exhaustive differential parity against `phonenumbers==9.0.45` across all **245 geographic territories + 9 non-geo `001` entities**, all 4 `PhoneNumberFormat` outputs, all 4 `PhoneNumberMatcher` `Leniency` levels (with Unicode codepoint `start`/`end` indices and `PhoneNumberAlternateFormats`), keystroke-by-keystroke `AsYouTypeFormatter` cursor tracking, Hypothesis + `proptest` fuzzing, and 100 KB ReDoS bounds
- **Complete core drop-in parity**: `parse`, `is_valid_number*`, `is_possible_number*`, `format_number`, `format_in_original_format`, `format_out_of_country_*`, `format_number_for_mobile_dialing`, `format_national_number_with_*carrier_code`, `number_type`, `region_code_for_*`, `country_code_for_*`, `is_number_match`, `PhoneNumberMatcher`, `AsYouTypeFormatter`, mutable `PhoneNumber`, immutable hashable `FrozenPhoneNumber`, `NumberParseException`, and all 6 integer enum classes

---

## Benchmarks

<p align="center">
  <img src="https://raw.githubusercontent.com/Pastalikek65/phoneoxide/main/docs/assets/benchmark-speed.svg" alt="phoneoxide vs phonenumbers throughput benchmark (ops/sec, log scale)" width="100%" />
</p>
<p align="center">
  <img src="https://raw.githubusercontent.com/Pastalikek65/phoneoxide/main/docs/assets/benchmark-memory.svg" alt="phoneoxide vs phonenumbers isolated subprocess RSS memory lifecycle" width="100%" />
</p>

Measured in release mode (`maturin develop --release`) with [`benchmarks/bench.py`](benchmarks/bench.py) on **Windows 11 (AMD64)** (32 logical cores), Python `3.12.10`, comparing **`phoneoxide 0.1.0`** against **`phonenumbers 9.0.45`** across **100,000 unique non-repeating international numbers** (20 countries, zero caching) and isolated subprocess `psutil` RSS + `tracemalloc` snapshots. See [`benchmarks/RESULTS.md`](benchmarks/RESULTS.md) and [`benchmarks/results.json`](benchmarks/results.json).

### Isolated Subprocess Startup, RSS Lifecycle & Python Heap

| Lifecycle Stage | `phonenumbers 9.0.45` | `phoneoxide 0.1.0` | Difference |
| :--- | ---: | ---: | ---: |
| **Cold import** *(median 5 runs)* | 60.86 ms (`+2.32 MB` RSS) | **16.18 ms** (`+1.53 MB` RSS) | **3.8x faster**, **1.5x less RAM** |
| **1st parse (`US`)** | 2.010 ms (`+2.34 MB` RSS) | **0.073 ms** (`+1.73 MB` RSS) | **27.5x faster**, **1.4x less RAM** |
| **50-country diverse sweep** | 317.70 ms (`+3.80 MB` RSS) | **9.69 ms** (`+3.59 MB` RSS) | **32.8x faster**, lower RSS |
| **100,000 unique stress** | 6,927.0 ms (`+1.98 MB` RSS) | **1,839.5 ms** (`+3.32 MB` RSS) | **-0.27 MB steady-state delta (zero leak)** |
| **Peak Python heap (`tracemalloc`, 50 countries)** | 1,687.1 KB | **577.4 KB** | **2.9x smaller** |

### Uncached Throughput (`100,000` Unique International Numbers, 20 Countries)

| Workload | `phonenumbers` *(1T)* | `phoneoxide` *(1T)* | `phoneoxide` Batch *(Rayon MT)* |
| :--- | ---: | ---: | ---: |
| **`parse`** | 91,071.5 /s | **2,444,431.9 /s** *(26.8x)* | **5,033,117.9 /s** *(55.3x)* |
| **`parse` + `is_valid_number`** | 57,269.1 /s | **681,396.6 /s** *(11.9x)* | **4,445,234.7 /s** *(77.6x)* |
| **`parse` + `format_number(E164)`** | 89,088.1 /s | **1,393,897.2 /s** *(15.6x)* | **4,043,818.8 /s** *(45.4x)* |

### Text Extraction (`PhoneNumberMatcher`) & ReDoS Resilience

| Workload | `phonenumbers 9.0.45` | `phoneoxide 0.1.0` | Speedup |
| :--- | ---: | ---: | ---: |
| **`PhoneNumberMatcher` (200 multilingual CRM/log docs)** | 22.80 ms (8,770.9 docs/s) | **1.89 ms** (105,803.3 docs/s) | **12.1x** |
| **ReDoS adversarial payload suite** | 26.41 ms | **5.00 ms** | **5.3x** |

Reproduce locally:
```bash
maturin develop --release
python benchmarks/bench.py
```

---

## Quick Start (Python)

### 1-Line Drop-In Replacement for `phonenumbers`

```python
import phoneoxide as phonenumbers
from phoneoxide import (
    FrozenPhoneNumber,
    NumberParseException,
    PhoneNumberFormat,
    PhoneNumberType,
)

num = phonenumbers.parse("+1 (650) 253-0000 ext. 123", None)
assert phonenumbers.is_valid_number(num) is True
assert phonenumbers.region_code_for_number(num) == "US"
assert phonenumbers.number_type(num) == PhoneNumberType.FIXED_LINE_OR_MOBILE
assert phonenumbers.format_number(num, PhoneNumberFormat.E164) == "+16502530000"
assert phonenumbers.format_number(num, PhoneNumberFormat.INTERNATIONAL) == "+1 650-253-0000 ext. 123"
assert phonenumbers.format_number(num, PhoneNumberFormat.NATIONAL) == "(650) 253-0000 ext. 123"
assert phonenumbers.format_number(num, PhoneNumberFormat.RFC3966) == "tel:+1-650-253-0000;ext=123"

# Hashable immutable numbers for dict keys / sets
seen = {FrozenPhoneNumber(num)}
assert FrozenPhoneNumber(num) == num

# Exact upstream error_type codes (0..4)
try:
    phonenumbers.parse("not-a-phone", "US")
except NumberParseException as exc:
    assert exc.error_type == NumberParseException.NOT_A_NUMBER
```

### GIL-Free Rayon Batch APIs (Zero Intermediate `PhoneNumber` Objects on Raw Strings)

```python
import phoneoxide
from phoneoxide import PhoneNumberFormat

raw_phones = ["+1 (650) 253-0000", "0532 123 45 67", None, "invalid", "+44 20 7946 0000"]

# 4.45M/s validation directly on strings without allocating Python PhoneNumber objects
flags = phoneoxide.validate_batch(raw_phones, region="TR")
# [True, True, False, False, True]

# 4.04M/s bulk E.164 normalization (on_error: "none" | "original" | "raise")
e164s = phoneoxide.normalize_e164_batch(raw_phones, region="TR", on_error="none")
# ['+16502530000', '+905321234567', None, None, '+442079460000']

# Format raw strings or PhoneNumber / FrozenPhoneNumber instances into any format
formatted = phoneoxide.format_batch(
    raw_phones, PhoneNumberFormat.INTERNATIONAL, region="TR", on_error="original"
)

# 5.03M/s parallel parsing into PhoneNumber objects
parsed = phoneoxide.parse_batch(raw_phones, region="TR", keep_raw_input=False, on_error="none")
```

### Free-Form Text Extraction (`PhoneNumberMatcher`) & Incremental `AsYouTypeFormatter`

```python
from phoneoxide import AsYouTypeFormatter, Leniency, PhoneNumberFormat, PhoneNumberMatcher, format_number

text = "Çağrı merkezi: +90 532 123 45 67 veya 2026-12-07 14:30 (not a phone)"
for match in PhoneNumberMatcher(text, "TR", leniency=Leniency.VALID):
    assert text[match.start : match.end] == match.raw_string  # exact Unicode codepoint offsets
    print(match.start, match.end, format_number(match.number, PhoneNumberFormat.E164))
# 15 32 +905321234567

aytf = AsYouTypeFormatter("US")
for ch in "6502530000":
    out = aytf.input_digit(ch, remember_position=(ch == "5"))
print(out, "cursor:", aytf.get_remembered_position())
# (650) 253-0000 cursor: 8
```

---

## Standalone Rust Usage (`phoneoxide-core`)

`phoneoxide-core` has zero Python dependencies (and supports `--no-default-features` to drop `rayon` cleanly):

```rust
use phoneoxide_core::{
    format_number, is_valid_number, parse, validate_strings_batch,
    AsYouTypeFormatter, Leniency, PhoneNumberFormat, PhoneNumberMatcher,
};

let num = parse("+90 532 123 45 67", None)?;
assert!(is_valid_number(&num));
assert_eq!(format_number(&num, PhoneNumberFormat::E164), "+905321234567");

let valid = validate_strings_batch(&[Some("+1 650 253 0000"), Some("bad"), None], Some("US"));
assert_eq!(valid, vec![true, false, false]);

let matches: Vec<_> =
    PhoneNumberMatcher::new("Call +1 650-253-0000 today", Some("US"), Leniency::Valid, 65_535, 1)
        .collect();
assert_eq!(matches[0].raw_string, "+1 650-253-0000");

let mut aytf = AsYouTypeFormatter::new("US");
for ch in "6502530000".chars() {
    let _ = aytf.input_digit(ch);
}
```

---

## v0.1 Scope & Non-Goals

To keep binary size, cold-import latency, and baseline memory minimal, `phoneoxide` `v0.1.0` focuses on the core `PhoneNumberUtil`, `PhoneNumberMatcher`, and `AsYouTypeFormatter` hot paths and intentionally excludes four large optional companion datasets:

| Upstream Module | Status in `v0.1.0` | Footprint / Rationale |
| :--- | :--- | :--- |
| Core `parse`, `is_valid_number*`, `is_possible_number*`, `format_*`, `number_type`, `region_code_*`, `is_number_match`, `example_number*`, `PhoneNumberMatcher`, `AsYouTypeFormatter` | **Supported (1:1 drop-in)** | All 245 geo territories + 9 non-geo `001` entities + 46 alternate-format calling codes (`libphonenumber v9.0.45`) |
| `phonenumbers.geocoder` | **Not in v0.1** | ~18.6 MiB across 34 languages (~90% of upstream package size) |
| `phonenumbers.carrier` | **Not in v0.1** | ~1.0 MiB across 11 languages |
| `phonenumbers.timezone` | **Not in v0.1** | ~114 KiB (3,240 prefix-to-TZID mappings) |
| `phonenumbers.shortnumberinfo` | **Not in v0.1** | ~210 KiB (1,305 emergency/short-code regexes) |

If your service needs `geocoder`, `carrier`, `timezone`, or `shortnumberinfo` on a subset of numbers, keep `phonenumbers` installed and run bulk parsing, validation, and E.164 normalization through `phoneoxide` first — see [`docs/migration-guide.md`](docs/migration-guide.md) for a side-by-side bridge pattern.

---

## Architecture: Why Is It Fast, Lean, and ReDoS-Free?

1. **Compile-Time Static `.rodata` Metadata (`build.rs` → `metadata.rs`):** Vendored `PhoneNumberMetadata.xml` and `PhoneNumberAlternateFormats.xml` (`v9.0.45`) are compiled at build time into flat `&'static` tables (`TERRITORIES`, sorted `REGION_INDEX` / `COUNTRY_CODE_INDEX` / `NON_GEO_INDEX` / `ALT_FORMATS_INDEX`, `u32` possible-length bitmasks, and deduplicated `PATTERNS`). Zero startup deserialization, zero dynamic `.py` module imports.
2. **Compact 3-Tier Linear-Time Automaton Cache (`regex_cache.rs`):** Every metadata pattern is verified at build time to use a strict 22-character pure-ASCII alphabet with zero lookarounds or backreferences. On first touch, each pattern compiles lazily into the leanest O(N) engine: (a) **0-byte ASCII literal** (`"0"`, `"1"`, `"011"`, `"800"`), (b) **compact boxed `onepass::DFA`** (`<= 4 KiB` budget, byte classes enabled), or (c) **shrunk forward-only `PikeVM` NFA** — backed by a single `thread_local!` scratch cache shared across all 2,172 patterns (zero dense DFAs, zero per-pattern pools, zero backtracking).
3. **Structurally Zero-Backtracking Engine + ASCII Fast Paths (`consts.rs`, `parser.rs`, `matcher.rs`):** `regex-automata` excludes `nfa-backtrack` at the Cargo feature level. ASCII fast paths handle normalization, viability, and extension-trigger screening in O(N) bytes without touching Unicode tables unless non-ASCII characters appear.
4. **GIL-Free Rayon Batching & Strict Typing (`crates/phoneoxide-py`, `python/phoneoxide/`):** Batch APIs release the GIL via `py.allow_threads`, keep batches `< 256` sequential to avoid thread-pool overhead, and fan out across cores at `>= 256` — with `py.typed` stubs verified in CI via `mypy --strict` and `mypy.stubtest`.

### Documentation & Architecture Decision Records

- [Migration Guide (`phonenumbers` → `phoneoxide`)](docs/migration-guide.md)
- [Benchmark Report (`benchmarks/RESULTS.md`)](benchmarks/RESULTS.md)
- [ADR-0001: Compile-Time Static Metadata Tables and Lazy ASCII `regex-automata`](docs/adr/0001-compile-time-static-metadata-and-lazy-ascii-automata.md)
- [ADR-0002: Linear-Time ReDoS-Free Parsing, Formatting, and `PhoneNumberMatcher` Architecture](docs/adr/0002-linear-time-redos-free-parsing-and-matcher-architecture.md)
- [ADR-0003: PyO3 `abi3-py39` Drop-In Parity Layer and GIL-Free Rayon Batch APIs](docs/adr/0003-pyo3-abi3-drop-in-parity-and-gil-free-rayon-batch-api.md)
- [Changelog](CHANGELOG.md)

---

## Oxide Ecosystem (Rust-Powered Python Accelerators)

`phoneoxide` is part of the **Oxide Series** — drop-in Rust + PyO3 (`abi3`) replacements for CPU- and memory-bound Python libraries with zero runtime regressions and verifiable differential test suites:

| Library | Replaces | Highlights | Status |
| :--- | :--- | :--- | :--- |
| **[`dateoxide`](https://github.com/Pastalikek65/dateoxide)** | `dateparser` | 45x–7,200x faster (1T) / 30,711x (Rayon), 205 languages, zero ReDoS, embedded Umm al-Qura Hijri | [PyPI](https://pypi.org/project/dateoxide/) · [crates.io](https://crates.io/crates/dateoxide-core) |
| **[`icaloxide`](https://github.com/Pastalikek65/icaloxide)** | `icalendar` + `recurring-ical-events` | 66x–613x faster parsing & RRULE queries, 64.6% lower RSS, arena AST, SIMD unfolding, embedded IANA TZDB | Beta (`v0.10.0`) |
| **[`phoneoxide`](https://github.com/Pastalikek65/phoneoxide)** *(this repo)* | `phonenumbers` | 11.9x–26.8x faster (1T) / 45.4x–77.6x (Rayon, up to 5.03M/s), 2.9x smaller Python heap, zero ReDoS, 245+9 regions | Beta (`v0.1.0`) |

---

## Development & Publishing

```bash
# Rust checks, tests & Criterion micro-benchmark build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p phoneoxide-core
cargo test -p phoneoxide-core --no-default-features
cargo bench -p phoneoxide-core --no-run

# Build & install release Python extension locally (cp39-abi3)
PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 maturin develop --release

# Lint, strict type-check, stubtest, differential parity tests & live benchmarks
ruff check python tests benchmarks
mypy --strict python/phoneoxide
python -m mypy.stubtest --ignore-disjoint-bases phoneoxide._phoneoxide
python -m mypy.stubtest --ignore-disjoint-bases phoneoxide
pytest -v
python benchmarks/bench.py
```

---

## License & Attribution

Dual-licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.

Phone numbering metadata (`PhoneNumberMetadata.xml` and `PhoneNumberAlternateFormats.xml`, `v9.0.45`) and algorithmic test behavior are derived from Google's [`libphonenumber`](https://github.com/google/libphonenumber) and [`python-phonenumbers`](https://github.com/daviddrysdale/python-phonenumbers) under the Apache License, Version 2.0. See [`NOTICE`](NOTICE) for full attribution details.
