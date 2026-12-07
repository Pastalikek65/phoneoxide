"""Strict differential parity suite: phoneoxide vs upstream phonenumbers==9.0.45.

Covers all 245 geographic territories, all 9 non-geographical calling codes ("001"),
all 11 PhoneNumberType variants, all 4 PhoneNumberFormat variants, and Google
libphonenumber's tricky regional/RFC3966/Unicode/vanity/extension/error edge cases.
"""

from __future__ import annotations

import phonenumbers as up
import phoneoxide as ox
import pytest

ALL_FORMATS = (
    (ox.PhoneNumberFormat.E164, up.PhoneNumberFormat.E164),
    (ox.PhoneNumberFormat.INTERNATIONAL, up.PhoneNumberFormat.INTERNATIONAL),
    (ox.PhoneNumberFormat.NATIONAL, up.PhoneNumberFormat.NATIONAL),
    (ox.PhoneNumberFormat.RFC3966, up.PhoneNumberFormat.RFC3966),
)

ALL_TYPES = (
    (ox.PhoneNumberType.FIXED_LINE, up.PhoneNumberType.FIXED_LINE),
    (ox.PhoneNumberType.MOBILE, up.PhoneNumberType.MOBILE),
    (ox.PhoneNumberType.FIXED_LINE_OR_MOBILE, up.PhoneNumberType.FIXED_LINE_OR_MOBILE),
    (ox.PhoneNumberType.TOLL_FREE, up.PhoneNumberType.TOLL_FREE),
    (ox.PhoneNumberType.PREMIUM_RATE, up.PhoneNumberType.PREMIUM_RATE),
    (ox.PhoneNumberType.SHARED_COST, up.PhoneNumberType.SHARED_COST),
    (ox.PhoneNumberType.VOIP, up.PhoneNumberType.VOIP),
    (ox.PhoneNumberType.PERSONAL_NUMBER, up.PhoneNumberType.PERSONAL_NUMBER),
    (ox.PhoneNumberType.PAGER, up.PhoneNumberType.PAGER),
    (ox.PhoneNumberType.UAN, up.PhoneNumberType.UAN),
    (ox.PhoneNumberType.VOICEMAIL, up.PhoneNumberType.VOICEMAIL),
    (ox.PhoneNumberType.UNKNOWN, up.PhoneNumberType.UNKNOWN),
)

CALLER_REGIONS = ("US", "GB", "TR", "DE", "RU", "JP", "ZZ")


def _assert_numbers_equal(ox_num: object, up_num: object, context: str = "") -> None:
    if ox_num is None or up_num is None:
        assert ox_num is None and up_num is None, f"{context}: ox={ox_num!r} vs up={up_num!r}"
        return
    assert ox_num.country_code == up_num.country_code, f"{context}: country_code"  # type: ignore[attr-defined]
    assert ox_num.national_number == up_num.national_number, f"{context}: national_number"  # type: ignore[attr-defined]
    assert ox_num.extension == up_num.extension, f"{context}: extension"  # type: ignore[attr-defined]
    assert bool(ox_num.italian_leading_zero) == bool(up_num.italian_leading_zero), (  # type: ignore[attr-defined]
        f"{context}: italian_leading_zero"
    )
    assert ox_num.number_of_leading_zeros == up_num.number_of_leading_zeros, (  # type: ignore[attr-defined]
        f"{context}: number_of_leading_zeros"
    )
    assert ox_num.raw_input == up_num.raw_input, f"{context}: raw_input"  # type: ignore[attr-defined]
    assert int(ox_num.country_code_source) == int(up_num.country_code_source), (  # type: ignore[attr-defined]
        f"{context}: country_code_source"
    )
    assert (
        ox_num.preferred_domestic_carrier_code  # type: ignore[attr-defined]
        == up_num.preferred_domestic_carrier_code  # type: ignore[attr-defined]
    ), f"{context}: preferred_domestic_carrier_code"


