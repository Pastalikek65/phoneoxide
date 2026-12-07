//! Compile-time generated static telephony metadata from Google `libphonenumber`.
//!
//! All tables live directly in read-only static memory (`.rodata`), avoiding
//! runtime XML/protobuf deserialization and startup heap allocations.

/// Sentinel pattern index indicating an absent regex pattern.
pub const NO_PATTERN: u16 = u16::MAX;

/// Region code string representing non-geographical calling codes (UN M.49 "World").
pub const REGION_CODE_FOR_NON_GEO_ENTITY: &str = "001";

/// Region code string representing an unknown or invalid region.
pub const UNKNOWN_REGION: &str = "ZZ";

/// International formatting behavior for a [`NumberFormat`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntlFormat {
    /// Inherit [`NumberFormat::format`].
    Inherit,
    /// Suppress this format for international formatting (`<intlFormat>NA</intlFormat>`).
    Suppress,
    /// Use a custom international formatting template (`$1`..`$5`).
    Custom(&'static str),
}

/// Number-type descriptor (e.g. `generalDesc`, `fixedLine`, `mobile`, `tollFree`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhoneNumberDesc {
    /// Index into [`PATTERNS`] (`NO_PATTERN` if absent).
    pub pattern_id: u16,
    /// Bitmask of valid national significant number lengths (`bit k` = length `k`, `0..32`).
    pub possible_length_mask: u32,
    /// Bitmask of valid local-only lengths (`bit k` = length `k`, `0..32`).
    pub possible_length_local_only_mask: u32,
    /// Example national significant number from upstream metadata, if present.
    pub example_number: Option<&'static str>,
}

impl PhoneNumberDesc {
    /// Returns `true` if this descriptor has an associated regex pattern.
    #[inline]
    pub const fn has_pattern(&self) -> bool {
        self.pattern_id != NO_PATTERN
    }

    /// Returns `true` if `len` is a valid national length for this descriptor.
    #[inline]
    pub const fn is_possible_length(&self, len: usize) -> bool {
        len < 32 && (self.possible_length_mask & (1u32 << len)) != 0
    }

    /// Returns `true` if `len` is a valid local-only length for this descriptor.
    #[inline]
    pub const fn is_possible_local_only_length(&self, len: usize) -> bool {
        len < 32 && (self.possible_length_local_only_mask & (1u32 << len)) != 0
    }

    /// Returns `true` if `len` is valid either nationally or locally.
    #[inline]
    pub const fn is_possible_any_length(&self, len: usize) -> bool {
        len < 32
            && ((self.possible_length_mask | self.possible_length_local_only_mask) & (1u32 << len))
                != 0
    }
}

/// Formatting rule from `<availableFormats>` or `PhoneNumberAlternateFormats.xml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberFormat {
    /// Capturing regex pattern index into [`PATTERNS`].
    pub pattern_id: u16,
    /// National formatting template using `$1`..`$5`.
    pub format: &'static str,
    /// International formatting override (`Inherit`, `Suppress`, or `Custom`).
    pub intl_format: IntlFormat,
    /// Leading-digits pattern indices into [`PATTERNS`], ordered least-specific to most-specific.
    pub leading_digits_patterns: &'static [u16],
    /// Expanded national prefix formatting rule (`$NP` expanded to `national_prefix`, `$FG` to `$1`).
    pub national_prefix_formatting_rule: Option<&'static str>,
    /// Whether the national prefix is optional when formatting.
    pub national_prefix_optional_when_formatting: bool,
    /// Expanded domestic carrier code formatting rule (`$NP` expanded, `$FG` -> `$1`, `$CC` kept).
    pub domestic_carrier_code_formatting_rule: Option<&'static str>,
}

