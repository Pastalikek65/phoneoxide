"""Python data-model parity tests (PhoneNumber, FrozenPhoneNumber, enums, exceptions)
and GIL-free Rayon batch API tests.
"""

from __future__ import annotations

import copy
import pickle
import threading
import time

import phonenumbers as up
import phoneoxide as ox
import pytest


def test_phone_number_mutability_equality_hash_repr_str_copy_pickle() -> None:
    ox_n = ox.PhoneNumber(
        country_code=1,
        national_number=6502530000,
        extension="123",
        italian_leading_zero=None,
        number_of_leading_zeros=None,
        raw_input="+1 650-253-0000 ext. 123",
        country_code_source=None,
        preferred_domestic_carrier_code="99",
    )
    up_n = up.PhoneNumber(
        country_code=1,
        national_number=6502530000,
        extension="123",
        italian_leading_zero=None,
        number_of_leading_zeros=None,
        raw_input="+1 650-253-0000 ext. 123",
        country_code_source=None,
        preferred_domestic_carrier_code="99",
    )

    # country_code_source=None coerces to UNSPECIFIED (0).
    assert ox_n.country_code_source == ox.CountryCodeSource.UNSPECIFIED == 0
    assert up_n.country_code_source == up.CountryCodeSource.UNSPECIFIED == 0

    # __repr__ intentionally omits raw_input; __str__ matches upstream verbatim.
    assert "raw_input" not in repr(ox_n)
    assert repr(ox_n) == repr(up_n)
    assert str(ox_n) == str(up_n)

    # Mutable PhoneNumber is unhashable.
    assert ox.PhoneNumber.__hash__ is None
    with pytest.raises(TypeError):
        hash(ox_n)

    # italian_leading_zero: None == False equality nuance.
    a = ox.PhoneNumber(country_code=1, national_number=6502530000, italian_leading_zero=None)
    b = ox.PhoneNumber(country_code=1, national_number=6502530000, italian_leading_zero=False)
    c = ox.PhoneNumber(country_code=1, national_number=6502530000, italian_leading_zero=True)
    assert a == b
    assert not (a != b)
    assert a != c

    # Mutability, copy, deepcopy, pickle, merge_from, clear.
    copied = copy.copy(ox_n)
    deep = copy.deepcopy(ox_n)
    unpickled = pickle.loads(pickle.dumps(ox_n))
    assert copied == ox_n
    assert deep == ox_n
    assert unpickled == ox_n

    copied.extension = "999"
    assert copied.extension == "999"
    assert ox_n.extension == "123"
    copied.country_code_source = None
    assert copied.country_code_source == ox.CountryCodeSource.UNSPECIFIED

    merged = ox.PhoneNumber(country_code=44, national_number=2079460000)
    patch = ox.PhoneNumber(
        extension="77",
        country_code_source=ox.CountryCodeSource.FROM_NUMBER_WITH_PLUS_SIGN,
    )
    merged.merge_from(patch)
    assert merged.country_code == 44
    assert merged.national_number == 2079460000
    assert merged.extension == "77"
    assert merged.country_code_source == ox.CountryCodeSource.FROM_NUMBER_WITH_PLUS_SIGN

    merged.clear()
    assert merged == ox.PhoneNumber()


def test_frozen_phone_number_immutability_hashing_and_pickle() -> None:
    mutable = ox.PhoneNumber(
        country_code=39,
        national_number=236618300,
        italian_leading_zero=None,
    )
    f1 = ox.FrozenPhoneNumber(mutable)
    f2 = ox.FrozenPhoneNumber(
        country_code=39,
        national_number=236618300,
        italian_leading_zero=False,
    )
    f3 = ox.FrozenPhoneNumber(
        country_code=39,
        national_number=236618300,
        italian_leading_zero=True,
    )

    # Cross-equality with mutable PhoneNumber and None == False hash consistency.
    assert f1 == mutable
    assert mutable == f1
    assert f1 == f2
    assert hash(f1) == hash(f2)
    assert f1 != f3
    assert len({f1, f2, f3}) == 2
    assert {f1: "italy"}[f2] == "italy"

    # Immutability enforced.
    with pytest.raises((TypeError, AttributeError)):
        f1.country_code = 1  # type: ignore[misc]
    with pytest.raises((TypeError, AttributeError)):
        del f1.country_code  # type: ignore[misc]

    # copy, deepcopy, pickle, str, repr.
    assert copy.copy(f1) == f1
    assert copy.deepcopy(f1) == f1
    unpickled = pickle.loads(pickle.dumps(f1))
    assert isinstance(unpickled, ox.FrozenPhoneNumber)
    assert unpickled == f1
    assert hash(unpickled) == hash(f1)
    assert "FrozenPhoneNumber(" in repr(f1)
    assert str(f1) == str(mutable)


