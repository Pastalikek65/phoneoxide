"""Zero-ReDoS, low-memory Rust drop-in accelerator for Python's ``phonenumbers``."""

from __future__ import annotations

from typing import Final

from phoneoxide._exceptions import NumberParseException
from phoneoxide._phoneoxide import (
    COUNTRY_CODE_TO_REGION_CODE,
    COUNTRY_CODES_FOR_NON_GEO_REGIONS,
    METADATA_VERSION,
    REGION_CODE_FOR_NON_GEO_ENTITY,
    SUPPORTED_REGIONS,
    UNKNOWN_REGION,
    AsYouTypeFormatter,
    FrozenPhoneNumber,
    PhoneNumber,
    PhoneNumberMatch,
    PhoneNumberMatcher,
    __version__,
    can_be_internationally_dialled,
    convert_alpha_characters_in_number,
    country_code_for_region,
    country_code_for_valid_region,
    country_mobile_token,
    example_number,
    example_number_for_non_geo_entity,
    example_number_for_type,
    format_batch,
    format_in_original_format,
    format_national_number_with_carrier_code,
    format_national_number_with_preferred_carrier_code,
    format_number,
    format_number_for_mobile_dialing,
    format_out_of_country_calling_number,
    format_out_of_country_keeping_alpha_chars,
    invalid_example_number,
    is_alpha_number,
    is_mobile_number_portable_region,
    is_nanpa_country,
    is_number_geographical,
    is_number_match,
    is_number_type_geographical,
    is_possible_number,
    is_possible_number_for_type,
    is_possible_number_for_type_with_reason,
    is_possible_number_string,
    is_possible_number_with_reason,
    is_valid_number,
    is_valid_number_for_region,
    length_of_geographical_area_code,
    length_of_national_destination_code,
    national_significant_number,
    ndd_prefix_for_region,
    normalize_diallable_chars_only,
    normalize_digits_only,
    normalize_e164_batch,
    number_type,
    parse,
    parse_batch,
    region_code_for_country_code,
    region_code_for_number,
    region_codes_for_country_code,
    supported_calling_codes,
    supported_types_for_non_geo_entity,
    supported_types_for_region,
    truncate_too_long_number,
    validate_batch,
)


class PhoneNumberFormat:
    """Output phone number format matching ``phonenumbers.PhoneNumberFormat``."""

    E164: Final[int] = 0
    INTERNATIONAL: Final[int] = 1
    NATIONAL: Final[int] = 2
    RFC3966: Final[int] = 3

    @classmethod
    def to_string(cls, val: int) -> str:
        """Return a string representation of a ``PhoneNumberFormat`` value."""
        if val == cls.E164:
            return "E164"
        if val == cls.INTERNATIONAL:
            return "INTERNATIONAL"
        if val == cls.NATIONAL:
            return "NATIONAL"
        if val == cls.RFC3966:
            return "RFC3966"
        return f"INVALID ({val})"


class PhoneNumberType:
    """Type of phone numbers matching ``phonenumbers.PhoneNumberType``."""

    FIXED_LINE: Final[int] = 0
    MOBILE: Final[int] = 1
    FIXED_LINE_OR_MOBILE: Final[int] = 2
    TOLL_FREE: Final[int] = 3
    PREMIUM_RATE: Final[int] = 4
    SHARED_COST: Final[int] = 5
    VOIP: Final[int] = 6
    PERSONAL_NUMBER: Final[int] = 7
    PAGER: Final[int] = 8
    UAN: Final[int] = 9
    VOICEMAIL: Final[int] = 10
    UNKNOWN: Final[int] = 99

    @classmethod
    def values(cls) -> tuple[int, ...]:
        """Return all valid ``PhoneNumberType`` integer discriminants."""
        return (
            cls.FIXED_LINE,
            cls.MOBILE,
            cls.FIXED_LINE_OR_MOBILE,
            cls.TOLL_FREE,
            cls.PREMIUM_RATE,
            cls.SHARED_COST,
            cls.VOIP,
            cls.PERSONAL_NUMBER,
            cls.PAGER,
            cls.UAN,
            cls.VOICEMAIL,
            cls.UNKNOWN,
        )

    @classmethod
    def to_string(cls, val: int) -> str:
        """Return a string representation of a ``PhoneNumberType`` value."""
        if val == cls.FIXED_LINE:
            return "FIXED_LINE"
        if val == cls.MOBILE:
            return "MOBILE"
        if val == cls.FIXED_LINE_OR_MOBILE:
            return "FIXED_LINE_OR_MOBILE"
        if val == cls.TOLL_FREE:
            return "TOLL_FREE"
        if val == cls.PREMIUM_RATE:
            return "PREMIUM_RATE"
        if val == cls.SHARED_COST:
            return "SHARED_COST"
        if val == cls.VOIP:
            return "VOIP"
        if val == cls.PERSONAL_NUMBER:
            return "PERSONAL_NUMBER"
        if val == cls.PAGER:
            return "PAGER"
        if val == cls.UAN:
            return "UAN"
        if val == cls.VOICEMAIL:
            return "VOICEMAIL"
        if val == cls.UNKNOWN:
            return "UNKNOWN"
        return f"INVALID ({val})"


