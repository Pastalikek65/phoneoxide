"""Exception classes mirroring ``phonenumbers.NumberParseException``."""

from __future__ import annotations

from typing import Final


class NumberParseException(Exception):
    """Exception raised when attempting to parse a putative phone number."""

    INVALID_COUNTRY_CODE: Final[int] = 0
    NOT_A_NUMBER: Final[int] = 1
    TOO_SHORT_AFTER_IDD: Final[int] = 2
    TOO_SHORT_NSN: Final[int] = 3
    TOO_LONG: Final[int] = 4

    error_type: int
    _msg: str

    def __init__(self, error_type: int, msg: str) -> None:
        super().__init__(msg)
        self.error_type = error_type
        self._msg = msg

    def __reduce__(self) -> tuple[type[NumberParseException], tuple[int, str]]:
        return (type(self), (self.error_type, self._msg))

    def __str__(self) -> str:
        return f"({self.error_type}) {self._msg}"


__all__ = ["NumberParseException"]