def _assert_full_parity(
    ox_num: ox.PhoneNumber,
    up_num: up.PhoneNumber,
    region: str | None,
    context: str,
) -> None:
    _assert_numbers_equal(ox_num, up_num, context)
    assert ox.is_valid_number(ox_num) == up.is_valid_number(up_num), f"{context}: is_valid"
    if region is not None:
        assert ox.is_valid_number_for_region(ox_num, region) == up.is_valid_number_for_region(
            up_num, region
        ), f"{context}: is_valid_for_region({region})"
    assert ox.is_possible_number(ox_num) == up.is_possible_number(up_num), f"{context}: possible"
    assert int(ox.is_possible_number_with_reason(ox_num)) == int(
        up.is_possible_number_with_reason(up_num)
    ), f"{context}: possible_reason"
    assert int(ox.number_type(ox_num)) == int(up.number_type(up_num)), f"{context}: number_type"
    assert ox.region_code_for_number(ox_num) == up.region_code_for_number(up_num), (
        f"{context}: region_code_for_number"
    )
    assert ox.national_significant_number(ox_num) == up.national_significant_number(up_num), (
        f"{context}: nsn"
    )
    assert ox.can_be_internationally_dialled(ox_num) == up.can_be_internationally_dialled(up_num), (
        f"{context}: can_be_internationally_dialled"
    )
    assert ox.is_number_geographical(ox_num) == up.is_number_geographical(up_num), (
        f"{context}: is_number_geographical"
    )
    assert ox.length_of_geographical_area_code(ox_num) == up.length_of_geographical_area_code(
        up_num
    ), f"{context}: area_code_len"
    assert ox.length_of_national_destination_code(ox_num) == up.length_of_national_destination_code(
        up_num
    ), f"{context}: ndc_len"

    for ox_fmt, up_fmt in ALL_FORMATS:
        assert ox.format_number(ox_num, ox_fmt) == up.format_number(up_num, up_fmt), (
            f"{context}: format_number({ox_fmt})"
        )


def test_supported_regions_and_country_code_tables_match_upstream() -> None:
    assert ox.UNKNOWN_REGION == up.UNKNOWN_REGION == "ZZ"
    assert ox.REGION_CODE_FOR_NON_GEO_ENTITY == up.REGION_CODE_FOR_NON_GEO_ENTITY == "001"
    assert set(ox.SUPPORTED_REGIONS) == set(up.SUPPORTED_REGIONS)
    assert len(ox.SUPPORTED_REGIONS) == 245

    assert set(ox.COUNTRY_CODE_TO_REGION_CODE.keys()) == set(up.COUNTRY_CODE_TO_REGION_CODE.keys())
    assert len(ox.COUNTRY_CODE_TO_REGION_CODE) == 215
    for cc, up_regions in up.COUNTRY_CODE_TO_REGION_CODE.items():
        assert tuple(ox.COUNTRY_CODE_TO_REGION_CODE[cc]) == tuple(up_regions), f"cc={cc}"
        assert ox.region_code_for_country_code(cc) == up.region_code_for_country_code(cc)
        assert ox.region_codes_for_country_code(cc) == up.region_codes_for_country_code(cc)
        assert isinstance(ox.region_codes_for_country_code(cc), tuple)

    # Unknown calling codes & regions.
    assert ox.region_code_for_country_code(0) == up.region_code_for_country_code(0) == "ZZ"
    assert ox.region_code_for_country_code(999) == up.region_code_for_country_code(999) == "ZZ"
    assert ox.region_codes_for_country_code(999) == up.region_codes_for_country_code(999) == ()
    assert ox.country_code_for_region("ZZ") == up.country_code_for_region("ZZ") == 0
    assert ox.country_code_for_region("001") == up.country_code_for_region("001") == 0
    assert ox.country_code_for_region("us") == up.country_code_for_region("us") == 0
    with pytest.raises(Exception):
        ox.country_code_for_valid_region("ZZ")


