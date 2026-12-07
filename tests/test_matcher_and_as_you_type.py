"""Differential parity tests for PhoneNumberMatcher (all 4 Leniencies) and AsYouTypeFormatter."""

from __future__ import annotations

import phonenumbers as up
import phoneoxide as ox
import pytest

LENIENCIES = (
    (ox.Leniency.POSSIBLE, up.Leniency.POSSIBLE),
    (ox.Leniency.VALID, up.Leniency.VALID),
    (ox.Leniency.STRICT_GROUPING, up.Leniency.STRICT_GROUPING),
    (ox.Leniency.EXACT_GROUPING, up.Leniency.EXACT_GROUPING),
)


def _match_tuple(m: object) -> tuple[int, int, str, int | None, int | None, str | None, bool]:
    num = m.number  # type: ignore[attr-defined]
    return (
        m.start,  # type: ignore[attr-defined]
        m.end,  # type: ignore[attr-defined]
        m.raw_string,  # type: ignore[attr-defined]
        num.country_code,
        num.national_number,
        num.extension,
        bool(num.italian_leading_zero),
    )


@pytest.mark.parametrize(
    ("text", "region"),
    [
        ("Call me at +1 425 882-8080 or (650) 253-0000 ext. 42 today!", "US"),
        ("Çağrı merkezi: +90 532 123 45 67 🚀 veya 0212 555 12 34.", "TR"),
        ("電話：03-3580-3311です。サポート: +81 3-3580-3311！", "JP"),
        ("🚀📱 Contact +44 20 7946 0000 or 020 7946 0001 right now.", "GB"),
        ("Bad grouping 65 02 53 00 00 vs 650 2530000 vs 650 253 0000", "US"),
        # Alternate formats (DE, AT, BR, RU, GB)
        ("Germany alt: 030 1234 5678, 030/123456, 030-12345678", "DE"),
        ("Austria alt: +43 1 58058 0 and 01 580 580", "AT"),
        ("Brazil: 0xx15 11 91234-5678 and (11) 2345-6789 and 11 98765 4321", "BR"),
        ("Russia: +7 (495) 123-45-67 and 8 495 123 45 67", "RU"),
        ("UK alt: 020 7946 0000 and +44 207 946 0000 and 0207-946-0000", "GB"),
        # False positives that must be rejected consistently
        ("Date 2026-12-07 14:30:00 and 12/07/2026 and p. 211-227 (2003)", "US"),
        ("Price $6502530000 or €4930123456 or abc6502530000 or 6502530000%", "US"),
        # Inner-match separation cases
        ("Two numbers: 650-253-0000/425-882-8080 and (650) 253-0000 (425) 882-8080", "US"),
        ("Local 253-0000 and full +1 650-253-0000", "US"),
        ("International only: +39 02 3661 8300 and +54 9 11 2345-6789", None),
    ],
)
@pytest.mark.parametrize(("ox_len", "up_len"), LENIENCIES)
def test_matcher_differential_parity_all_leniencies(
    text: str, region: str | None, ox_len: int, up_len: int
) -> None:
    ox_matches = list(ox.PhoneNumberMatcher(text, region, leniency=ox_len))
    up_matches = list(up.PhoneNumberMatcher(text, region, leniency=up_len))
    assert [_match_tuple(m) for m in ox_matches] == [_match_tuple(m) for m in up_matches]
    for m in ox_matches:
        # Verify exact Python Unicode codepoint slicing matches raw_string.
        assert text[m.start : m.end] == m.raw_string