def test_number_parse_exception_and_enums_parity() -> None:
    assert issubclass(ox.NumberParseException, Exception)
    for name in (
        "INVALID_COUNTRY_CODE",
        "NOT_A_NUMBER",
        "TOO_SHORT_AFTER_IDD",
        "TOO_SHORT_NSN",
        "TOO_LONG",
    ):
        assert getattr(ox.NumberParseException, name) == getattr(up.NumberParseException, name)

    exc = ox.NumberParseException(ox.NumberParseException.TOO_LONG, "Too long")
    up_exc = up.NumberParseException(up.NumberParseException.TOO_LONG, "Too long")
    assert exc.error_type == up_exc.error_type == 4
    assert exc._msg == up_exc._msg == "Too long"
    assert str(exc) == str(up_exc) == "(4) Too long"
    restored = pickle.loads(pickle.dumps(exc))
    assert isinstance(restored, ox.NumberParseException)
    assert restored.error_type == 4
    assert restored._msg == "Too long"
    assert str(restored) == "(4) Too long"

    # Enum constants & to_string() parity.
    enum_pairs = [
        (ox.PhoneNumberFormat, up.PhoneNumberFormat, ("E164", "INTERNATIONAL", "NATIONAL", "RFC3966")),
        (
            ox.PhoneNumberType,
            up.PhoneNumberType,
            (
                "FIXED_LINE",
                "MOBILE",
                "FIXED_LINE_OR_MOBILE",
                "TOLL_FREE",
                "PREMIUM_RATE",
                "SHARED_COST",
                "VOIP",
                "PERSONAL_NUMBER",
                "PAGER",
                "UAN",
                "VOICEMAIL",
                "UNKNOWN",
            ),
        ),
        (
            ox.ValidationResult,
            up.ValidationResult,
            (
                "IS_POSSIBLE",
                "INVALID_COUNTRY_CODE",
                "TOO_SHORT",
                "TOO_LONG",
                "IS_POSSIBLE_LOCAL_ONLY",
                "INVALID_LENGTH",
            ),
        ),
        (
            ox.MatchType,
            up.MatchType,
            ("NOT_A_NUMBER", "NO_MATCH", "SHORT_NSN_MATCH", "NSN_MATCH", "EXACT_MATCH"),
        ),
        (
            ox.CountryCodeSource,
            up.CountryCodeSource,
            (
                "UNSPECIFIED",
                "FROM_NUMBER_WITH_PLUS_SIGN",
                "FROM_NUMBER_WITH_IDD",
                "FROM_NUMBER_WITHOUT_PLUS_SIGN",
                "FROM_DEFAULT_COUNTRY",
            ),
        ),
    ]
    for ox_cls, up_cls, members in enum_pairs:
        for member in members:
            ox_val = getattr(ox_cls, member)
            up_val = getattr(up_cls, member)
            assert ox_val == up_val
            assert ox_cls.to_string(ox_val) == up_cls.to_string(up_val)
        assert ox_cls.to_string(999) == up_cls.to_string(999)

    assert tuple(ox.PhoneNumberType.values()) == tuple(up.PhoneNumberType.values())

    for member in ("POSSIBLE", "VALID", "STRICT_GROUPING", "EXACT_GROUPING"):
        assert getattr(ox.Leniency, member) == getattr(up.Leniency, member)
    if hasattr(ox.Leniency, "to_string"):
        assert ox.Leniency.to_string(ox.Leniency.VALID) == "VALID"