def test_all_245_geo_territories_full_differential_parity() -> None:
    for region in sorted(up.SUPPORTED_REGIONS):
        assert ox.country_code_for_region(region) == up.country_code_for_region(region)
        assert ox.country_code_for_valid_region(region) == up.country_code_for_valid_region(region)
        assert ox.is_nanpa_country(region) == up.is_nanpa_country(region)
        assert ox.ndd_prefix_for_region(region, False) == up.ndd_prefix_for_region(region, False)
        assert ox.ndd_prefix_for_region(region, True) == up.ndd_prefix_for_region(region, True)

        # Default fixed-line example number.
        ox_ex = ox.example_number(region)
        up_ex = up.example_number(region)
        _assert_numbers_equal(ox_ex, up_ex, f"example_number({region})")
        if ox_ex is not None and up_ex is not None:
            _assert_full_parity(ox_ex, up_ex, region, f"example({region})")

            # Round-trip E164 & NATIONAL parsing with keep_raw_input=True.
            e164 = up.format_number(up_ex, up.PhoneNumberFormat.E164)
            nat = up.format_number(up_ex, up.PhoneNumberFormat.NATIONAL)
            for raw, reg_arg in ((e164, None), (nat, region)):
                ox_p = ox.parse(raw, reg_arg, keep_raw_input=True)
                up_p = up.parse(raw, reg_arg, keep_raw_input=True)
                _assert_numbers_equal(ox_p, up_p, f"parse({raw!r}, {reg_arg!r})")
                assert ox.format_in_original_format(ox_p, region) == up.format_in_original_format(
                    up_p, region
                ), f"format_in_original_format({raw!r}, {region})"

            # Cross-region out-of-country & mobile dialing parity.
            for caller in CALLER_REGIONS:
                assert ox.format_out_of_country_calling_number(
                    ox_ex, caller
                ) == up.format_out_of_country_calling_number(
                    up_ex, caller
                ), f"ooc({region}->{caller})"
                assert ox.format_number_for_mobile_dialing(
                    ox_ex, caller, True
                ) == up.format_number_for_mobile_dialing(
                    up_ex, caller, True
                ), f"mobile_dial_fmt({region}->{caller})"
                assert ox.format_number_for_mobile_dialing(
                    ox_ex, caller, False
                ) == up.format_number_for_mobile_dialing(
                    up_ex, caller, False
                ), f"mobile_dial_raw({region}->{caller})"

        # Invalid example number parity.
        ox_inv = ox.invalid_example_number(region)
        up_inv = up.invalid_example_number(region)
        _assert_numbers_equal(ox_inv, up_inv, f"invalid_example({region})")
        if ox_inv is not None and up_inv is not None:
            assert ox.is_valid_number(ox_inv) is False
            assert up.is_valid_number(up_inv) is False

        # All 11 specific number types + UNKNOWN.
        for ox_t, up_t in ALL_TYPES:
            ox_typed = ox.example_number_for_type(region, ox_t)
            up_typed = up.example_number_for_type(region, up_t)
            _assert_numbers_equal(ox_typed, up_typed, f"example_for_type({region}, {ox_t})")
            if ox_typed is not None and up_typed is not None:
                assert int(ox.number_type(ox_typed)) == int(up.number_type(up_typed))
                assert int(ox.is_possible_number_for_type_with_reason(ox_typed, ox_t)) == int(
                    up.is_possible_number_for_type_with_reason(up_typed, up_t)
                )
                assert ox.is_possible_number_for_type(ox_typed, ox_t) == up.is_possible_number_for_type(
                    up_typed, up_t
                )


