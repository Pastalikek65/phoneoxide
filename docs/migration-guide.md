# Migration Guide: `phonenumbers` to `phoneoxide`

`phoneoxide` is a zero-ReDoS, low-memory Rust + PyO3 accelerator for Google's `libphonenumber` (`v9.0.45` metadata) offering two migration paths:

1. **1-Line Drop-In Replacement (`import phoneoxide as phonenumbers`)** — swap the import with identical function names, enum integer discriminants, exception error codes, and behavior across all 245 geographic territories and 9 non-geographic entities.
2. **GIL-Free Rayon Batch APIs (`parse_batch`, `validate_batch`, `format_batch`, `normalize_e164_batch`)** — eliminate Python loop overhead and parallelize bulk phone pipelines across CPU cores.

---

## Option 1: 1-Line Drop-In Replacement

Replace:

```python
import phonenumbers
```

With:

```python
import phoneoxide as phonenumbers
```

Core parsing, validation, formatting, matching, and as-you-type workflows work identically:

```python
import phoneoxide as phonenumbers
from phoneoxide import (
    AsYouTypeFormatter,
    FrozenPhoneNumber,
    Leniency,
    NumberParseException,
    PhoneNumberFormat,
    PhoneNumberMatcher,
    PhoneNumberType,
)

# Parse, validate, classify, and format
num = phonenumbers.parse("+1 (650) 253-0000", None)
assert phonenumbers.is_valid_number(num) is True
assert phonenumbers.is_possible_number(num) is True
assert phonenumbers.region_code_for_number(num) == "US"
assert phonenumbers.number_type(num) == PhoneNumberType.FIXED_LINE_OR_MOBILE
assert phonenumbers.format_number(num, PhoneNumberFormat.E164) == "+16502530000"
assert phonenumbers.format_number(num, PhoneNumberFormat.INTERNATIONAL) == "+1 650-253-0000"
assert phonenumbers.format_number(num, PhoneNumberFormat.NATIONAL) == "(650) 253-0000"

# Exception error_type codes match phonenumbers 1:1 (0..4)
try:
    phonenumbers.parse("not-a-number", "US")
except NumberParseException as exc:
    assert exc.error_type == NumberParseException.NOT_A_NUMBER

# Hashable immutable numbers for dict keys / sets
frozen = FrozenPhoneNumber(num)
seen = {frozen}

# Extract numbers from free-form text (Unicode-safe start/end offsets)
text = "Call +1 650-253-0000 or +44 20 7946 0000 today."
for match in PhoneNumberMatcher(text, "US", leniency=Leniency.VALID):
    assert text[match.start : match.end] == match.raw_string
    print(match.raw_string, "->", phonenumbers.format_number(match.number, PhoneNumberFormat.E164))

# Incremental keystroke formatting with cursor tracking
formatter = AsYouTypeFormatter("US")
formatted = ""
for ch in "6502530000":
    formatted = formatter.input_digit(ch, remember_position=(ch == "5"))
assert formatted == "(650) 253-0000"
cursor = formatter.get_remembered_position()
```

### Type Interop Note

`phoneoxide.PhoneNumber` and `phoneoxide.FrozenPhoneNumber` are native Rust PyO3 types (not subclasses of `phonenumbers.PhoneNumber`). Pass `phoneoxide` number instances to `phoneoxide` functions; if you also call upstream `phonenumbers` submodules (see below), construct the upstream `PhoneNumber` explicitly from `.country_code` and `.national_number`.

---

## v0.1 Scope & Coexistence with `phonenumbers`

To keep wheel size, cold-import latency, and baseline memory minimal, `phoneoxide` `v0.1.0` ships the core `PhoneNumberUtil`, `PhoneNumberMatcher`, and `AsYouTypeFormatter` surface and intentionally omits the four large optional lookup databases:

| Upstream Module / Area | Status in `phoneoxide` v0.1 | Notes |
| --- | --- | --- |
| Core parsing, validation, typing, matching (`parse`, `is_valid_number*`, `is_possible_number*`, `number_type`, `region_code_*`, `is_number_match`, `truncate_too_long_number`, etc.) | **Supported (1:1 drop-in)** | 245 geo territories + 9 non-geo `001` entities (`libphonenumber v9.0.45`) |
| All 7 formatting routines (`format_number`, `format_in_original_format`, `format_out_of_country_*`, `format_number_for_mobile_dialing`, `format_national_number_with_*carrier_code`) | **Supported (1:1 drop-in)** | Includes `E164`, `INTERNATIONAL`, `NATIONAL`, `RFC3966` |
| `PhoneNumberMatcher` (all 4 `Leniency` levels) & `AsYouTypeFormatter` | **Supported (1:1 drop-in)** | Linear-time `regex-automata` (ReDoS-free) |
| `PhoneNumber`, `FrozenPhoneNumber`, `NumberParseException`, 6 enum classes, metadata constants | **Supported (1:1 drop-in)** | Includes `copy`, `deepcopy`, `pickle`, and PEP 561 `.pyi` stubs |
| `phonenumbers.geocoder` (~18.6 MiB, 34 languages) | **Not in v0.1** | Omitted to avoid ~90% of upstream wheel/disk footprint |
| `phonenumbers.carrier` (~1.0 MiB, 11 languages) | **Not in v0.1** | Optional lookup database |
| `phonenumbers.timezone` (~114 KiB, 3,240 prefixes) | **Not in v0.1** | Optional lookup database |
| `phonenumbers.shortnumberinfo` (~210 KiB, 1,305 regexes) | **Not in v0.1** | Emergency / short-code rules |