/// Compiled static metadata for a single geographic territory or non-geo (`"001"`) entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct TerritoryMetadata {
    /// CLDR two-letter uppercase ISO region code (e.g. `"US"`) or `"001"` for non-geo entities.
    pub id: &'static str,
    /// ITU country calling code (e.g. `1`, `44`, `800`).
    pub country_code: u16,
    /// Whether this territory is the primary region for a shared calling code.
    pub main_country_for_code: bool,
    /// Whether mobile number portability applies in this region.
    pub mobile_number_portable_region: bool,
    /// Whether `fixed_line` and `mobile` share the exact same national number pattern.
    pub same_mobile_and_fixed_line_pattern: bool,
    /// Whether international formatting uses an explicit subset/override of `number_formats`.
    pub has_intl_number_formats: bool,
    /// Leading-digits pattern ID for disambiguating shared calling codes (`NO_PATTERN` if absent).
    pub leading_digits_pattern_id: u16,
    /// International dialing prefix regex pattern ID (`NO_PATTERN` if absent).
    pub international_prefix_pattern_id: u16,
    /// Preferred single international prefix when `international_prefix` matches multiple options.
    pub preferred_international_prefix: Option<&'static str>,
    /// National (trunk) prefix string (e.g. `"0"`, `"1"`).
    pub national_prefix: Option<&'static str>,
    /// Regex pattern ID for parsing/stripping national prefixes & carrier codes.
    pub national_prefix_for_parsing_pattern_id: u16,
    /// Replacement template applied to `national_prefix_for_parsing` captures (e.g. `"9$1"`, `"$2"`).
    pub national_prefix_transform_rule: Option<&'static str>,
    /// Preferred extension prefix (defaults to `" ext. "` when `None`).
    pub preferred_extn_prefix: Option<&'static str>,
    /// General description whose length bitmasks aggregate all standard child descriptors.
    pub general_desc: PhoneNumberDesc,
    /// Fixed-line descriptor.
    pub fixed_line: Option<PhoneNumberDesc>,
    /// Mobile descriptor.
    pub mobile: Option<PhoneNumberDesc>,
    /// Toll-free descriptor.
    pub toll_free: Option<PhoneNumberDesc>,
    /// Premium-rate descriptor.
    pub premium_rate: Option<PhoneNumberDesc>,
    /// Shared-cost descriptor.
    pub shared_cost: Option<PhoneNumberDesc>,
    /// Personal number descriptor.
    pub personal_number: Option<PhoneNumberDesc>,
    /// `VoIP` descriptor.
    pub voip: Option<PhoneNumberDesc>,
    /// Pager descriptor.
    pub pager: Option<PhoneNumberDesc>,
    /// Universal Access Number descriptor.
    pub uan: Option<PhoneNumberDesc>,
    /// Voicemail descriptor.
    pub voicemail: Option<PhoneNumberDesc>,
    /// Numbers that cannot be dialed internationally.
    pub no_international_dialling: Option<PhoneNumberDesc>,
    /// Formatting rules for this territory.
    pub number_formats: &'static [NumberFormat],
}

impl TerritoryMetadata {
    /// Returns `true` if this entry represents a non-geographical calling code (`id == "001"`).
    #[inline]
    pub fn is_non_geo(&self) -> bool {
        self.id == REGION_CODE_FOR_NON_GEO_ENTITY
    }
}

include!(concat!(env!("OUT_DIR"), "/metadata_gen.rs"));

/// Looks up geographic territory metadata by case-insensitive 2-letter ISO region code.
///
/// Returns `None` for `"001"` (use [`non_geo_territory`]) or unknown/invalid codes.
#[inline]
pub fn territory_by_region(region: &str) -> Option<&'static TerritoryMetadata> {
    let bytes = region.as_bytes();
    if bytes.len() != 2 {
        return None;
    }
    let key = [bytes[0].to_ascii_uppercase(), bytes[1].to_ascii_uppercase()];
    let pos = REGION_INDEX.binary_search_by_key(&key, |&(k, _)| k).ok()?;
    Some(&TERRITORIES[usize::from(REGION_INDEX[pos].1)])
}

