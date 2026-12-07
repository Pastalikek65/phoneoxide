from collections.abc import Iterable, Iterator
from typing import Any, Final, Literal, final, overload

__all__ = [
    "AsYouTypeFormatter",
    "COUNTRY_CODES_FOR_NON_GEO_REGIONS",
    "COUNTRY_CODE_TO_REGION_CODE",
    "FrozenPhoneNumber",
    "METADATA_VERSION",
    "PhoneNumber",
    "PhoneNumberMatch",
    "PhoneNumberMatcher",
    "REGION_CODE_FOR_NON_GEO_ENTITY",
    "SUPPORTED_REGIONS",
    "UNKNOWN_REGION",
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
__version__: Final[str]
METADATA_VERSION: Final[str]
UNKNOWN_REGION: Final[str]
REGION_CODE_FOR_NON_GEO_ENTITY: Final[str]
SUPPORTED_REGIONS: Final[frozenset[str]]
COUNTRY_CODES_FOR_NON_GEO_REGIONS: Final[frozenset[int]]
COUNTRY_CODE_TO_REGION_CODE: Final[dict[int, tuple[str, ...]]]

class PhoneNumber:
    country_code: int | None
    national_number: int | None
    extension: str | None
    italian_leading_zero: bool | None
    number_of_leading_zeros: int | None
    raw_input: str | None
    preferred_domestic_carrier_code: str | None

    @property
    def country_code_source(self) -> int: ...
    @country_code_source.setter
    def country_code_source(self, value: int | None) -> None: ...

    __hash__: None  # type: ignore[assignment]

    def __new__(
        cls,
        country_code: int | None = None,
        national_number: int | None = None,
        extension: str | None = None,
        italian_leading_zero: bool | None = None,
        number_of_leading_zeros: int | None = None,
        raw_input: str | None = None,
        country_code_source: int | None = ...,
        preferred_domestic_carrier_code: str | None = None,
    ) -> PhoneNumber: ...
    def clear(self) -> None: ...
    def merge_from(self, other: PhoneNumber | FrozenPhoneNumber) -> None: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self) -> str: ...
    def __str__(self) -> str: ...
    def __copy__(self) -> PhoneNumber: ...
    def __deepcopy__(self, memo: Any, /) -> PhoneNumber: ...
    def __reduce__(
        self,
    ) -> tuple[
        type[PhoneNumber],
        tuple[
            int | None,
            int | None,
            str | None,
            bool | None,
            int | None,
            str | None,
            int,
            str | None,
        ],
    ]: ...

@final
class FrozenPhoneNumber:
    @property
    def country_code(self) -> int | None: ...
    @property
    def national_number(self) -> int | None: ...
    @property
    def extension(self) -> str | None: ...
    @property
    def italian_leading_zero(self) -> bool | None: ...
    @property
    def number_of_leading_zeros(self) -> int | None: ...
    @property
    def raw_input(self) -> str | None: ...
    @property
    def country_code_source(self) -> int: ...
    @property
    def preferred_domestic_carrier_code(self) -> str | None: ...
    @overload
    def __new__(
        cls,
        country_code: PhoneNumber | FrozenPhoneNumber,
    ) -> FrozenPhoneNumber: ...
    @overload
    def __new__(
        cls,
        country_code: int | None = None,
        national_number: int | None = None,
        extension: str | None = None,
        italian_leading_zero: bool | None = None,
        number_of_leading_zeros: int | None = None,
        raw_input: str | None = None,
        country_code_source: int | None = ...,
        preferred_domestic_carrier_code: str | None = None,
    ) -> FrozenPhoneNumber: ...
    def clear(self) -> None: ...
    def merge_from(self, other: PhoneNumber | FrozenPhoneNumber) -> None: ...
    def __setattr__(self, name: str, value: Any, /) -> None: ...
    def __delattr__(self, name: str, /) -> None: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __hash__(self) -> int: ...
    def __repr__(self) -> str: ...
    def __str__(self) -> str: ...
    def __copy__(self) -> FrozenPhoneNumber: ...
    def __deepcopy__(self, memo: Any, /) -> FrozenPhoneNumber: ...
    def __reduce__(
        self,
    ) -> tuple[
        type[FrozenPhoneNumber],
        tuple[
            int | None,
            int | None,
            str | None,
            bool | None,
            int | None,
            str | None,
            int,
            str | None,
        ],
    ]: ...

@final
class PhoneNumberMatch:
    @property
    def start(self) -> int: ...
    @property
    def end(self) -> int: ...
    @property
    def raw_string(self) -> str: ...
    @property
    def number(self) -> PhoneNumber: ...
    def __new__(
        cls,
        start: int,
        raw_string: str,
        numobj: PhoneNumber | FrozenPhoneNumber,
    ) -> PhoneNumberMatch: ...
    def __eq__(self, value: object, /) -> bool: ...
    def __ne__(self, value: object, /) -> bool: ...
    def __repr__(self) -> str: ...
    def __str__(self) -> str: ...

@final
class PhoneNumberMatcher:
    def __new__(
        cls,
        text: str | None,
        region: str | None,
        leniency: int | None = ...,
        max_tries: int = 65535,
        min_candidate_length: int = 1,
    ) -> PhoneNumberMatcher: ...
    def has_next(self) -> bool: ...
    def next(self) -> PhoneNumberMatch: ...
    def __iter__(self) -> Iterator[PhoneNumberMatch]: ...
    def __next__(self) -> PhoneNumberMatch: ...

