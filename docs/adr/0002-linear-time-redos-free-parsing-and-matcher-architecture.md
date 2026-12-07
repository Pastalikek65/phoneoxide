# ADR-0002: Linear-Time ReDoS-Free Parsing, Formatting, and `PhoneNumberMatcher` Architecture

- **Status:** Accepted
- **Date:** 2026-12-07
- **Crate / Modules:** `crates/phoneoxide-core/src/{consts.rs, parser.rs, validator.rs, formatter.rs, matcher.rs, as_you_type.rs}`

## Context

Python's `phonenumbers` relies on CPython's backtracking `re` engine across both metadata patterns and ~15 complex Unicode parsing/extraction patterns (such as `_VALID_PHONE_NUMBER` and `_MATCHING_BRACKETS` with nested overlapping quantifiers). On adversarial or noisy untrusted inputs — long digit/punctuation runs, repeated brackets, or multi-kilobyte prose fed to `parse()` or `PhoneNumberMatcher` — backtracking regexes can exhibit super-linear CPU stalls (ReDoS).

Meanwhile, existing Rust ports (`rust-phonenumber`, `rlibphonenumber`) omit critical user-facing capabilities (`PhoneNumberMatcher` with all 4 `Leniency` levels, `PhoneNumberAlternateFormats`, `AsYouTypeFormatter`, or `format_in_original_format`), preventing true drop-in adoption.

## Decision

We construct `phoneoxide-core` (`#![forbid(unsafe_code)]`) around zero-regex ASCII fast paths, strictly linear-time finite automata, and full upstream `v9.0.45` functional parity:

1. **Structurally Zero-Backtracking Engine (`regex-automata` without `nfa-backtrack`):** `crates/phoneoxide-core/Cargo.toml` configures `regex-automata` with `default-features = false` and explicitly excludes `nfa-backtrack`, permitting only `hybrid` (`LazyDFA`), `dfa-onepass`, and `nfa-pikevm`. Every metadata matcher and every Unicode parser/matcher regex is guaranteed $O(N)$ worst-case execution.
2. **Zero-Regex O(N) ASCII Fast Paths & Bounded Unicode Fallbacks (`consts.rs`, `parser.rs`, `validator.rs`):**
   - Pure-ASCII inputs bypass Unicode regex compilation entirely via hand-written $O(N)$ byte scanners for `extract_possible_number`, `find_second_number_start`, `is_viable_phone_number`, `has_ascii_extn_trigger` / `may_contain_extension`, and `normalize_digits_only`, paired with `Cow<'_, str>` borrowing and prefix-match checking before cloning in `parser.rs` plus single-instruction `u32` length-bitmask checks in `validator.rs`.
   - Non-ASCII or extension-bearing inputs fall back to lazily compiled `consts.rs` Unicode `MetaRegex` instances capped at `dfa_size_limit(64 KiB)`, `onepass_size_limit(64 KiB)`, and `hybrid_cache_capacity(256 KiB)` — keeping 1st ASCII parse at `0.073 ms` without loading Unicode DFA caches.
   - `parse()` enforces `MAX_INPUT_STRING_LENGTH` (250 Unicode chars) and `MAX_LENGTH_FOR_NSN` (17) and implements exact `libphonenumber` rules for RFC 3966 (`tel:`, `;ext=`, `;isub=`, `;phone-context=`), vanity alpha conversion, Italian leading zeros, `nationalPrefixForParsing` + `$1`/`$2` transforms, and `CountryCodeSource`.
3. **Complete `PhoneNumberMatcher` + `AsYouTypeFormatter` with Codepoint-Accurate Offsets (`matcher.rs`, `as_you_type.rs`):**
   - `PhoneNumberMatcher` implements all 4 `Leniency` levels (`POSSIBLE`, `VALID`, `STRICT_GROUPING`, `EXACT_GROUPING`), consults embedded `PhoneNumberAlternateFormats.xml` during strict/exact grouping checks, enforces `max_tries` and Python-specific `min_candidate_length`, and maps UTF-8 byte spans to exact Unicode scalar `char` indices (`start`, `end`) via an incremental cursor with an O(1) ASCII fast path. Matcher helper regexes use `64 KiB` DFA/OnePass/hybrid caps (`WhichCaptures::Implicit` for `.find()` helpers, `WhichCaptures::All` for the 6 `_INNER_MATCHES`), while the single lazy composite `_PATTERN` candidate finder uses a `2 MiB` hybrid cache allocated only when `PhoneNumberMatcher` runs.
   - `AsYouTypeFormatter` implements full incremental formatting, `$NP`/`$FG` substitution, `DIGIT_PLACEHOLDER` (`\u{2008}`) template filling, and codepoint-accurate `get_remembered_position()`.

## Consequences

### Positive
- **Verified $O(N)$ ReDoS immunity & 12.1x faster extraction (`benchmarks/results.json`):** `PhoneNumberMatcher` scans 200 multilingual CRM/log documents in **`1.89 ms` (`105.8k docs/s`, 12.1x faster** than `22.80 ms`), and the adversarial ReDoS suite completes in **`5.00 ms`** vs `26.41 ms` (**5.3x faster**), with 100 KB bracket/punctuation bombs bounded strictly linearly in `proptest_core` and `pytest`.
- **Full v9.0.45 behavioral parity:** Passes `46/46` Rust core/proptest suites and `160/160` Python differential + Hypothesis parity tests across all 245 geographic territories and 9 non-geo `001` entities.
- **Memory-safe core:** `#![forbid(unsafe_code)]` eliminates untrusted-input UB/panic classes (such as `CVE-2024-39697` in older Rust ports).

### Trade-offs & Mitigations
- **On-demand matcher hybrid cache (`2 MiB`):** The composite `_PATTERN` candidate finder allocates a `2 MiB` hybrid cache to avoid `LazyDFA` thrashing on 10 KB+ adversarial inputs; it sits inside a dedicated `OnceLock`, so processes using only `parse`/`validate`/`format` pay `0 B` for it.
- **Alternate formats `.rodata` footprint:** Embedding `PhoneNumberAlternateFormats.xml` (46 calling codes, 158 rules) adds ~15 KiB to static tables in exchange for 100% `STRICT_GROUPING` / `EXACT_GROUPING` parity.