@pytest.mark.parametrize("size", [10, 1200])
def test_batch_api_sequential_and_rayon_parallel_paths(size: int) -> None:
    seed_samples: list[str | None] = [
        "+1 650 253 0000",
        "0532 123 45 67",
        "+44 20 7946 0000",
        None,
        "not-a-number",
        "+39 02 3661 8300",
    ]
    inputs: list[str | None] = [seed_samples[i % len(seed_samples)] for i in range(size)]

    # parse_batch lenient (default on_error="none")
    parsed = ox.parse_batch(inputs, region="TR")
    assert len(parsed) == size
    for raw, res in zip(inputs, parsed):
        if raw is None or raw == "not-a-number":
            assert res is None
        else:
            expected = ox.parse(raw, "TR")
            assert res == expected

    # parse_batch with keep_raw_input=True
    parsed_raw = ox.parse_batch(["+1 650-253-0000", None], keep_raw_input=True)
    assert parsed_raw[0] is not None and parsed_raw[0].raw_input == "+1 650-253-0000"
    assert parsed_raw[1] is None

    # parse_batch strict raises NumberParseException
    with pytest.raises(ox.NumberParseException):
        ox.parse_batch(inputs, region="TR", on_error="raise")

    valid_only = [s for s in inputs if s != "not-a-number"]
    strict_ok = ox.parse_batch(valid_only, region="TR", on_error="raise")
    assert len(strict_ok) == len(valid_only)

    # validate_batch on raw strings (zero-PyObject path) and PhoneNumber/FrozenPhoneNumber objects
    str_flags = ox.validate_batch(inputs, region="TR")
    expected_flags = [
        (res is not None and ox.is_valid_number(res)) for res in parsed
    ]
    assert str_flags == expected_flags

    mixed_objs: list[str | ox.PhoneNumber | ox.FrozenPhoneNumber | None] = [
        "+1 650 253 0000",
        ox.parse("+44 20 7946 0000"),
        ox.FrozenPhoneNumber(ox.parse("+90 532 123 45 67")),
        ox.parse("+1 253 0000"),  # invalid 7-digit US
        None,
        "garbage",
    ]
    assert ox.validate_batch(mixed_objs) == [True, True, True, False, False, False]

    # format_batch across all 3 error modes and mixed inputs
    fmt_none = ox.format_batch(inputs, ox.PhoneNumberFormat.E164, region="TR", on_error="none")
    fmt_orig = ox.format_batch(inputs, ox.PhoneNumberFormat.E164, region="TR", on_error="original")
    assert len(fmt_none) == size
    assert len(fmt_orig) == size
    for raw, r_none, r_orig, p in zip(inputs, fmt_none, fmt_orig, parsed):
        if raw is None:
            assert r_none is None and r_orig is None
        elif p is None:
            assert r_none is None
            assert r_orig == raw
        else:
            expected_e164 = ox.format_number(p, ox.PhoneNumberFormat.E164)
            assert r_none == expected_e164
            assert r_orig == expected_e164

    with pytest.raises(ox.NumberParseException):
        ox.format_batch(inputs, ox.PhoneNumberFormat.E164, region="TR", on_error="raise")

    mixed_fmt = ox.format_batch(mixed_objs, ox.PhoneNumberFormat.E164, on_error="none")
    assert mixed_fmt == [
        "+16502530000",
        "+442079460000",
        "+905321234567",
        "+12530000",
        None,
        None,
    ]


def test_batch_api_rejects_bare_str_and_bytes_and_releases_gil() -> None:
    for bad in ("+16502530000", b"+16502530000"):
        with pytest.raises(TypeError):
            ox.parse_batch(bad)  # type: ignore[arg-type]
        with pytest.raises(TypeError):
            ox.validate_batch(bad)  # type: ignore[arg-type]
        with pytest.raises(TypeError):
            ox.format_batch(bad, ox.PhoneNumberFormat.E164)  # type: ignore[arg-type]

    # Verify GIL release allows concurrent Python thread progress during a large batch.
    big_batch = [f"+1 650 253 {i % 10000:04d}" for i in range(10_000)]
    ticks = 0
    stop = threading.Event()

    def ticker() -> None:
        nonlocal ticks
        while not stop.is_set():
            ticks += 1
            time.sleep(0.0005)

    t = threading.Thread(target=ticker)
    t.start()
    try:
        out = ox.format_batch(big_batch, ox.PhoneNumberFormat.E164)
        assert len(out) == 10_000
        assert out[0] == "+16502530000"
    finally:
        stop.set()
        t.join()
    assert ticks >= 1