/// Returns the territory indices associated with a country calling code, with the
/// `mainCountryForCode` territory first (matching upstream `COUNTRY_CODE_TO_REGION_CODE`).
#[inline]
pub fn territory_indices_by_country_code(country_code: u16) -> &'static [u16] {
    COUNTRY_CODE_INDEX
        .binary_search_by_key(&country_code, |&(cc, _)| cc)
        .map_or(&[], |pos| COUNTRY_CODE_INDEX[pos].1)
}

/// Iterates over all [`TerritoryMetadata`] entries sharing a country calling code,
/// with the `mainCountryForCode` territory yielded first.
#[inline]
pub fn territories_by_country_code(
    country_code: u16,
) -> impl ExactSizeIterator<Item = &'static TerritoryMetadata> {
    territory_indices_by_country_code(country_code)
        .iter()
        .map(|&idx| &TERRITORIES[usize::from(idx)])
}

/// Looks up non-geographical (`"001"`) metadata by country calling code (e.g. `800`, `888`).
#[inline]
pub fn non_geo_territory(country_code: u16) -> Option<&'static TerritoryMetadata> {
    let pos = NON_GEO_INDEX
        .binary_search_by_key(&country_code, |&(cc, _)| cc)
        .ok()?;
    Some(&TERRITORIES[usize::from(NON_GEO_INDEX[pos].1)])
}

/// Looks up alternate grouping formats (`PhoneNumberAlternateFormats.xml`) by calling code.
#[inline]
pub fn alt_formats_by_country_code(country_code: u16) -> &'static [NumberFormat] {
    ALT_FORMATS_INDEX
        .binary_search_by_key(&country_code, |&(cc, _)| cc)
        .map_or(&[], |pos| ALT_FORMATS_INDEX[pos].1)
}

/// Returns the ITU country calling code for a geographic region code, or `0` if invalid/unknown.
#[inline]
pub fn country_code_for_region(region: &str) -> u16 {
    territory_by_region(region).map_or(0, |t| t.country_code)
}

/// Returns the main region code for a country calling code, `"001"` for non-geo codes,
/// or `"ZZ"` ([`UNKNOWN_REGION`]) if unknown.
#[inline]
pub fn region_code_for_country_code(country_code: u16) -> &'static str {
    territory_indices_by_country_code(country_code)
        .first()
        .map_or(UNKNOWN_REGION, |&idx| TERRITORIES[usize::from(idx)].id)
}

/// Iterates over all region codes for a country calling code (empty if unknown).
#[inline]
pub fn region_codes_for_country_code(
    country_code: u16,
) -> impl ExactSizeIterator<Item = &'static str> {
    territories_by_country_code(country_code).map(|t| t.id)
}

/// Iterates over all supported 2-letter geographic region codes in sorted ASCII order.
#[inline]
pub fn supported_regions() -> impl ExactSizeIterator<Item = &'static str> {
    REGION_INDEX
        .iter()
        .map(|&(_, idx)| TERRITORIES[usize::from(idx)].id)
}

/// Returns the slice of all compiled territories (both geographic and non-geographical).
#[inline]
pub const fn all_territories() -> &'static [TerritoryMetadata] {
    TERRITORIES
}

/// Returns the number of unique deduplicated metadata regex patterns.
#[inline]
pub const fn pattern_count() -> usize {
    PATTERNS.len()
}

/// Returns the cleaned ASCII regex string for `pattern_id`, or `None` if `NO_PATTERN` / out of bounds.
#[inline]
pub fn pattern_str(pattern_id: u16) -> Option<&'static str> {
    if pattern_id == NO_PATTERN {
        return None;
    }
    PATTERNS.get(usize::from(pattern_id)).copied()
}

/// Returns whether `pattern_id` requires submatch capture extraction (`$1`..`$5`).
#[inline]
pub fn pattern_needs_captures(pattern_id: u16) -> bool {
    if pattern_id == NO_PATTERN {
        return false;
    }
    PATTERN_CAPTURES
        .get(usize::from(pattern_id))
        .copied()
        .unwrap_or(false)
}
