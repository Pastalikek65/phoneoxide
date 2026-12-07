# phoneoxide — Community Launch Posts

Tailored, engineering-first launch posts for **Show HN**, **r/Python**, and **r/rust** grounded strictly in verified measurements from [`benchmarks/results.json`](../benchmarks/results.json) (Windows 11 AMD64, 32 logical cores, Python 3.12.10, `phoneoxide 0.1.0` vs `phonenumbers 9.0.45`).

> **GitHub Social Preview Setup:** Upload `docs/assets/social-preview.png` (`1280×640`) under **Settings → General → Social preview → Edit** before sharing links.

---

## 1. Show HN

**URL:** `https://github.com/Pastalikek65/phoneoxide`

**Title (77 chars):**
```text
Show HN: Phoneoxide – Zero-ReDoS Rust drop-in replacement for phonenumbers
```

**First Comment (post immediately after submission):**
```text
Hi HN — I built phoneoxide (and its standalone pure-Rust crate phoneoxide-core), the third library in the Oxide Series alongside dateoxide and icaloxide. It is a drop-in Rust + PyO3 (abi3-py39) accelerator for Python's `phonenumbers` (Google libphonenumber v9.0.45 metadata) with `#![forbid(unsafe_code)]`.

Install: `pip install phoneoxide` (cp39-abi3 wheels for Linux/macOS/Windows) or `cargo add phoneoxide-core`.

The motivation came from CRM ingestion, telecom normalization, and free-form log extraction pipelines where `phonenumbers` spends most of its time inside CPython's backtracking `re` engine and dynamically importing 300+ generated Python metadata modules.

A few concrete engineering decisions (documented in `docs/adr/`):

1. **Compile-time `.rodata` metadata + verified 22-char ASCII regex subset (ADR-0001).**
   `build.rs` compiles pinned `PhoneNumberMetadata.xml` (245 geo territories + 9 non-geo `001` entities) and `PhoneNumberAlternateFormats.xml` (46 calling codes) into flat `&'static` tables with `u32` possible-length bitmasks and 2,172 deduplicated ASCII patterns. Zero startup XML/protobuf deserialization and zero dynamic `.py` imports.