class ValidationResult:
    """Possible outcomes when testing if a ``PhoneNumber`` is a possible number."""

    IS_POSSIBLE: Final[int] = 0
    INVALID_COUNTRY_CODE: Final[int] = 1
    TOO_SHORT: Final[int] = 2
    TOO_LONG: Final[int] = 3
    IS_POSSIBLE_LOCAL_ONLY: Final[int] = 4
    INVALID_LENGTH: Final[int] = 5

    @classmethod
    def to_string(cls, val: int) -> str:
        """Return a string representation of a ``ValidationResult`` value."""
        if val == cls.IS_POSSIBLE:
            return "IS_POSSIBLE"
        if val == cls.IS_POSSIBLE_LOCAL_ONLY:
            return "IS_POSSIBLE_LOCAL_ONLY"
        if val == cls.INVALID_COUNTRY_CODE:
            return "INVALID_COUNTRY_CODE"
        if val == cls.TOO_SHORT:
            return "TOO_SHORT"
        if val == cls.INVALID_LENGTH:
            return "INVALID_LENGTH"
        if val == cls.TOO_LONG:
            return "TOO_LONG"
        return f"INVALID ({val})"


class MatchType:
    """Types of phone number matches matching ``phonenumbers.MatchType``."""

    NOT_A_NUMBER: Final[int] = 0
    NO_MATCH: Final[int] = 1
    SHORT_NSN_MATCH: Final[int] = 2
    NSN_MATCH: Final[int] = 3
    EXACT_MATCH: Final[int] = 4

    @classmethod
    def to_string(cls, val: int) -> str:
        """Return a string representation of a ``MatchType`` value."""
        if val == cls.NOT_A_NUMBER:
            return "NOT_A_NUMBER"
        if val == cls.NO_MATCH:
            return "NO_MATCH"
        if val == cls.SHORT_NSN_MATCH:
            return "SHORT_NSN_MATCH"
        if val == cls.NSN_MATCH:
            return "NSN_MATCH"
        if val == cls.EXACT_MATCH:
            return "EXACT_MATCH"
        return f"INVALID ({val})"


class CountryCodeSource:
    """The source from which a ``PhoneNumber.country_code`` was derived."""

    UNSPECIFIED: Final[int] = 0
    FROM_NUMBER_WITH_PLUS_SIGN: Final[int] = 1
    FROM_NUMBER_WITH_IDD: Final[int] = 5
    FROM_NUMBER_WITHOUT_PLUS_SIGN: Final[int] = 10
    FROM_DEFAULT_COUNTRY: Final[int] = 20

    @classmethod
    def to_string(cls, val: int) -> str:
        """Return a string representation of a ``CountryCodeSource`` value."""
        if val == cls.UNSPECIFIED:
            return "UNSPECIFIED"
        if val == cls.FROM_NUMBER_WITH_PLUS_SIGN:
            return "FROM_NUMBER_WITH_PLUS_SIGN"
        if val == cls.FROM_NUMBER_WITH_IDD:
            return "FROM_NUMBER_WITH_IDD"
        if val == cls.FROM_NUMBER_WITHOUT_PLUS_SIGN:
            return "FROM_NUMBER_WITHOUT_PLUS_SIGN"
        if val == cls.FROM_DEFAULT_COUNTRY:
            return "FROM_DEFAULT_COUNTRY"
        return f"INVALID ({val})"


class Leniency:
    """Leniency levels when finding potential phone numbers in text segments."""

    POSSIBLE: Final[int] = 0
    VALID: Final[int] = 1
    STRICT_GROUPING: Final[int] = 2
    EXACT_GROUPING: Final[int] = 3

    @classmethod
    def to_string(cls, val: int) -> str:
        """Return a string representation of a ``Leniency`` value."""
        if val == cls.POSSIBLE:
            return "POSSIBLE"
        if val == cls.VALID:
            return "VALID"
        if val == cls.STRICT_GROUPING:
            return "STRICT_GROUPING"
        if val == cls.EXACT_GROUPING:
            return "EXACT_GROUPING"
        return f"INVALID ({val})"


__all__ = [
    "COUNTRY_CODES_FOR_NON_GEO_REGIONS",
    "COUNTRY_CODE_TO_REGION_CODE",
    "METADATA_VERSION",
    "REGION_CODE_FOR_NON_GEO_ENTITY",
    "SUPPORTED_REGIONS",
    "UNKNOWN_REGION",
    "AsYouTypeFormatter",
    "CountryCodeSource",
    "FrozenPhoneNumber",
    "Leniency",
    "MatchType",
    "NumberParseException",
    "PhoneNumber",
    "PhoneNumberFormat",
    "PhoneNumberMatch",
    "PhoneNumberMatcher",
    "PhoneNumberType",
    "ValidationResult",
    "__version__",
    "can_be_internationally_dialled",
    "convert_alpha_characters_in_number",
    "country_code_for_region",
    "country_code_for_valid_region",
    "country_mobile_token",
    "example_number",
    "example_number_for_non_geo_entity",
    "example_number_for_type",
    "format_batch",
    "format_in_original_format",
    "format_national_number_with_carrier_code",
    "format_national_number_with_preferred_carrier_code",
    "format_number",
    "format_number_for_mobile_dialing",
    "format_out_of_country_calling_number",
    "format_out_of_country_keeping_alpha_chars",
    "invalid_example_number",
    "is_alpha_number",
    "is_mobile_number_portable_region",
    "is_nanpa_country",
    "is_number_geographical",
    "is_number_match",
    "is_number_type_geographical",
    "is_possible_number",
    "is_possible_number_for_type",
    "is_possible_number_for_type_with_reason",
    "is_possible_number_string",
    "is_possible_number_with_reason",
    "is_valid_number",
    "is_valid_number_for_region",
    "length_of_geographical_area_code",
    "length_of_national_destination_code",
    "national_significant_number",
    "ndd_prefix_for_region",
    "normalize_diallable_chars_only",
    "normalize_digits_only",
    "normalize_e164_batch",
    "number_type",
    "parse",
    "parse_batch",
    "region_code_for_country_code",
    "region_code_for_number",
    "region_codes_for_country_code",
    "supported_calling_codes",
    "supported_types_for_non_geo_entity",
    "supported_types_for_region",
    "truncate_too_long_number",
    "validate_batch",
]
