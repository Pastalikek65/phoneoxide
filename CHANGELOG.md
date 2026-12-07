# Changelog

All notable changes to `phoneoxide` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-07

### Added

- **Compile-Time Metadata & Linear-Time Automata Engine (`phoneoxide-core`)**:
  - `#![forbid(unsafe_code)]` Rust implementation built directly against vendored Google `libphonenumber` `v9.0.45` XML metadata (`PhoneNumberMetadata.xml` covering 245 geographic territories and 9 non-geographic `001` entities, plus `PhoneNumberAlternateFormats.xml`).
  - Build-time XML compiler (`build.rs`) generating static `const` tables into `OUT_DIR` with binary-search region and calling-code lookup, requiring zero runtime file I/O and minimal baseline memory.
  - Guaranteed linear-time $O(N)$ pattern matching via `regex-automata` (explicitly excluding backtracking NFA engines): a lazy, lock-free `OnceLock`-indexed 3-tier metadata engine (`regex_cache`: zero-heap ASCII digit literals, compact `onepass::DFA`, and shrunk forward-only `PikeVM` sharing `thread_local!` scratch) paired with zero-regex O(N) ASCII fast paths and bounded `meta::Regex` Unicode fallbacks, eliminating catastrophic backtracking (ReDoS) across parsing, validation, formatting, extraction, and as-you-type formatting.
  - Complete `PhoneNumberUtil` parity: RFC 3966 `tel:` URI parsing (`;phone-context=`, `;isub=`, `;ext=`), alpha/vanity conversion, Unicode decimal digit normalization, national prefix & transform rule handling, Italian leading zeros, domestic carrier codes, all 5 `NumberParseError` codes, `is_valid_number`, `is_valid_number_for_region`, `is_possible_number*`, `number_type`, `is_number_match` (all 5 `MatchType` variants), `truncate_too_long_number`, `length_of_geographical_area_code`, `length_of_national_destination_code`, and all 7 formatting routines (`E164`, `INTERNATIONAL`, `NATIONAL`, `RFC3966`, original format, out-of-country, mobile dialing, and carrier-code formatting).
  - Streaming `PhoneNumberMatcher` supporting all 4 `Leniency` levels (`POSSIBLE`, `VALID`, `STRICT_GROUPING`, `EXACT_GROUPING`), alternate format matching, `max_tries`, and exact Python Unicode codepoint (`char`) `start`/`end` offsets.
  - Stateful `AsYouTypeFormatter` with keystroke-by-keystroke `input_digit`, `clear`, and `get_remembered_position` cursor tracking.
  - Parallel batch helpers (`parse_batch`, `parse_batch_lenient`, `parse_batch_strict`, `validate_strings_batch`, `validate_numbers_batch`, `format_strings_batch`, `format_numbers_batch`) behind the default `rayon` Cargo feature, with clean sequential fallback under `--no-default-features`.
- **Python Drop-In Bindings & Strict Typing (`phoneoxide-py`, `phoneoxide`)**:
  - `abi3-py39` PyO3 extension targeting Python `3.9+` with 1:1 top-level drop-in parity (`import phoneoxide as phonenumbers`) across `PhoneNumber`, `FrozenPhoneNumber`, `PhoneNumberMatch`, `PhoneNumberMatcher`, `AsYouTypeFormatter`, `NumberParseException`, all 6 enum classes (`PhoneNumberFormat`, `PhoneNumberType`, `ValidationResult`, `MatchType`, `CountryCodeSource`, `Leniency`), metadata constants, and all 44 core functions.
  - GIL-free Rayon-accelerated batch APIs (`parse_batch`, `validate_batch`, `format_batch`, `normalize_e164_batch`) with raw-string fast paths avoiding intermediate Python `PhoneNumber` allocations and explicit `on_error` handling (`"none"`, `"original"`, `"raise"`).
  - Full `copy`, `deepcopy`, and `pickle` support on `PhoneNumber`, `FrozenPhoneNumber`, and `NumberParseException`.
  - PEP 561 `py.typed` marker and complete `.pyi` stubs verified under `mypy --strict` and `mypy.stubtest`.
- **Architecture, Verification & Packaging**:
  - Three Architecture Decision Records in `docs/adr/` covering compile-time static metadata, linear-time ReDoS-free automata, and PyO3 `abi3-py39` / GIL-free Rayon batching, plus `docs/migration-guide.md`.
  - Comprehensive Python differential test suite (`tests/`) verifying parity against `phonenumbers==9.0.45` across all 245 geographic territories, 9 non-geographic entities, edge cases, `PhoneNumberMatcher`, `AsYouTypeFormatter`, deterministic Hypothesis fuzzing, and 10 KB–100 KB ReDoS time-bound tests, alongside Rust `proptest` fuzzing in `crates/phoneoxide-core/tests/proptest_core.rs`.
  - Isolated-subprocess benchmark harness (`benchmarks/bench.py`), dual MIT / Apache-2.0 licensing (`LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`), and GitHub Actions CI & cross-platform `abi3` wheel release workflows.

### Scope Notes

- `v0.1.0` targets the core `phonenumbers` API only. Optional offline lookup databases (`geocoder`, `carrier`, `timezone`, and `shortnumberinfo`) are intentionally omitted to keep wheel size, cold-import time, and baseline RSS small; see [docs/migration-guide.md](docs/migration-guide.md) for side-by-side coexistence with `phonenumbers`.
