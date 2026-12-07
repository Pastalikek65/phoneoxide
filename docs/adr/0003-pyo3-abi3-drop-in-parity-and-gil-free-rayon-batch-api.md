# ADR-0003: PyO3 `abi3-py39` Drop-In Parity Layer and GIL-Free Rayon Batch APIs

- **Status:** Accepted
- **Date:** 2026-12-07
- **Crate / Modules:** `crates/phoneoxide-py/src/{lib.rs, exceptions.rs, types.rs, functions.rs, batch.rs}`, `python/phoneoxide/{__init__.py, _exceptions.py, _phoneoxide.pyi, py.typed}`

## Context

Python teams using `phonenumbers` span two contrasting deployment profiles:
1. **Drop-in replacement in existing web/API services:** Existing codebases expect exact `python-phonenumbers` semantics — mutable unhashable `PhoneNumber` (where `italian_leading_zero=None` compares equal to `False` and `__repr__` omits `raw_input`), immutable hashable `FrozenPhoneNumber`, `int`-compatible enum constants (`PhoneNumberFormat`, `PhoneNumberType`, `ValidationResult`, `MatchType`, `CountryCodeSource`, `Leniency`), `NumberParseException` with `.error_type` class attributes (`0..=4`), and full `pickle`/`copy` support. Any subtle behavioral drift breaks downstream callers.
2. **High-volume ETL / CRM / telecom ingestion pipelines:** Parsing, validating, or E.164-normalizing hundreds of thousands of phone strings in Python `for` loops hits per-call FFI overhead and CPython's Global Interpreter Lock (GIL), leaving multi-core CPUs idle.

## Decision

We separate the Python/Rust boundary into a strict `abi3-py39` drop-in surface plus GIL-free Rayon batch accelerators, following the OXIDE Series packaging blueprint:

1. **Single `cp39-abi3` Native Extension + Strict Stubs (`crates/phoneoxide-py`):** Built with PyO3 `0.24` (`features = ["abi3-py39"]`, `#![forbid(unsafe_code)]`, `PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1`) and `maturin`, shipping 6 pre-built wheels (`manylinux` x86_64/aarch64, `musllinux`, macOS x86_64/arm64, Windows x64) covering Python 3.9–3.14+. `python/phoneoxide/py.typed` and `_phoneoxide.pyi` are verified in CI via `mypy --strict` and `python -m mypy.stubtest --ignore-disjoint-bases` on both `phoneoxide._phoneoxide` and `phoneoxide`.
2. **Exact Drop-In Object, Exception & Function Parity (44 Core Functions + 5 Classes):**
   - `PhoneNumber` exposes all 8 mutable fields (`country_code_source=None -> 0`), `clear()`, `merge_from()`, `bool(italian_leading_zero)` equality, `__hash__ = None`, `raw_input`-omitting `__repr__`, `__str__`, `__copy__`/`__deepcopy__`, and `__reduce__` pickling; `FrozenPhoneNumber` enforces immutability (`TypeError`), compares equal to matching `PhoneNumber`s, and implements consistent 8-tuple `__hash__`.
   - `NumberParseException(Exception)` is defined in `python/phoneoxide/_exceptions.py` with `INVALID_COUNTRY_CODE=0..TOO_LONG=4`, `.error_type`, `._msg`, `f"({error_type}) {msg}"`, and `__reduce__`, and cached in Rust via `GILOnceCell<Py<PyType>>` (`exceptions.rs`).
   - All 6 enum classes in `python/phoneoxide/__init__.py` expose plain `int` constants plus `to_string()` (and `PhoneNumberType.values()`), alongside 44 core functions and `PhoneNumberMatcher` / `AsYouTypeFormatter`.
3. **GIL-Free Parallel Batch APIs (`parse_batch`, `validate_batch`, `format_batch`, `normalize_e164_batch`):**
   - Batch entrypoints and `PhoneNumberMatcher` iteration release the GIL via `py.allow_threads(|| ...)`.
   - Batch APIs reject bare `str`/`bytes`/`bytearray` with `TypeError`, extract input slices once under the GIL, and dispatch across CPU cores via optional `rayon` (`par_iter` when `len >= 256`, sequential fallback below). Raw-string batches in `validate_batch`, `format_batch`, and `normalize_e164_batch` run end-to-end in Rust without allocating intermediate `PhoneNumber` Python objects.

## Consequences

### Positive
- **Zero-rewrite migration & verified throughput (`benchmarks/results.json`, 100k unique international numbers across 20 countries vs `phonenumbers 9.0.45`):**
  - `parse`: **`2.44M /s` 1T (26.8x)** · **`5.03M /s` Rayon MT (55.3x)** vs `91.1k /s`.
  - `validate`: **`681.4k /s` 1T (11.9x)** · **`4.45M /s` Rayon MT raw-string path (77.6x)** vs `57.3k /s`.
  - `format_e164`: **`1.39M /s` 1T (15.6x)** · **`4.04M /s` Rayon MT (45.4x)** vs `89.1k /s`.
- **100% static typing & parity verification:** Passes `mypy --strict`, `mypy.stubtest` (0 issues across all modules), `ruff`, and `160/160` differential + Hypothesis tests.
- **Minimal wheel maintenance:** Six `cp39-abi3` wheels cover CPython 3.9–3.14+, smoke-tested on Python 3.9, 3.12, 3.13, and 3.14 prior to PyPI release.

### Trade-offs & Mitigations
- **Rayon dispatch overhead on tiny batches:** `phoneoxide-core` enforces a `PARALLEL_THRESHOLD = 256` sequential fallback so small batches incur zero thread-pool scheduling overhead while single-item calls stay strictly single-threaded.
- **Thin Python layer for `NumberParseException` / enums:** PyO3 `create_exception!` lacks custom `__init__`/`__reduce__` signatures cleanly under `abi3-py39`; caching `phoneoxide._exceptions.NumberParseException` in `GILOnceCell` preserves 100% upstream exception/enum compatibility with negligible lookup cost while keeping all hot-path work strictly in Rust.