### Running `phoneoxide` Alongside `phonenumbers`

If your application needs `geocoder`, `carrier`, `timezone`, or `shortnumberinfo` on a subset of numbers, you can keep `phonenumbers` installed and run your hot path in `phoneoxide`:

```python
import phonenumbers as up
from phonenumbers import carrier, geocoder, timezone
import phoneoxide as ox

raw_inputs = ["+1 650-253-0000", "+44 20 7946 0000", "invalid"]

# 1. Fast, ReDoS-free batch parse & validate in Rust
parsed = ox.parse_batch(raw_inputs, region="US", on_error="none")
valid = [n for n in parsed if n is not None and ox.is_valid_number(n)]

# 2. Bridge only validated records to optional upstream lookup databases
for n in valid:
    up_num = up.PhoneNumber(
        country_code=n.country_code,
        national_number=n.national_number,
        extension=n.extension,
        italian_leading_zero=n.italian_leading_zero,
        number_of_leading_zeros=n.number_of_leading_zeros,
    )
    print(
        ox.format_number(n, ox.PhoneNumberFormat.E164),
        geocoder.description_for_number(up_num, "en"),
        carrier.name_for_number(up_num, "en"),
        timezone.time_zones_for_number(up_num),
    )
```

---

## Option 2: Upgrading Hot Loops to GIL-Free Rayon Batch APIs

Python `for` loops pay per-item Python-to-Rust boundary crossing and allocate intermediate `PhoneNumber` objects even when you only need a boolean validity flag or an E.164 string.

`phoneoxide` provides four batch functions that:

- accept any Python `Iterable` (lists, tuples, generators — bare `str` and `bytes` are rejected with `TypeError` to catch accidental character iteration),
- pass `None` elements through cleanly (`None` -> `None`, or `False` in `validate_batch`),
- release the Python GIL and automatically fan out across CPU cores via Rayon on larger batches, and
- avoid allocating intermediate Python `PhoneNumber` objects when given raw `str` inputs directly.

### 1. Bulk E.164 Normalization (`normalize_e164_batch`)

Before:

```python
import phonenumbers

out = []
for raw in raw_phones:
    if raw is None:
        out.append(None)
        continue
    try:
        num = phonenumbers.parse(raw, "US")
        out.append(phonenumbers.format_number(num, phonenumbers.PhoneNumberFormat.E164))
    except phonenumbers.NumberParseException:
        out.append(None)
```

After:

```python
import phoneoxide

# Zero intermediate PhoneNumber objects in Python; GIL released in Rust
out = phoneoxide.normalize_e164_batch(raw_phones, region="US", on_error="none")

# Or preserve unparseable inputs untouched:
out_keep = phoneoxide.normalize_e164_batch(raw_phones, region="US", on_error="original")

# Or fail fast with NumberParseException on the first invalid string:
out_strict = phoneoxide.normalize_e164_batch(raw_phones, region="US", on_error="raise")
```

### 2. Bulk Validation (`validate_batch`)

`validate_batch` accepts raw strings, `PhoneNumber`, `FrozenPhoneNumber`, or `None` (mixed inputs are supported):

```python
import phoneoxide

# Directly validate raw strings without constructing Python PhoneNumber objects
flags: list[bool] = phoneoxide.validate_batch(raw_phones, region="US")
```

### 3. Bulk Formatting (`format_batch`)

Format raw strings or pre-parsed `PhoneNumber` / `FrozenPhoneNumber` objects in any `PhoneNumberFormat`:

```python
import phoneoxide
from phoneoxide import PhoneNumberFormat

intl: list[str | None] = phoneoxide.format_batch(
    raw_phones,
    PhoneNumberFormat.INTERNATIONAL,
    region="US",
    on_error="none",  # "none" | "original" | "raise"
)
```

### 4. Bulk Parsing (`parse_batch`)

When you need full `PhoneNumber` objects for downstream inspection:

```python
import phoneoxide

numbers = phoneoxide.parse_batch(
    raw_phones,
    region="US",
    keep_raw_input=False,
    on_error="none",  # "none" | "raise"
)
```

### Multi-Threaded Services

All batch APIs release the Python GIL during Rust execution (`py.allow_threads`), and `phoneoxide`'s compiled automaton cache is a lock-free `OnceLock`-indexed table over read-only static metadata, making `phoneoxide` safe to share across worker threads in FastAPI, Django, or `concurrent.futures.ThreadPoolExecutor` pipelines without locking or memory amplification.