@final
class AsYouTypeFormatter:
    def __new__(cls, region_code: str) -> AsYouTypeFormatter: ...
    def clear(self) -> None: ...
    def input_digit(self, next_char: str, remember_position: bool = False) -> str: ...
    def get_remembered_position(self) -> int: ...

def parse(
    number: str | None,
    region: str | None = None,
    keep_raw_input: bool = False,
    numobj: PhoneNumber | None = None,
    _check_region: bool = True,
) -> PhoneNumber: ...
def is_valid_number(numobj: PhoneNumber | FrozenPhoneNumber) -> bool: ...
def is_valid_number_for_region(
    numobj: PhoneNumber | FrozenPhoneNumber,
    region_code: str | None,
) -> bool: ...
def is_possible_number(numobj: PhoneNumber | FrozenPhoneNumber) -> bool: ...
def is_possible_number_with_reason(numobj: PhoneNumber | FrozenPhoneNumber) -> int: ...
def is_possible_number_for_type(
    numobj: PhoneNumber | FrozenPhoneNumber,
    numtype: int,
) -> bool: ...
def is_possible_number_for_type_with_reason(
    numobj: PhoneNumber | FrozenPhoneNumber,
    numtype: int,
) -> int: ...
def is_possible_number_string(number: str, region_dialing_from: str) -> bool: ...
def format_number(numobj: PhoneNumber | FrozenPhoneNumber, num_format: int) -> str: ...
def format_in_original_format(
    numobj: PhoneNumber | FrozenPhoneNumber,
    region_calling_from: str,
) -> str: ...
def format_out_of_country_calling_number(
    numobj: PhoneNumber | FrozenPhoneNumber,
    region_calling_from: str,
) -> str: ...
def format_out_of_country_keeping_alpha_chars(
    numobj: PhoneNumber | FrozenPhoneNumber,
    region_calling_from: str,
) -> str: ...
def format_national_number_with_carrier_code(
    numobj: PhoneNumber | FrozenPhoneNumber,
    carrier_code: str,
) -> str: ...
def format_national_number_with_preferred_carrier_code(
    numobj: PhoneNumber | FrozenPhoneNumber,
    fallback_carrier_code: str,
) -> str: ...
def format_number_for_mobile_dialing(
    numobj: PhoneNumber | FrozenPhoneNumber,
    region_calling_from: str,
    with_formatting: bool,
) -> str: ...
def number_type(numobj: PhoneNumber | FrozenPhoneNumber) -> int: ...
def region_code_for_number(numobj: PhoneNumber | FrozenPhoneNumber) -> str | None: ...
def region_code_for_country_code(country_code: int) -> str: ...
def region_codes_for_country_code(country_code: int) -> tuple[str, ...]: ...
def country_code_for_region(region_code: str | None) -> int: ...
def country_code_for_valid_region(region_code: str) -> int: ...
def country_mobile_token(country_code: int) -> str: ...
def is_number_match(
    num1: PhoneNumber | FrozenPhoneNumber | str,
    num2: PhoneNumber | FrozenPhoneNumber | str,
) -> int: ...
def is_number_geographical(numobj: PhoneNumber | FrozenPhoneNumber) -> bool: ...
def is_number_type_geographical(num_type: int, country_code: int) -> bool: ...
def is_nanpa_country(region_code: str | None) -> bool: ...
def is_alpha_number(number: str) -> bool: ...
def is_mobile_number_portable_region(region_code: str) -> bool: ...
def can_be_internationally_dialled(numobj: PhoneNumber | FrozenPhoneNumber) -> bool: ...
def truncate_too_long_number(numobj: PhoneNumber) -> bool: ...
def length_of_geographical_area_code(numobj: PhoneNumber | FrozenPhoneNumber) -> int: ...
def length_of_national_destination_code(numobj: PhoneNumber | FrozenPhoneNumber) -> int: ...
def ndd_prefix_for_region(
    region_code: str | None,
    strip_non_digits: bool,
) -> str | None: ...
def national_significant_number(numobj: PhoneNumber | FrozenPhoneNumber) -> str: ...
def example_number(region_code: str) -> PhoneNumber | None: ...
def example_number_for_type(
    region_code: str | None,
    num_type: int,
) -> PhoneNumber | None: ...
def example_number_for_non_geo_entity(country_calling_code: int) -> PhoneNumber | None: ...
def invalid_example_number(region_code: str) -> PhoneNumber | None: ...
def normalize_digits_only(number: str, keep_non_digits: bool = False) -> str: ...
def normalize_diallable_chars_only(number: str) -> str: ...
def convert_alpha_characters_in_number(number: str) -> str: ...
def supported_calling_codes() -> set[int]: ...
def supported_types_for_region(region_code: str) -> set[int]: ...
def supported_types_for_non_geo_entity(country_code: int) -> set[int]: ...
def parse_batch(
    inputs: Iterable[str | None],
    region: str | None = None,
    *,
    keep_raw_input: bool = False,
    on_error: Literal["none", "raise"] = "none",
) -> list[PhoneNumber | None]: ...
def validate_batch(
    inputs: Iterable[str | PhoneNumber | FrozenPhoneNumber | None],
    region: str | None = None,
) -> list[bool]: ...
def format_batch(
    inputs: Iterable[str | PhoneNumber | FrozenPhoneNumber | None],
    num_format: int,
    region: str | None = None,
    *,
    on_error: Literal["none", "original", "raise"] = "none",
) -> list[str | None]: ...
def normalize_e164_batch(
    inputs: Iterable[str | PhoneNumber | FrozenPhoneNumber | None],
    region: str | None = None,
    *,
    on_error: Literal["none", "original", "raise"] = "none",
) -> list[str | None]: ...