def test_all_9_non_geo_entities_differential_parity() -> None:
    non_geo_ccs = sorted(
        cc
        for cc, regions in up.COUNTRY_CODE_TO_REGION_CODE.items()
        if regions == (up.REGION_CODE_FOR_NON_GEO_ENTITY,)
    )
    assert len(non_geo_ccs) == 9
    for cc in non_geo_ccs:
        ox_ex = ox.example_number_for_non_geo_entity(cc)
        up_ex = up.example_number_for_non_geo_entity(cc)
        _assert_numbers_equal(ox_ex, up_ex, f"non_geo({cc})")
        if ox_ex is not None and up_ex is not None:
            _assert_full_parity(ox_ex, up_ex, "001", f"non_geo({cc})")
            for caller in ("US", "GB", "TR", "RU", "ZZ"):
                assert ox.format_out_of_country_calling_number(
                    ox_ex, caller
                ) == up.format_out_of_country_calling_number(up_ex, caller)

    assert ox.example_number("001") is None
    assert ox.invalid_example_number("001") is None
    assert ox.example_number_for_non_geo_entity(1) is None

    # example_number_for_type(None, ...) returns some valid number of that type.
    for ox_t, up_t in (
        (ox.PhoneNumberType.FIXED_LINE, up.PhoneNumberType.FIXED_LINE),
        (ox.PhoneNumberType.MOBILE, up.PhoneNumberType.MOBILE),
        (ox.PhoneNumberType.TOLL_FREE, up.PhoneNumberType.TOLL_FREE),
    ):
        num = ox.example_number_for_type(None, ox_t)
        assert num is not None
        assert ox.is_valid_number(num)


@pytest.mark.parametrize(
    ("raw", "region"),
    [
        # US / CA shared NANPA & vanity alpha & 7-digit local
        ("+1 650-253-0000", None),
        ("(650) 253-0000", "US"),
        ("1-800-FLOWERS", "US"),
        ("1-800-MICROSOFT", "US"),
        ("253-0000", "US"),
        ("+1 416 555 0199", None),
        ("416-555-0199", "CA"),
        # Argentina mobile 9 / 15 transformation
        ("+54 9 11 2345-6789", None),
        ("011 15 2345-6789", "AR"),
        ("011 4345-6789", "AR"),
        # Italy leading zero preservation
        ("+39 02 3661 8300", None),
        ("02 3661 8300", "IT"),
        ("+39 06 6982", None),
        # Brazil $2 carrier code transform & mobile
        ("015 11 98765-4321", "BR"),
        ("021 11 2345-6789", "BR"),
        ("+55 11 98765-4321", None),
        # RU / KZ shared calling code 7 + preferred international prefix 8~10
        ("+7 495 123-45-67", None),
        ("8 (495) 123-45-67", "RU"),
        ("+7 727 250 0000", None),
        ("8 727 250 0000", "KZ"),
        # GB / TR / DE / JP / IN / CN / AU
        ("+44 20 7946 0000", None),
        ("020 7946 0000", "GB"),
        ("011 44 20 7946 0000", "US"),
        ("0532 123 45 67", "TR"),
        ("+90 (212) 555 12 34", None),
        ("030 12345678", "DE"),
        ("+49 (0) 30 12345678", None),
        ("03-3580-3311", "JP"),
        ("+91 98765 43210", None),
        ("+86 138 0013 8000", None),
        ("+61 2 9374 4000", None),
        # RFC 3966: global phone-context, domain phone-context, isub, ext
        ("tel:+1-650-253-0000;ext=1234", None),
        ("tel:253-0000;phone-context=+1-650", "US"),
        ("tel:650-253-0000;phone-context=example.com", "US"),
        ("tel:+1-650-253-0000;isub=1411", None),
        ("tel:+44-20-7946-0000;ext=99;phone-context=uk.example.org", None),
        # Unicode digits (Arabic-Indic, Persian, Devanagari, Fullwidth)
        ("+\u0661 \u0666\u0665\u0660 \u0662\u0665\u0663 \u0660\u0660\u0660\u0660", None),
        ("\u06F0\u06F5\u06F3\u06F2 \u06F1\u06F2\u06F3 \u06F4\u06F5 \u06F6\u06F7", "TR"),
        ("\u0966\u0969\u0966 \u0967\u0968\u0969\u096A\u096B\u096C", "DE"),
        ("\uFF0B\uFF11 \uFF16\uFF15\uFF10-\uFF12\uFF15\uFF13-\uFF10\uFF10\uFF10\uFF10", None),
        # Extensions: ext., x, #, ;ext=, Cyrillic доб., Spanish anexo, comma autodial
        ("+1 650-253-0000 ext. 123", None),
        ("+1 650-253-0000 x456", None),
        ("+1 650-253-0000 #789", None),
        ("+1 650-253-0000;ext=0042", None),
        ("+7 495 123-45-67 \u0434\u043E\u0431. 15", None),
        ("+34 91 123 45 67 anexo 88", None),
        ("+1 650-253-0000,,9876", None),
    ],
)
def test_regional_and_syntax_edge_cases_parity(raw: str, region: str | None) -> None:
    for keep_raw in (False, True):
        ox_num = ox.parse(raw, region, keep_raw_input=keep_raw)
        up_num = up.parse(raw, region, keep_raw_input=keep_raw)
        _assert_full_parity(ox_num, up_num, region, f"{raw!r} keep={keep_raw}")
        if keep_raw:
            caller = region or "US"
            assert ox.format_in_original_format(ox_num, caller) == up.format_in_original_format(
                up_num, caller
            )
            assert ox.format_out_of_country_keeping_alpha_chars(
                ox_num, caller
            ) == up.format_out_of_country_keeping_alpha_chars(up_num, caller)