2. **How isolated RSS benchmarking caught (and fixed) a 3x `regex-automata` memory trap.**
   Our first release build used `regex-automata::meta::Regex` defaults (dense DFA + reverse NFA + 16 KiB per-pattern hybrid cache). Throughput was fast, but isolated subprocess RSS across 50 regions was +8.26 MB (and +16.32 MB across all 245 regions — worse than Python's +3.80 MB!).
   Switching `regex_cache.rs` to a boxed 3-tier engine — (a) 0-byte ASCII literals (`"0"`, `"1"`, `"011"`, `"800"`), (b) compact `onepass::DFA` capped at 4 KiB, and (c) shrunk forward-only `PikeVM` NFA sharing a single `thread_local!` scratch cache across all 2,172 patterns — plus zero-regex ASCII fast paths in `consts.rs` cut:
   - 1st `US` parse from 5.15 ms (+4.29 MB) to **0.073 ms (+1.73 MB)** (27.5x faster than `phonenumbers`'s 2.01 ms / +2.34 MB)
   - 50-country sweep RSS from +8.26 MB to **+3.59 MB** (vs +3.80 MB in `phonenumbers`, 32.8x faster at 9.69 ms vs 317.7 ms)
   - Peak Python heap (`tracemalloc`) across 50 countries to **577.4 KB** vs 1,687.1 KB (2.9x smaller)

3. **Zero backtracking linked in (ADR-0002) + full `PhoneNumberMatcher` & `AsYouTypeFormatter`.**
   `Cargo.toml` excludes `regex-automata`'s `nfa-backtrack` feature at compile time, guaranteeing O(N) execution even on 100 KB adversarial bracket/punctuation payloads. Unlike minimal E.164 parsers, we ported all 4 `PhoneNumberMatcher` `Leniency` levels (including `PhoneNumberAlternateFormats` and Unicode scalar `start`/`end` offsets) and `AsYouTypeFormatter` with keystroke cursor tracking.

Measured on 100,000 unique uncached international numbers across 20 countries (Windows 11, 32 logical cores, Python 3.12.10, `phonenumbers 9.0.45`):
- `parse`: 91.1k/s -> **2.44M/s (26.8x, 1T)** / **5.03M/s (55.3x, Rayon `parse_batch`)**
- `parse + is_valid_number`: 57.3k/s -> **681k/s (11.9x, 1T)** / **4.45M/s (77.6x, zero-PyObject Rayon `validate_batch`)**
- `parse + format_number(E164)`: 89.1k/s -> **1.39M/s (15.6x, 1T)** / **4.04M/s (45.4x, Rayon `format_batch`)**
- `PhoneNumberMatcher` (200 multilingual docs): 22.80 ms -> **1.89 ms (12.1x)**
- Cold import (5-run median): 60.86 ms (+2.32 MB) -> **16.18 ms (+1.53 MB, 3.8x)**

Honest v0.1 non-goals / trade-offs:
- We intentionally excluded `geocoder` (~18.6 MiB), `carrier` (~1.0 MiB), `timezone` (~114 KiB), and `shortnumberinfo` (~210 KiB) from v0.1 so wheels and baseline memory stay small. `docs/migration-guide.md` shows a clean coexistence pattern if you need those lookup tables on validated numbers.
- If a workload touches *all* 245 territories in one process, total Rust+Python RSS reaches +5.73 MB (vs +3.68 MB in `phonenumbers`), trading ~2 MB for 12x–77x throughput and O(N) ReDoS safety.

Verified with 160 Python differential parity/fuzz/ReDoS tests across all 245 geo + 9 non-geo territories, 46 Rust tests (`proptest`), `mypy --strict`, and `mypy.stubtest`. Reproduce benchmarks with `python benchmarks/bench.py`. Happy to discuss libphonenumber quirks or `regex-automata` memory tuning!
```

---

## 2. r/Python

**Title:**
```text
Case Study: Building phoneoxide, a zero-ReDoS Rust + PyO3 drop-in accelerator for Python's phonenumbers (up to 77.6x faster, 2.9x smaller Python heap)
```

**Body:**
```markdown
If you normalize, validate, or extract phone numbers at scale in Python with `phonenumbers`, you run into three structural limits:

1. **Per-call CPython + backtracking `re` overhead:** Parsing and validating 100,000 unique international numbers takes ~1.75 seconds single-threaded (~57k/s) and locks the GIL.
2. **Dynamic module sprawl & Python heap:** Loading metadata for 50 countries pulls dozens of generated `.py` modules onto the Python heap (`1,687 KB` `tracemalloc`, `317.7 ms`).
3. **Untrusted text risk:** Feeding arbitrary CRM notes or log lines into `PhoneNumberMatcher` relies on backtracking regexes with nested quantifiers.

We built [**phoneoxide**](https://github.com/Pastalikek65/phoneoxide) (`pip install phoneoxide`) — the third library in the [Oxide Series](https://github.com/Pastalikek65/phoneoxide#oxide-ecosystem-rust-powered-python-accelerators) alongside `dateoxide` and `icaloxide` — as a drop-in Rust + PyO3 (`cp39-abi3`) replacement verified differentially against `phonenumbers==9.0.45` across all **245 geographic territories and 9 non-geographic entities**.

### Measured Benchmarks (100,000 Unique Uncached International Numbers, 20 Countries)

Measured on Windows 11 (32 logical cores), Python 3.12.10, `phoneoxide 0.1.0` (`--release`) vs `phonenumbers 9.0.45` ([`benchmarks/bench.py`](https://github.com/Pastalikek65/phoneoxide/blob/main/benchmarks/bench.py)):

| Workload | `phonenumbers` (1T) | `phoneoxide` (1T) | `phoneoxide` Rayon Batch (MT) |
| :--- | ---: | ---: | ---: |
| **`parse`** | 91,072 /s | **2,444,432 /s** (26.8x) | **5,033,118 /s** (55.3x) |
| **`parse` + `is_valid_number`** | 57,269 /s | **681,397 /s** (11.9x) | **4,445,235 /s** (77.6x) |
| **`parse` + `format_number(E164)`** | 89,088 /s | **1,393,897 /s** (15.6x) | **4,043,819 /s** (45.4x) |
| **`PhoneNumberMatcher` (200 multilingual docs)** | 22.80 ms | **1.89 ms** (12.1x) | — |

Isolated subprocess startup & memory (`psutil` RSS + `tracemalloc`):

- **Cold import (median 5 runs):** `60.86 ms` (`+2.32 MB`) → **`16.18 ms` (`+1.53 MB`)** (**3.8x faster, 1.5x less RAM**)
- **1st parse (`US`):** `2.010 ms` (`+2.34 MB`) → **`0.073 ms` (`+1.73 MB`)** (**27.5x faster, 1.4x less RAM**)
- **50-country diverse sweep:** `317.70 ms` (`+3.80 MB`) → **`9.69 ms` (`+3.59 MB`)** (**32.8x faster**)
- **Peak Python heap (50 countries):** `1,687.1 KB` → **`577.4 KB`** (**2.9x smaller**)
- **100,000 unique inputs stress:** **`-0.27 MB` steady-state RSS delta** (zero memory leak)

### Drop-in usage + zero-PyObject Rayon batching

```python
# 1. Drop-in replacement — zero rewrite needed
import phoneoxide as phonenumbers
from phoneoxide import Leniency, PhoneNumberFormat, PhoneNumberMatcher

num = phonenumbers.parse("+1 (650) 253-0000", None)
assert phonenumbers.is_valid_number(num)
assert phonenumbers.format_number(num, PhoneNumberFormat.E164) == "+16502530000"

# 2. Upgrade hot ETL loops to GIL-free Rayon batching (zero PhoneNumber PyObject allocations!)
flags = phonenumbers.validate_batch(raw_strings, region="US")
e164s = phonenumbers.normalize_e164_batch(raw_strings, region="US", on_error="none")
```

### Exact Python parity & typing details
- Mutable unhashable `PhoneNumber` (`__hash__ is None`, `italian_leading_zero` `None == False`, `__repr__` omitting `raw_input`, `copy`/`deepcopy`/`pickle`), immutable hashable `FrozenPhoneNumber`, `NumberParseException` (`error_type` codes `0..4`), all 6 integer enum classes, `PhoneNumberMatcher` (all 4 `Leniency` levels with exact Unicode codepoint `start`/`end` indices), and `AsYouTypeFormatter`.
- Ships `py.typed` and `.pyi` stubs verified with both `mypy --strict` and `python -m mypy.stubtest` in CI across Python 3.9–3.14.

### Honest v0.1 scope boundaries
`phoneoxide` v0.1 intentionally omits `geocoder` (~18.6 MiB), `carrier` (~1.0 MiB), `timezone` (~114 KiB), and `shortnumberinfo` (~210 KiB) to keep wheels and baseline memory lean. If you need those lookup tables, [`docs/migration-guide.md`](https://github.com/Pastalikek65/phoneoxide/blob/main/docs/migration-guide.md) shows how to filter/normalize in `phoneoxide` and pass only valid numbers to `phonenumbers.geocoder`/`carrier`/`timezone`.

Full ADRs live in `docs/adr/` and all 160 differential/Hypothesis/ReDoS tests live in `tests/`. Curious what phone-number edge cases (carrier codes, vanity numbers, weird CRM text) bite your pipelines today!
```

---

## 3. r/rust

**Title:**
```text
Compiling libphonenumber XML into static .rodata + cutting regex-automata RSS by 3x with a boxed 3-tier engine (phoneoxide-core)
```

**Body:**
```markdown
We just built [**phoneoxide-core**](https://github.com/Pastalikek65/phoneoxide) (`#![forbid(unsafe_code)]`, dual MIT/Apache-2.0, `--no-default-features` drops `rayon`) — a pure-Rust, zero-backtracking implementation of Google `libphonenumber` (`v9.0.45`) including `PhoneNumberMatcher` (all 4 `Leniency` levels + `PhoneNumberAlternateFormats`) and `AsYouTypeFormatter`, also powering the `phoneoxide` Python `abi3-py39` wheel via PyO3.

One Rust systems lesson from benchmarking it feels especially worth sharing with r/rust: **how `regex-automata::meta::Regex` defaults can quietly cost 15+ MB of RSS on thousands of tiny patterns — and how a 3-tier boxed engine fixed it.**

### 1. Static XML-to-`.rodata` compilation (`build.rs`)
Rather than deserializing protobuf/JSON/postcard metadata at startup, `build.rs` parses pinned `PhoneNumberMetadata.xml` (245 geo + 9 non-geo territories) and `PhoneNumberAlternateFormats.xml` (46 calling codes) with `quick-xml` and emits flat `&'static` tables (`$OUT_DIR/metadata_gen.rs`):
- Sorted `REGION_INDEX`, `COUNTRY_CODE_INDEX` (`mainCountryForCode` first), `NON_GEO_INDEX`, `ALT_FORMATS_INDEX` for O(log N) binary-search lookups.
- `possibleLengths` (`national` and `localOnly`) packed into `u32` bitmasks (`(mask & (1u32 << len)) != 0`) so impossible lengths reject before any automaton runs.
- Build-time assertion verifying all **2,172 deduplicated metadata patterns** stay strictly inside a 22-character pure-ASCII alphabet with zero lookarounds, zero backreferences, and zero non-ASCII constructs.

### 2. Structurally zero backtracking (`nfa-backtrack` excluded)
`Cargo.toml` pulls `regex-automata` with `default-features = false` and **excludes `nfa-backtrack`** completely, guaranteeing linear-time O(N) execution even on 100 KB ReDoS bracket/punctuation bombs.

### 3. The `regex-automata` RSS trap we caught in isolated benchmarks
Our first `regex_cache.rs` compiled each lazy pattern into a `regex_automata::meta::Regex` with default dense DFA + reverse NFA + 16 KiB hybrid cache + per-pattern `Pool<Cache>`. It was fast, but isolated subprocess `psutil` measurements showed:
- 1st `US` parse: `5.15 ms` / `+4.29 MB` RSS
- 50-country sweep: `+8.26 MB` RSS (worse than Python `phonenumbers`'s `+3.80 MB`!)
- All 245 territories: `+16.32 MB` RSS

Replacing per-pattern `MetaRegex` with a compact boxed 3-tier engine (`regex_cache.rs`):
1. **Pure ASCII digit literals** (`"0"`, `"1"`, `"00"`, `"011"`, `"800"`, etc.) → **0 bytes heap**, `starts_with` / `==`.
2. **Compact boxed `onepass::DFA`** (`size_limit = 4 KiB`, `byte_classes(true)`) → single-pass O(N) anchored DFA supporting both matching and `$1..$9` captures.
3. **Shrunk forward-only `PikeVM` NFA** (`unicode(false)`, `utf8(false)`, `shrink(true)`) → O(N) fallback with zero dense DFA and zero reverse NFA.
4. **Single `thread_local!` `ThreadScratch`** (`pikevm::Cache` + `onepass::Cache`) shared across all 2,172 patterns + stack-allocated capture slots (`search_slots` / `try_search_slots`, zero heap `Captures` allocation per match).

Resulting before → after on the exact same machine (Windows 11, 32c, `--release`):
- **1st `US` parse:** `5.15 ms (+4.29 MB)` → **`0.073 ms (+1.73 MB)`** (**70x faster**)
- **50-country sweep RSS:** `+8.26 MB` → **`+3.59 MB`** (below Python's `+3.80 MB`, **32.8x faster**)
- **245-region sweep RSS:** `+16.32 MB` → **`+5.73 MB`** (**2.85x lower**)
- **100k unique `parse` throughput (via PyO3):** `1.63M/s` → **`2.44M/s` (1T)** / **`5.03M/s` (Rayon MT)**
- **Unit test compiling & exercising all 2,172 patterns:** `1.41s` → **`0.33s`** (4.3x faster)

### Pure Rust usage

```rust
use phoneoxide_core::{
    format_number, is_valid_number, parse, Leniency, PhoneNumberFormat, PhoneNumberMatcher,
};

let num = parse("+54 9 11 2345 6789", None)?;
assert!(is_valid_number(&num));
assert_eq!(format_number(&num, PhoneNumberFormat::National), "011 15-2345-6789");

let hits: Vec<_> =
    PhoneNumberMatcher::new("Call +1 650-253-0000", Some("US"), Leniency::Valid, 65_535, 1)
        .collect();
```

`phoneoxide` joins [`dateoxide`](https://github.com/Pastalikek65/dateoxide) (`dateoxide-core`) and [`icaloxide`](https://github.com/Pastalikek65/icaloxide) (`icaloxide-core` / `icaloxide-rrule`) in the Oxide Series. All 3 ADRs live in `docs/adr/`, Criterion micro-benchmarks in `crates/phoneoxide-core/benches/parse_bench.rs`, and `proptest` suites in `crates/phoneoxide-core/tests/proptest_core.rs`. Feedback on the `regex_cache` architecture and `phoneoxide-core` API is very welcome!
```
