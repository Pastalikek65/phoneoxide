# ADR-0001: Compile-Time Static Metadata Tables and 3-Tier Lazy ASCII Automata

- **Status:** Accepted
- **Date:** 2026-12-07
- **Crate / Modules:** `scripts/sync_metadata.py`, `crates/phoneoxide-core/build.rs`, `crates/phoneoxide-core/src/metadata.rs`, `crates/phoneoxide-core/src/regex_cache.rs`

## Context

Google's `libphonenumber` (`v9.0.45`) defines 254 territories (245 ISO-3166 geographic regions + 9 non-geographic `001` entities across 215 calling codes) in `PhoneNumberMetadata.xml` (948.9 KiB) plus 46 country codes of alternate grouping formats in `PhoneNumberAlternateFormats.xml` (88.3 KiB), totaling **3,679 regex patterns** (3,373 primary + 306 alternate; **2,172 unique** after deduplication: 306 capturing + 1,866 capture-free).

Existing implementations pay severe runtime or packaging penalties:
1. **Dynamic Python module sprawl (`python-phonenumbers`):** Shipping 300+ generated `.py` metadata modules incurs slow cold import (`60.86 ms`), per-region dynamic module loading, and `1,687.1 KB` of CPython heap across 50 regions.
2. **Eager deserialization & default DFA bloat (`rust-phonenumber` / naive `MetaRegex`):** Deserializing `postcard`/`prost` blobs at startup or compiling default `regex-automata::meta::Regex` instances (each allocating dense DFAs, reverse NFAs, and per-pattern hybrid caches) inflated 245-region RSS to `+16.32 MB` during initial benchmarking. Conversely, build-time serialized dense/sparse DFAs for >2,000 patterns would bloat wheels to 3–35 MiB and still require capture-capable NFA engines for formatting/prefix rules.

## Decision

We compile vendored XML metadata directly into flat `&'static` Rust data tables at build time and lazily evaluate pure-ASCII patterns through a 3-tier `regex_cache.rs` engine:

1. **Zero-Network Build-Time Compiler (`build.rs` -> `$OUT_DIR/metadata_gen.rs`, `800.9 KiB`):** `scripts/sync_metadata.py` vendors pinned `v9.0.45` XML files and SHA-256 checksums under `crates/phoneoxide-core/data/`. `build.rs` parses both XMLs with `quick-xml`, applies exact upstream `BuildMetadataFromXml` inheritance (`possibleLengths`, `nationalPrefixForParsing`, `$NP`/`$FG` formatting rule expansion, `carrierCodeFormattingRule`, `intlFormat`), packs length sets (`national` `4..=17`, `localOnly` `2..=9`) into `u32` bitmasks, and emits flat `&'static` arrays (`TERRITORIES`, sorted `REGION_INDEX`, `COUNTRY_CODE_INDEX` with `mainCountryForCode` first, `NON_GEO_INDEX`, `ALT_FORMATS_INDEX`, `PATTERNS[2172]`, `PATTERN_CAPTURES[2172]`).
2. **Verified ASCII Subset & 3-Tier Lazy Cache (`regex_cache.rs`):** `build.rs` verifies at compile time that all 2,172 unique patterns use only the safe 22-character ASCII subset (`$(),-0123456789:?[\]d{|}`, zero lookarounds/backrefs/Unicode properties). At runtime, a lazy 2,172×2 `OnceLock<CompiledPattern>` table (~139 KiB total, splitting prefix `Anchored::Yes` and full-match `\A(?:pat)\z` slots) compiles each touched pattern into one of three tiers:
   - **Tier 0 (`Literal`):** Pure ASCII digit literals (`"0"`, `"1"`, `"00"`, `"011"`, `"800"`, ...) execute direct byte comparisons with **0 bytes heap** and zero compilation.
   - **Tier 1 (`OnePass`):** Compact boxed `onepass::DFA` (`size_limit = 4 KiB`, `byte_classes(true)`) for single-pass anchored matching and capture extraction.
   - **Tier 2 (`Pike`):** Compact boxed shrunk forward-only `PikeVM` NFA (`unicode(false)`, `utf8(false)`, `shrink(true)`) — zero dense DFA, zero reverse NFA, zero per-pattern hybrid cache.
   - Mutable search scratch (`pikevm::Cache`, `onepass::Cache`) is shared across all 2,172 patterns via a single `thread_local!` `ThreadScratch`, and capture slots live on the stack (`search_slots` / `try_search_slots`, zero heap `Captures` per match).
3. **Explicit v0.1 Scope Seam:** Core + alternate formats are embedded; heavy companion datasets (`geocoder` 18.6 MiB, `carrier` 1.0 MiB, `timezone` 114 KiB, `shortnumberinfo` 210 KiB) are excluded from v0.1 behind future feature/extension seams.

## Consequences

### Positive
- **Lower latency and RSS than upstream Python (measured, `benchmarks/results.json`):** Cold import drops to **`16.18 ms` / `+1.53 MB` RSS** (vs `60.86 ms` / `+2.32 MB`, **3.8x faster, 1.5x less RAM**); 1st US parse takes **`0.073 ms` / `+1.73 MB` RSS** (vs `2.01 ms` / `+2.34 MB`, **27.5x faster**); 50-country sweep takes **`9.69 ms` / `+3.59 MB` RSS** and **`577.4 KB` peak Python heap** (vs `317.70 ms` / `+3.80 MB` / `1,687.1 KB`, **32.8x faster, 2.9x smaller heap**).
- **Zero memory leak & fast builds:** 100k unique-number stress stays at `+3.32 MB` RSS (`-0.27 MB` steady-state delta); compiling and validating all 2,172 patterns + 1,140 example numbers in Rust tests takes **`0.33 s`**.
- **Reproducible upstream tracking:** `METADATA_VERSION` + `scripts/sync_metadata.py` provide single-command, checksummed updates for new `google/libphonenumber` tags.

### Trade-offs & Mitigations
- **Lazy full-world footprint:** Touching all 245 regions in a single process compiles ~600+ boxed automata (`+5.73 MB` RSS, down 2.85x from `+16.32 MB` pre-tuning), whereas typical single- or multi-region services stay below Python's RSS.
- **No runtime hot-patching of XML metadata:** Static `.rodata` tables cannot be mutated at runtime, matching `dateoxide`'s immutable model and guaranteeing lock-free thread safety across Rayon workers.