def test_carrier_code_formatting_and_alpha_and_truncation_parity() -> None:
    br_ox = ox.parse("015 11 98765-4321", "BR", keep_raw_input=True)
    br_up = up.parse("015 11 98765-4321", "BR", keep_raw_input=True)
    assert ox.format_national_number_with_carrier_code(
        br_ox, "15"
    ) == up.format_national_number_with_carrier_code(br_up, "15")
    assert ox.format_national_number_with_preferred_carrier_code(
        br_ox, "99"
    ) == up.format_national_number_with_preferred_carrier_code(br_up, "99")

    br_no_cc_ox = ox.parse("+55 11 98765-4321")
    br_no_cc_up = up.parse("+55 11 98765-4321")
    assert ox.format_national_number_with_preferred_carrier_code(
        br_no_cc_ox, "21"
    ) == up.format_national_number_with_preferred_carrier_code(br_no_cc_up, "21")

    for text in ("1-800-FLOWERS", "1-800-MICROSOFT", "650-253-0000", "abc", "12-AB"):
        assert ox.is_alpha_number(text) == up.is_alpha_number(text), text
        assert ox.normalize_digits_only(text) == up.normalize_digits_only(text), text
        assert ox.normalize_diallable_chars_only(text) == up.normalize_diallable_chars_only(
            text
        ), text
        assert ox.convert_alpha_characters_in_number(text) == up.convert_alpha_characters_in_number(
            text
        ), text

    # parse(..., numobj=existing) mutates in-place and returns the same object.
    target_ox = ox.PhoneNumber()
    target_up = up.PhoneNumber()
    ret_ox = ox.parse("+90 532 123 45 67", None, numobj=target_ox)
    ret_up = up.parse("+90 532 123 45 67", None, numobj=target_up)
    assert ret_ox is target_ox
    _assert_numbers_equal(target_ox, ret_up, "parse numobj")

    # truncate_too_long_number mutates in-place.
    long_ox = ox.parse("+1 650 253 0000 999")
    long_up = up.parse("+1 650 253 0000 999")
    assert ox.truncate_too_long_number(long_ox) == up.truncate_too_long_number(long_up) is True
    _assert_numbers_equal(long_ox, long_up, "truncate_too_long_number")


