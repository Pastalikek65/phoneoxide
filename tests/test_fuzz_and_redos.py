"""Hypothesis property-based differential fuzz tests and strict O(N) ReDoS bounds."""

from __future__ import annotations

import time

import phonenumbers as up
import phoneoxide as ox
from hypothesis import given, settings
from hypothesis import strategies as st

SAMPLE_REGIONS = st.sampled_from(
    [None, "US", "GB", "TR", "DE", "FR", "BR", "AR", "IT", "JP", "RU", "IN", "ZZ"]
)

PHONE_LIKE_TEXT = st.text(
    alphabet=st.sampled_from(
        list("+0123456789-() .;/xX#extEXTaAbBcC\uFF0B\uFF10\uFF11\uFF12\u0660\u0665")
    ),
    min_size=0,
    max_size=40,
)


def _assert_same_phone_number(ox_n: ox.PhoneNumber, up_n: up.PhoneNumber) -> None:
    assert ox_n.country_code == up_n.country_code
    assert ox_n.national_number == up_n.national_number
    assert ox_n.extension == up_n.extension
    assert bool(ox_n.italian_leading_zero) == bool(up_n.italian_leading_zero)
    assert ox_n.number_of_leading_zeros == up_n.number_of_leading_zeros
    assert ox_n.raw_input == up_n.raw_input
    assert int(ox_n.country_code_source) == int(up_n.country_code_source)
    assert ox_n.preferred_domestic_carrier_code == up_n.preferred_domestic_carrier_code


@settings(max_examples=120, deadline=None, derandomize=True)
@given(text=PHONE_LIKE_TEXT, region=SAMPLE_REGIONS, keep_raw=st.booleans())
def test_fuzz_parse_validate_format_parity(
    text: str, region: str | None, keep_raw: bool
) -> None:
    up_err: int | None = None
    up_num: up.PhoneNumber | None = None
    try:
        up_num = up.parse(text, region, keep_raw_input=keep_raw)
    except up.NumberParseException as exc:
        up_err = exc.error_type

    ox_err: int | None = None
    ox_num: ox.PhoneNumber | None = None
    try:
        ox_num = ox.parse(text, region, keep_raw_input=keep_raw)
    except ox.NumberParseException as exc:
        ox_err = exc.error_type

    assert ox_err == up_err, f"text={text!r} region={region!r}: ox_err={ox_err} up_err={up_err}"
    if ox_num is not None and up_num is not None:
        _assert_same_phone_number(ox_num, up_num)
        assert ox.is_valid_number(ox_num) == up.is_valid_number(up_num)
        assert int(ox.is_possible_number_with_reason(ox_num)) == int(
            up.is_possible_number_with_reason(up_num)
        )
        assert int(ox.number_type(ox_num)) == int(up.number_type(up_num))
        assert ox.format_number(ox_num, ox.PhoneNumberFormat.E164) == up.format_number(
            up_num, up.PhoneNumberFormat.E164
        )
        assert ox.format_number(ox_num, ox.PhoneNumberFormat.INTERNATIONAL) == up.format_number(
            up_num, up.PhoneNumberFormat.INTERNATIONAL
        )
        assert ox.format_number(ox_num, ox.PhoneNumberFormat.NATIONAL) == up.format_number(
            up_num, up.PhoneNumberFormat.NATIONAL
        )


@settings(max_examples=80, deadline=None, derandomize=True)
@given(text=st.text(min_size=0, max_size=80), region=SAMPLE_REGIONS)
def test_fuzz_arbitrary_unicode_never_panics(text: str, region: str | None) -> None:
    try:
        ox_num = ox.parse(text, region)
    except ox.NumberParseException:
        ox_num = None

    try:
        up_num = up.parse(text, region)
    except up.NumberParseException:
        up_num = None

    assert (ox_num is None) == (up_num is None), f"text={text!r} region={region!r}"
    if ox_num is not None and up_num is not None:
        _assert_same_phone_number(ox_num, up_num)


@settings(max_examples=60, deadline=None, derandomize=True)
@given(
    prefix=st.text(min_size=0, max_size=15),
    suffix=st.text(min_size=0, max_size=15),
    phone=st.sampled_from(
        ["+1 650-253-0000", "0532 123 45 67", "(425) 882-8080", "030 12345678", "12/07/2026"]
    ),
    region=st.sampled_from(["US", "TR", "DE"]),
    leniency=st.sampled_from([0, 1, 2, 3]),
)
def test_fuzz_matcher_parity_unicode_surroundings(
    prefix: str, suffix: str, phone: str, region: str, leniency: int
) -> None:
    doc = f"{prefix} {phone} {suffix}"
    ox_ms = [(m.start, m.end, m.raw_string) for m in ox.PhoneNumberMatcher(doc, region, leniency=leniency)]
    up_ms = [(m.start, m.end, m.raw_string) for m in up.PhoneNumberMatcher(doc, region, leniency=leniency)]
    assert ox_ms == up_ms, f"doc={doc!r} region={region!r} leniency={leniency}"