def test_matcher_iterator_protocol_max_tries_and_min_candidate_length() -> None:
    text = "Short 650-253-0000 and longer +1 425 882-8080 here"
    ox_m = ox.PhoneNumberMatcher(text, "US", min_candidate_length=15)
    up_m = up.PhoneNumberMatcher(text, "US", min_candidate_length=15)

    assert ox_m.has_next() is True
    assert up_m.has_next() is True
    first_ox = ox_m.next()
    first_up = up_m.next()
    assert _match_tuple(first_ox) == _match_tuple(first_up)
    assert first_ox.raw_string == "+1 425 882-8080"
    assert ox_m.has_next() is False
    with pytest.raises(StopIteration):
        ox_m.next()

    # Standard Python next(iter(...)) protocol.
    it = iter(ox.PhoneNumberMatcher("A: +1 650-253-0000 B: +1 425-882-8080", "US"))
    m1 = next(it)
    m2 = next(it)
    assert m1.raw_string == "+1 650-253-0000"
    assert m2.raw_string == "+1 425-882-8080"
    with pytest.raises(StopIteration):
        next(it)

    # max_tries = 0 yields no matches; negative max_tries raises ValueError.
    assert list(ox.PhoneNumberMatcher("+1 650-253-0000", "US", max_tries=0)) == []
    with pytest.raises(ValueError):
        ox.PhoneNumberMatcher("+1 650-253-0000", "US", max_tries=-1)

    # Match equality, str, repr.
    assert m1 == m1
    assert m1 != m2
    assert f"PhoneNumberMatch [{m1.start},{m1.end}) {m1.raw_string}" == str(m1)
    assert "PhoneNumberMatch(" in repr(m1)


@pytest.mark.parametrize(
    ("region", "sequence"),
    [
        ("US", "6502530000"),
        ("US", "16502530000"),
        ("US", "+16502530000"),
        ("US", "011442079460000"),
        ("US", "650-253-0000"),  # user-entered formatting disables AYTF
        ("GB", "02079460000"),
        ("GB", "+442079460000"),
        ("TR", "05321234567"),
        ("TR", "+905321234567"),
        ("DE", "03012345678"),
        ("DE", "+493012345678"),
        ("BR", "01511987654321"),
        ("BR", "11987654321"),
        ("AR", "0111523456789"),
        ("AR", "+5491123456789"),
        ("IT", "0236618300"),
        ("IT", "+390236618300"),
        ("JP", "0335803311"),
        ("JP", "+81335803311"),
        ("ZZ", "+442079460000"),
        # Fullwidth digits & fullwidth plus sign
        ("US", "\uFF16\uFF15\uFF10\uFF12\uFF15\uFF13\uFF10\uFF10\uFF10\uFF10"),
        ("US", "\uFF0B16502530000"),
    ],
)
def test_as_you_type_formatter_every_keystroke_and_remembered_position(
    region: str, sequence: str
) -> None:
    # Verify plain input_digit on every keystroke, plus remember_position at every index.
    for remember_idx in range(len(sequence)):
        ox_f = ox.AsYouTypeFormatter(region)
        up_f = up.AsYouTypeFormatter(region)
        for idx, ch in enumerate(sequence):
            rem = idx == remember_idx
            ox_out = ox_f.input_digit(ch, remember_position=rem)
            up_out = up_f.input_digit(ch, remember_position=rem)
            assert ox_out == up_out, (
                f"region={region} seq={sequence!r} step={idx} rem={remember_idx}: "
                f"{ox_out!r} != {up_out!r}"
            )
            if idx >= remember_idx:
                assert ox_f.get_remembered_position() == up_f.get_remembered_position(), (
                    f"region={region} seq={sequence!r} step={idx} rem={remember_idx}"
                )


def test_as_you_type_formatter_clear_and_reuse() -> None:
    ox_f = ox.AsYouTypeFormatter("US")
    up_f = up.AsYouTypeFormatter("US")
    for ch in "+442079460000":
        assert ox_f.input_digit(ch) == up_f.input_digit(ch)
    ox_f.clear()
    up_f.clear()
    for i, ch in enumerate("6502530000"):
        rem = i == 3
        assert ox_f.input_digit(ch, remember_position=rem) == up_f.input_digit(
            ch, remember_position=rem
        )
    assert ox_f.get_remembered_position() == up_f.get_remembered_position()