def test_is_number_match_all_five_match_types() -> None:
    pairs = [
        ("+1 650-253-0000", "+16502530000", up.MatchType.EXACT_MATCH),
        ("+1 650-253-0000", "650-253-0000", up.MatchType.NSN_MATCH),
        ("+1 650-253-0000", "253-0000", up.MatchType.SHORT_NSN_MATCH),
        ("+1 650-253-0000", "+1 650-253-0001", up.MatchType.NO_MATCH),
        ("+1 650-253-0000", "not-a-phone", up.MatchType.NOT_A_NUMBER),
        ("+1 650-253-0000 ext. 1", "+1 650-253-0000 ext. 2", up.MatchType.NO_MATCH),
        ("+1 650-253-0000 ext. 1", "+1 650-253-0000", up.MatchType.SHORT_NSN_MATCH),
        ("+39 02 3661 8300", "+39 2 3661 8300", up.MatchType.SHORT_NSN_MATCH),
    ]
    for s1, s2, expected in pairs:
        assert int(ox.is_number_match(s1, s2)) == int(up.is_number_match(s1, s2)) == int(expected)

    n1_ox = ox.parse("+1 650-253-0000")
    n1_up = up.parse("+1 650-253-0000")
    n2_ox = ox.parse("+1 650-253-0000")
    n2_up = up.parse("+1 650-253-0000")
    assert int(ox.is_number_match(n1_ox, n2_ox)) == int(up.is_number_match(n1_up, n2_up))
    assert int(ox.is_number_match(n1_ox, "650-253-0000")) == int(
        up.is_number_match(n1_up, "650-253-0000")
    )
    assert int(ox.is_number_match("650-253-0000", n1_ox)) == int(
        up.is_number_match("650-253-0000", n1_up)
    )
    # FrozenPhoneNumber also works in is_number_match.
    frozen = ox.FrozenPhoneNumber(n1_ox)
    assert int(ox.is_number_match(frozen, n2_ox)) == int(ox.MatchType.EXACT_MATCH)


@pytest.mark.parametrize(
    ("raw", "region", "expected_code"),
    [
        ("650-253-0000", None, up.NumberParseException.INVALID_COUNTRY_CODE),
        ("650-253-0000", "ZZ", up.NumberParseException.INVALID_COUNTRY_CODE),
        ("+999 123 4567", None, up.NumberParseException.INVALID_COUNTRY_CODE),
        ("", "US", up.NumberParseException.NOT_A_NUMBER),
        ("hello world", "US", up.NumberParseException.NOT_A_NUMBER),
        ("tel:12345;phone-context=", "US", up.NumberParseException.NOT_A_NUMBER),
        ("+12", "US", up.NumberParseException.NOT_A_NUMBER),
        ("011 1", "US", up.NumberParseException.TOO_SHORT_AFTER_IDD),
        ("011 12", "US", up.NumberParseException.TOO_SHORT_AFTER_IDD),
        ("+1 5", None, up.NumberParseException.NOT_A_NUMBER),
        ("+44 5", None, up.NumberParseException.TOO_SHORT_NSN),
        ("1" * 251, "US", up.NumberParseException.TOO_LONG),
        ("+1 " + "5" * 18, None, up.NumberParseException.TOO_LONG),
    ],
)
def test_all_five_number_parse_exception_codes(
    raw: str, region: str | None, expected_code: int
) -> None:
    with pytest.raises(up.NumberParseException) as up_exc:
        up.parse(raw, region)
    with pytest.raises(ox.NumberParseException) as ox_exc:
        ox.parse(raw, region)

    assert up_exc.value.error_type == expected_code
    assert ox_exc.value.error_type == up_exc.value.error_type
    assert str(ox_exc.value) == str(up_exc.value)
    assert ox.is_possible_number_string(raw, region or "ZZ") == up.is_possible_number_string(
        raw, region or "ZZ"
    )