@settings(max_examples=60, deadline=None, derandomize=True)
@given(
    region=st.sampled_from(["US", "GB", "TR", "DE", "JP", "ZZ"]),
    chars=st.text(alphabet="+0123456789-() \uFF10\uFF15", min_size=1, max_size=18),
)
def test_fuzz_as_you_type_formatter_parity(region: str, chars: str) -> None:
    ox_f = ox.AsYouTypeFormatter(region)
    up_f = up.AsYouTypeFormatter(region)
    for i, ch in enumerate(chars):
        rem = i == len(chars) // 2
        assert ox_f.input_digit(ch, remember_position=rem) == up_f.input_digit(
            ch, remember_position=rem
        )
        if i >= len(chars) // 2:
            assert ox_f.get_remembered_position() == up_f.get_remembered_position()


def test_redos_linear_time_bounds_10kb_and_100kb() -> None:
    payloads_10k = [
        "(1-" * 3_500 + "!",
        "+1-" + "1-" * 5_000 + "!",
        "(" * 5_000 + "1234567890" + ")" * 5_000,
        "123-456-7890" + " ext. " * 1_600 + "!",
        "9" * 10_000,
        "([(" * 3_300 + "+1 650 253 0000" + ")])" * 3_300,
    ]
    payloads_100k = [
        "(1-" * 34_000 + "!",
        "+1 " + "1-" * 50_000 + "!",
        "(" * 50_000 + "1234567890" + ")" * 50_000,
        "123-456-7890" + " , " * 33_000 + "!",
        "([(" * 16_000 + " +1 650 253 0000 " + ")])" * 16_000,
    ]

    # 1. parse() & is_possible_number_string() reject >250 char inputs in microseconds.
    t0 = time.perf_counter()
    for p in payloads_10k + payloads_100k:
        assert ox.is_possible_number_string(p, "US") is False
        try:
            ox.parse(p, "US")
        except ox.NumberParseException as exc:
            assert exc.error_type == ox.NumberParseException.TOO_LONG
    elapsed_parse_ms = (time.perf_counter() - t0) * 1000.0
    assert elapsed_parse_ms < 200.0, f"parse ReDoS bound exceeded: {elapsed_parse_ms:.2f} ms"

    # 2. Sub-250-char adversarial bracket/punctuation bombs inside parse() stay O(N).
    sub250_bombs = [
        "(1-" * 80 + "!",
        "+1 " + "1-" * 115 + "!",
        "(" * 110 + "1234567890" + ")" * 110,
        "123-456-7890" + " ext " * 40 + "!",
        "123-456-7890" + "," * 220 + "!",
    ]
    t0 = time.perf_counter()
    for bomb in sub250_bombs * 20:
        try:
            ox.parse(bomb, "US")
        except ox.NumberParseException:
            pass
    elapsed_sub250_ms = (time.perf_counter() - t0) * 1000.0
    assert elapsed_sub250_ms < 250.0, f"sub-250 parse bound exceeded: {elapsed_sub250_ms:.2f} ms"

    # 3. PhoneNumberMatcher over 10KB & 100KB adversarial documents stays linear-time.
    t0 = time.perf_counter()
    for doc in payloads_10k:
        _ = list(ox.PhoneNumberMatcher(doc, "US"))
    ms_10k = (time.perf_counter() - t0) * 1000.0

    t0 = time.perf_counter()
    for doc in payloads_100k:
        _ = list(ox.PhoneNumberMatcher(doc, "US"))
    ms_100k = (time.perf_counter() - t0) * 1000.0

    assert ms_10k < 1_000.0, f"10KB matcher ReDoS bound exceeded: {ms_10k:.2f} ms"
    assert ms_100k < 5_000.0, f"100KB matcher ReDoS bound exceeded: {ms_100k:.2f} ms"

    # 4. AsYouTypeFormatter over 10KB adversarial stream & parse_batch over 1,000 bombs.
    t0 = time.perf_counter()
    aytf = ox.AsYouTypeFormatter("US")
    for ch in ("(1-" * 3_333):
        aytf.input_digit(ch)
    ms_aytf = (time.perf_counter() - t0) * 1000.0
    assert ms_aytf < 500.0, f"AsYouTypeFormatter 10KB bound exceeded: {ms_aytf:.2f} ms"

    t0 = time.perf_counter()
    batch_res = ox.parse_batch(sub250_bombs * 200, region="US")
    ms_batch = (time.perf_counter() - t0) * 1000.0
    assert len(batch_res) == 1_000
    assert ms_batch < 500.0, f"parse_batch 1,000 bombs bound exceeded: {ms_batch:.2f} ms"
