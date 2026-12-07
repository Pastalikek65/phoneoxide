use std::collections::HashMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

const NO_PATTERN: u16 = u16::MAX;

#[derive(Default)]
struct PatternPool {
    patterns: Vec<String>,
    captures: Vec<bool>,
    index: HashMap<String, u16>,
}

impl PatternPool {
    fn intern(&mut self, raw: &str, needs_captures: bool, context: &str) -> u16 {
        let cleaned = strip_whitespace(raw);
        if cleaned.is_empty() {
            return NO_PATTERN;
        }
        verify_safe_ascii_pattern(&cleaned, context);
        if let Some(&id) = self.index.get(&cleaned) {
            self.captures[usize::from(id)] |= needs_captures;
            return id;
        }
        let id = u16::try_from(self.patterns.len()).expect("pattern pool exceeded u16::MAX - 1");
        assert!(id < NO_PATTERN, "pattern pool reached sentinel NO_PATTERN");
        self.patterns.push(cleaned.clone());
        self.captures.push(needs_captures);
        self.index.insert(cleaned, id);
        id
    }
}

fn strip_whitespace(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn verify_safe_ascii_pattern(pattern: &str, context: &str) {
    assert!(
        pattern.is_ascii(),
        "non-ASCII character in metadata pattern ({context}): {pattern}"
    );
    for forbidden in ["(?=", "(?!", "(?<=", "(?<!", "(?>", "*+", "++", "?+", "}+"] {
        assert!(
            !pattern.contains(forbidden),
            "unsupported/backtracking regex construct `{forbidden}` in {context}: {pattern}"
        );
    }
    let bytes = pattern.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        assert!(
            matches!(
                b,
                b'0'..=b'9'
                    | b'('
                    | b')'
                    | b'['
                    | b']'
                    | b'{'
                    | b'}'
                    | b'|'
                    | b'?'
                    | b':'
                    | b'-'
                    | b','
                    | b'\\'
                    | b'd'
                    | b'$'
                    | b'^'
            ),
            "unexpected character `{}` in metadata pattern ({context}): {pattern}",
            char::from(b)
        );
        if b == b'\\' {
            assert!(
                i + 1 < bytes.len(),
                "dangling backslash in metadata pattern ({context}): {pattern}"
            );
            let next = bytes[i + 1];
            assert!(
                next == b'd',
                "unexpected escape `\\{}` (possible backref/unicode escape) in {context}: {pattern}",
                char::from(next)
            );
            i += 2;
            continue;
        }
        i += 1;
    }
}

fn parse_length_spec(spec: &str, context: &str) -> u32 {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed == "-1" {
        return 0;
    }
    let mut mask = 0u32;
    for raw_part in trimmed.split(',') {
        let part = raw_part.trim();
        if part.is_empty() || part == "-1" {
            continue;
        }
        let inner = part
            .strip_prefix('[')
            .and_then(|p| p.strip_suffix(']'))
            .unwrap_or(part);
        if let Some((start_s, end_s)) = inner.split_once('-') {
            let start: u32 = start_s
                .trim()
                .parse()
                .unwrap_or_else(|_| panic!("invalid length range start `{part}` in {context}"));
            let end: u32 = end_s
                .trim()
                .parse()
                .unwrap_or_else(|_| panic!("invalid length range end `{part}` in {context}"));
            assert!(
                start <= end && end < 32,
                "length range out of u32 bitmask bounds `{part}` in {context}"
            );
            for len in start..=end {
                mask |= 1u32 << len;
            }
        } else {
            let len: u32 = inner
                .parse()
                .unwrap_or_else(|_| panic!("invalid length value `{part}` in {context}"));
            assert!(
                len < 32,
                "length {len} out of u32 bitmask bounds in {context}"
            );
            mask |= 1u32 << len;
        }
    }
    mask
}

fn expand_formatting_rule(rule: Option<&str>, national_prefix: Option<&str>) -> Option<String> {
    let r = rule?;
    let np = national_prefix.unwrap_or("");
    Some(r.replace("$NP", np).replace("$FG", "$1"))
}

fn get_attr(e: &BytesStart<'_>, key: &[u8]) -> Option<String> {
    for attr in e.attributes().flatten() {
        if attr.key.as_ref() == key {
            return Some(
                attr.unescape_value()
                    .expect("failed to unescape XML attribute")
                    .into_owned(),
            );
        }
    }
    None
}

fn get_bool_attr(e: &BytesStart<'_>, key: &[u8]) -> Option<bool> {
    get_attr(e, key).map(|v| {
        assert!(
            v == "true",
            "unexpected boolean attribute value `{v}` for `{}`",
            String::from_utf8_lossy(key)
        );
        true
    })
}

#[derive(Default, Clone)]
struct RawDesc {
    pattern_id: u16,
    possible_length_mask: Option<u32>,
    possible_length_local_only_mask: Option<u32>,
    example_number: Option<String>,
}

impl RawDesc {
    fn new() -> Self {
        Self {
            pattern_id: NO_PATTERN,
            possible_length_mask: None,
            possible_length_local_only_mask: None,
            example_number: None,
        }
    }
}

#[derive(Clone)]
enum RawIntlFormat {
    Inherit,
    Suppress,
    Custom(String),
}

#[derive(Clone)]
struct RawNumberFormat {
    pattern_id: u16,
    format: String,
    intl_format: RawIntlFormat,
    leading_digits_patterns: Vec<u16>,
    national_prefix_formatting_rule: Option<String>,
    national_prefix_optional_when_formatting: bool,
    domestic_carrier_code_formatting_rule: Option<String>,
}

#[allow(clippy::struct_excessive_bools)]
struct RawTerritory {
    id: String,
    country_code: u16,
    main_country_for_code: bool,
    mobile_number_portable_region: bool,
    same_mobile_and_fixed_line_pattern: bool,
    has_intl_number_formats: bool,
    leading_digits_pattern_id: u16,
    international_prefix_pattern_id: u16,
    preferred_international_prefix: Option<String>,
    national_prefix: Option<String>,
    national_prefix_for_parsing_pattern_id: u16,
    national_prefix_transform_rule: Option<String>,
    preferred_extn_prefix: Option<String>,
    general_desc: RawDesc,
    fixed_line: Option<RawDesc>,
    mobile: Option<RawDesc>,
    toll_free: Option<RawDesc>,
    premium_rate: Option<RawDesc>,
    shared_cost: Option<RawDesc>,
    personal_number: Option<RawDesc>,
    voip: Option<RawDesc>,
    pager: Option<RawDesc>,
    uan: Option<RawDesc>,
    voicemail: Option<RawDesc>,
    no_international_dialling: Option<RawDesc>,
    number_formats: Vec<RawNumberFormat>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DescKind {
    GeneralDesc,
    FixedLine,
    Mobile,
    TollFree,
    PremiumRate,
    SharedCost,
    PersonalNumber,
    Voip,
    Pager,
    Uan,
    Voicemail,
    NoInternationalDialling,
}

impl DescKind {
    fn from_tag(tag: &[u8]) -> Option<Self> {
        match tag {
            b"generalDesc" => Some(Self::GeneralDesc),
            b"fixedLine" => Some(Self::FixedLine),
            b"mobile" => Some(Self::Mobile),
            b"tollFree" => Some(Self::TollFree),
            b"premiumRate" => Some(Self::PremiumRate),
            b"sharedCost" => Some(Self::SharedCost),
            b"personalNumber" => Some(Self::PersonalNumber),
            b"voip" => Some(Self::Voip),
            b"pager" => Some(Self::Pager),
            b"uan" => Some(Self::Uan),
            b"voicemail" => Some(Self::Voicemail),
            b"noInternationalDialling" => Some(Self::NoInternationalDialling),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::GeneralDesc => "generalDesc",
            Self::FixedLine => "fixedLine",
            Self::Mobile => "mobile",
            Self::TollFree => "tollFree",
            Self::PremiumRate => "premiumRate",
            Self::SharedCost => "sharedCost",
            Self::PersonalNumber => "personalNumber",
            Self::Voip => "voip",
            Self::Pager => "pager",
            Self::Uan => "uan",
            Self::Voicemail => "voicemail",
            Self::NoInternationalDialling => "noInternationalDialling",
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
struct TerritoryBuilder {
    id: String,
    country_code: u16,
    main_country_for_code: bool,
    mobile_number_portable_region: bool,
    leading_digits_pattern_id: u16,
    international_prefix_pattern_id: u16,
    preferred_international_prefix: Option<String>,
    national_prefix: Option<String>,
    national_prefix_for_parsing_pattern_id: u16,
    national_prefix_transform_rule: Option<String>,
    preferred_extn_prefix: Option<String>,
    terr_np_rule: Option<String>,
    terr_np_optional: bool,
    terr_cc_rule: Option<String>,
    seen_explicit_intl_format: bool,
    general_desc: Option<RawDesc>,
    fixed_line: Option<RawDesc>,
    mobile: Option<RawDesc>,
    toll_free: Option<RawDesc>,
    premium_rate: Option<RawDesc>,
    shared_cost: Option<RawDesc>,
    personal_number: Option<RawDesc>,
    voip: Option<RawDesc>,
    pager: Option<RawDesc>,
    uan: Option<RawDesc>,
    voicemail: Option<RawDesc>,
    no_international_dialling: Option<RawDesc>,
    number_formats: Vec<RawNumberFormat>,
}

impl TerritoryBuilder {
    fn from_start(e: &BytesStart<'_>, pool: &mut PatternPool) -> Self {
        let id = get_attr(e, b"id").expect("territory missing id");
        let country_code: u16 = get_attr(e, b"countryCode")
            .expect("territory missing countryCode")
            .parse()
            .expect("invalid countryCode");
        let ctx = format!("{id}:{country_code}");

        let main_country_for_code = get_bool_attr(e, b"mainCountryForCode").unwrap_or(false);
        let mobile_number_portable_region =
            get_bool_attr(e, b"mobileNumberPortableRegion").unwrap_or(false);

        let leading_digits_pattern_id = get_attr(e, b"leadingDigits").map_or(NO_PATTERN, |v| {
            pool.intern(&v, false, &format!("{ctx}.leadingDigits"))
        });

        let international_prefix_pattern_id = get_attr(e, b"internationalPrefix")
            .map_or(NO_PATTERN, |v| {
                pool.intern(&v, false, &format!("{ctx}.internationalPrefix"))
            });

        let preferred_international_prefix = get_attr(e, b"preferredInternationalPrefix");
        let national_prefix = get_attr(e, b"nationalPrefix");

        let np_for_parsing_raw =
            get_attr(e, b"nationalPrefixForParsing").or_else(|| national_prefix.clone());
        let national_prefix_for_parsing_pattern_id = np_for_parsing_raw.map_or(NO_PATTERN, |v| {
            pool.intern(&v, true, &format!("{ctx}.nationalPrefixForParsing"))
        });

        let national_prefix_transform_rule = get_attr(e, b"nationalPrefixTransformRule");
        let preferred_extn_prefix = get_attr(e, b"preferredExtnPrefix");

        let terr_np_rule = expand_formatting_rule(
            get_attr(e, b"nationalPrefixFormattingRule").as_deref(),
            national_prefix.as_deref(),
        );
        let terr_np_optional =
            get_bool_attr(e, b"nationalPrefixOptionalWhenFormatting").unwrap_or(false);
        let terr_cc_rule = expand_formatting_rule(
            get_attr(e, b"carrierCodeFormattingRule").as_deref(),
            national_prefix.as_deref(),
        );

        Self {
            id,
            country_code,
            main_country_for_code,
            mobile_number_portable_region,
            leading_digits_pattern_id,
            international_prefix_pattern_id,
            preferred_international_prefix,
            national_prefix,
            national_prefix_for_parsing_pattern_id,
            national_prefix_transform_rule,
            preferred_extn_prefix,
            terr_np_rule,
            terr_np_optional,
            terr_cc_rule,
            seen_explicit_intl_format: false,
            general_desc: None,
            fixed_line: None,
            mobile: None,
            toll_free: None,
            premium_rate: None,
            shared_cost: None,
            personal_number: None,
            voip: None,
            pager: None,
            uan: None,
            voicemail: None,
            no_international_dialling: None,
            number_formats: Vec::new(),
        }
    }

    fn set_desc(&mut self, kind: DescKind, desc: RawDesc) {
        match kind {
            DescKind::GeneralDesc => self.general_desc = Some(desc),
            DescKind::FixedLine => self.fixed_line = Some(desc),
            DescKind::Mobile => self.mobile = Some(desc),
            DescKind::TollFree => self.toll_free = Some(desc),
            DescKind::PremiumRate => self.premium_rate = Some(desc),
            DescKind::SharedCost => self.shared_cost = Some(desc),
            DescKind::PersonalNumber => self.personal_number = Some(desc),
            DescKind::Voip => self.voip = Some(desc),
            DescKind::Pager => self.pager = Some(desc),
            DescKind::Uan => self.uan = Some(desc),
            DescKind::Voicemail => self.voicemail = Some(desc),
            DescKind::NoInternationalDialling => self.no_international_dialling = Some(desc),
        }
    }

    fn finish(mut self) -> RawTerritory {
        let mut general_desc = self
            .general_desc
            .unwrap_or_else(|| panic!("territory {} missing generalDesc", self.id));

        // Upstream BuildMetadataFromXml: compute general_desc possible lengths from all child
        // descriptors EXCEPT noInternationalDialling.
        let mut union_national = general_desc.possible_length_mask.unwrap_or(0);
        let mut union_local = general_desc.possible_length_local_only_mask.unwrap_or(0);
        for desc in [
            self.toll_free.as_ref(),
            self.premium_rate.as_ref(),
            self.fixed_line.as_ref(),
            self.mobile.as_ref(),
            self.pager.as_ref(),
            self.shared_cost.as_ref(),
            self.personal_number.as_ref(),
            self.voip.as_ref(),
            self.uan.as_ref(),
            self.voicemail.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(m) = desc.possible_length_mask {
                union_national |= m;
            }
            if let Some(m) = desc.possible_length_local_only_mask {
                union_local |= m;
            }
        }
        // Remove any local-only lengths that are already valid national lengths.
        union_local &= !union_national;
        general_desc.possible_length_mask = Some(union_national);
        general_desc.possible_length_local_only_mask = Some(union_local);

        // Trickle general_desc lengths down to any descriptor that omitted possibleLengths.
        for desc in [
            self.toll_free.as_mut(),
            self.premium_rate.as_mut(),
            self.fixed_line.as_mut(),
            self.mobile.as_mut(),
            self.pager.as_mut(),
            self.shared_cost.as_mut(),
            self.personal_number.as_mut(),
            self.voip.as_mut(),
            self.uan.as_mut(),
            self.voicemail.as_mut(),
            self.no_international_dialling.as_mut(),
        ]
        .into_iter()
        .flatten()
        {
            if desc.pattern_id == NO_PATTERN {
                desc.possible_length_mask = Some(0);
                desc.possible_length_local_only_mask = Some(0);
            } else {
                if desc.possible_length_mask.is_none() {
                    desc.possible_length_mask = Some(union_national);
                }
                if desc.possible_length_local_only_mask.is_none() {
                    desc.possible_length_local_only_mask = Some(union_local);
                }
            }
        }

        let same_mobile_and_fixed_line_pattern = self.fixed_line.as_ref().map(|d| d.pattern_id)
            == self.mobile.as_ref().map(|d| d.pattern_id);

        let has_intl_number_formats = self.seen_explicit_intl_format
            && self
                .number_formats
                .iter()
                .any(|nf| !matches!(nf.intl_format, RawIntlFormat::Suppress));

        RawTerritory {
            id: self.id,
            country_code: self.country_code,
            main_country_for_code: self.main_country_for_code,
            mobile_number_portable_region: self.mobile_number_portable_region,
            same_mobile_and_fixed_line_pattern,
            has_intl_number_formats,
            leading_digits_pattern_id: self.leading_digits_pattern_id,
            international_prefix_pattern_id: self.international_prefix_pattern_id,
            preferred_international_prefix: self.preferred_international_prefix,
            national_prefix: self.national_prefix,
            national_prefix_for_parsing_pattern_id: self.national_prefix_for_parsing_pattern_id,
            national_prefix_transform_rule: self.national_prefix_transform_rule,
            preferred_extn_prefix: self.preferred_extn_prefix,
            general_desc,
            fixed_line: self.fixed_line,
            mobile: self.mobile,
            toll_free: self.toll_free,
            premium_rate: self.premium_rate,
            shared_cost: self.shared_cost,
            personal_number: self.personal_number,
            voip: self.voip,
            pager: self.pager,
            uan: self.uan,
            voicemail: self.voicemail,
            no_international_dialling: self.no_international_dialling,
            number_formats: self.number_formats,
        }
    }
}

struct NumberFormatBuilder {
    pattern_id: u16,
    format: Option<String>,
    intl_format: RawIntlFormat,
    saw_explicit_intl: bool,
    leading_digits_patterns: Vec<u16>,
    national_prefix_formatting_rule: Option<String>,
    national_prefix_optional_when_formatting: bool,
    domestic_carrier_code_formatting_rule: Option<String>,
}

impl NumberFormatBuilder {
    fn from_primary(e: &BytesStart<'_>, terr: &TerritoryBuilder, pool: &mut PatternPool) -> Self {
        let pattern_raw = get_attr(e, b"pattern").expect("numberFormat missing pattern");
        let pattern_id = pool.intern(
            &pattern_raw,
            true,
            &format!("{}:{}.numberFormat.pattern", terr.id, terr.country_code),
        );

        let np_rule = match get_attr(e, b"nationalPrefixFormattingRule") {
            Some(v) => expand_formatting_rule(Some(&v), terr.national_prefix.as_deref()),
            None => terr.terr_np_rule.clone(),
        };
        let np_opt = get_bool_attr(e, b"nationalPrefixOptionalWhenFormatting")
            .unwrap_or(terr.terr_np_optional);
        let cc_rule = match get_attr(e, b"carrierCodeFormattingRule") {
            Some(v) => expand_formatting_rule(Some(&v), terr.national_prefix.as_deref()),
            None => terr.terr_cc_rule.clone(),
        };

        Self {
            pattern_id,
            format: None,
            intl_format: RawIntlFormat::Inherit,
            saw_explicit_intl: false,
            leading_digits_patterns: Vec::new(),
            national_prefix_formatting_rule: np_rule,
            national_prefix_optional_when_formatting: np_opt,
            domestic_carrier_code_formatting_rule: cc_rule,
        }
    }

    fn from_alternate(e: &BytesStart<'_>, country_code: u16, pool: &mut PatternPool) -> Self {
        let pattern_raw = get_attr(e, b"pattern").expect("alt numberFormat missing pattern");
        let pattern_id = pool.intern(
            &pattern_raw,
            true,
            &format!("alt:{country_code}.numberFormat.pattern"),
        );
        Self {
            pattern_id,
            format: None,
            intl_format: RawIntlFormat::Inherit,
            saw_explicit_intl: false,
            leading_digits_patterns: Vec::new(),
            national_prefix_formatting_rule: None,
            national_prefix_optional_when_formatting: false,
            domestic_carrier_code_formatting_rule: None,
        }
    }

    fn finish(self, ctx: &str) -> (RawNumberFormat, bool) {
        let format = self
            .format
            .unwrap_or_else(|| panic!("numberFormat missing <format> in {ctx}"));
        (
            RawNumberFormat {
                pattern_id: self.pattern_id,
                format,
                intl_format: self.intl_format,
                leading_digits_patterns: self.leading_digits_patterns,
                national_prefix_formatting_rule: self.national_prefix_formatting_rule,
                national_prefix_optional_when_formatting: self
                    .national_prefix_optional_when_formatting,
                domestic_carrier_code_formatting_rule: self.domestic_carrier_code_formatting_rule,
            },
            self.saw_explicit_intl,
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextTarget {
    None,
    NationalNumberPattern,
    ExampleNumber,
    Format,
    IntlFormat,
    LeadingDigits,
}

#[allow(clippy::too_many_lines)]
fn parse_primary_xml(xml: &str, pool: &mut PatternPool) -> Vec<RawTerritory> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut territories = Vec::new();
    let mut cur_terr: Option<TerritoryBuilder> = None;
    let mut cur_desc: Option<(DescKind, RawDesc)> = None;
    let mut cur_nf: Option<NumberFormatBuilder> = None;
    let mut text_target = TextTarget::None;
    let mut text_buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = e.local_name();
                match tag.as_ref() {
                    b"territory" => {
                        cur_terr = Some(TerritoryBuilder::from_start(&e, pool));
                    }
                    b"numberFormat" => {
                        let terr = cur_terr.as_ref().expect("numberFormat outside territory");
                        cur_nf = Some(NumberFormatBuilder::from_primary(&e, terr, pool));
                    }
                    b"nationalNumberPattern" => {
                        text_target = TextTarget::NationalNumberPattern;
                        text_buf.clear();
                    }
                    b"exampleNumber" => {
                        text_target = TextTarget::ExampleNumber;
                        text_buf.clear();
                    }
                    b"format" => {
                        text_target = TextTarget::Format;
                        text_buf.clear();
                    }
                    b"intlFormat" => {
                        text_target = TextTarget::IntlFormat;
                        text_buf.clear();
                    }
                    b"leadingDigits" => {
                        text_target = TextTarget::LeadingDigits;
                        text_buf.clear();
                    }
                    b"possibleLengths" => {
                        handle_possible_lengths(&e, cur_terr.as_ref(), cur_desc.as_mut());
                    }
                    other => {
                        if let Some(kind) = DescKind::from_tag(other) {
                            cur_desc = Some((kind, RawDesc::new()));
                        }
                    }
                }
            }
            Ok(Event::Empty(e)) => {
                if e.local_name().as_ref() == b"possibleLengths" {
                    handle_possible_lengths(&e, cur_terr.as_ref(), cur_desc.as_mut());
                }
            }
            Ok(Event::Text(e)) => {
                if text_target != TextTarget::None {
                    text_buf.push_str(&e.unescape().expect("failed to unescape XML text"));
                }
            }
            Ok(Event::CData(e)) => {
                if text_target != TextTarget::None {
                    text_buf
                        .push_str(std::str::from_utf8(e.as_ref()).expect("invalid UTF-8 in CDATA"));
                }
            }
            Ok(Event::End(e)) => {
                let tag = e.local_name();
                match tag.as_ref() {
                    b"territory" => {
                        let terr = cur_terr.take().expect("unmatched </territory>");
                        territories.push(terr.finish());
                    }
                    b"numberFormat" => {
                        let nf = cur_nf.take().expect("unmatched </numberFormat>");
                        let terr = cur_terr.as_mut().expect("numberFormat outside territory");
                        let ctx = format!("{}:{}", terr.id, terr.country_code);
                        let (built, saw_intl) = nf.finish(&ctx);
                        if saw_intl {
                            terr.seen_explicit_intl_format = true;
                        }
                        terr.number_formats.push(built);
                    }
                    b"nationalNumberPattern" => {
                        let terr = cur_terr.as_ref().expect("pattern outside territory");
                        let (kind, desc) = cur_desc.as_mut().expect("pattern outside desc");
                        let ctx = format!("{}:{}.{}", terr.id, terr.country_code, kind.as_str());
                        desc.pattern_id = pool.intern(&text_buf, false, &ctx);
                        text_target = TextTarget::None;
                        text_buf.clear();
                    }
                    b"exampleNumber" => {
                        let (_, desc) = cur_desc.as_mut().expect("exampleNumber outside desc");
                        let trimmed = text_buf.trim();
                        if !trimmed.is_empty() {
                            desc.example_number = Some(trimmed.to_owned());
                        }
                        text_target = TextTarget::None;
                        text_buf.clear();
                    }
                    b"format" => {
                        let nf = cur_nf.as_mut().expect("format outside numberFormat");
                        nf.format = Some(text_buf.clone());
                        text_target = TextTarget::None;
                        text_buf.clear();
                    }
                    b"intlFormat" => {
                        let nf = cur_nf.as_mut().expect("intlFormat outside numberFormat");
                        nf.saw_explicit_intl = true;
                        if text_buf == "NA" {
                            nf.intl_format = RawIntlFormat::Suppress;
                        } else {
                            nf.intl_format = RawIntlFormat::Custom(text_buf.clone());
                        }
                        text_target = TextTarget::None;
                        text_buf.clear();
                    }
                    b"leadingDigits" => {
                        let terr = cur_terr.as_ref().expect("leadingDigits outside territory");
                        let nf = cur_nf.as_mut().expect("leadingDigits outside numberFormat");
                        let ctx = format!("{}:{}.nf.leadingDigits", terr.id, terr.country_code);
                        let id = pool.intern(&text_buf, false, &ctx);
                        if id != NO_PATTERN {
                            nf.leading_digits_patterns.push(id);
                        }
                        text_target = TextTarget::None;
                        text_buf.clear();
                    }
                    other => {
                        if let Some(kind) = DescKind::from_tag(other) {
                            let (cur_kind, desc) = cur_desc.take().expect("unmatched desc end");
                            assert!(cur_kind == kind, "mismatched desc tag");
                            cur_terr
                                .as_mut()
                                .expect("desc outside territory")
                                .set_desc(kind, desc);
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => panic!("XML parse error in PhoneNumberMetadata.xml: {err}"),
        }
    }

    territories
}

fn handle_possible_lengths(
    e: &BytesStart<'_>,
    terr: Option<&TerritoryBuilder>,
    cur_desc: Option<&mut (DescKind, RawDesc)>,
) {
    let terr = terr.expect("possibleLengths outside territory");
    let (kind, desc) = cur_desc.expect("possibleLengths outside descriptor");
    let ctx = format!("{}:{}.{}", terr.id, terr.country_code, kind.as_str());
    if let Some(nat) = get_attr(e, b"national") {
        desc.possible_length_mask = Some(parse_length_spec(&nat, &format!("{ctx}.national")));
    }
    if let Some(loc) = get_attr(e, b"localOnly") {
        desc.possible_length_local_only_mask =
            Some(parse_length_spec(&loc, &format!("{ctx}.localOnly")));
    } else if desc.possible_length_mask.is_some() {
        // Explicit possibleLengths without localOnly means empty local-only lengths for this desc.
        desc.possible_length_local_only_mask = Some(0);
    }
}

fn parse_alternate_xml(xml: &str, pool: &mut PatternPool) -> Vec<(u16, Vec<RawNumberFormat>)> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut groups: Vec<(u16, Vec<RawNumberFormat>)> = Vec::new();
    let mut cur_cc: Option<u16> = None;
    let mut cur_formats: Vec<RawNumberFormat> = Vec::new();
    let mut cur_nf: Option<NumberFormatBuilder> = None;
    let mut text_target = TextTarget::None;
    let mut text_buf = String::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => match e.local_name().as_ref() {
                b"territory" => {
                    let cc: u16 = get_attr(&e, b"countryCode")
                        .expect("alt territory missing countryCode")
                        .parse()
                        .expect("invalid alt countryCode");
                    cur_cc = Some(cc);
                    cur_formats.clear();
                }
                b"numberFormat" => {
                    let cc = cur_cc.expect("alt numberFormat outside territory");
                    cur_nf = Some(NumberFormatBuilder::from_alternate(&e, cc, pool));
                }
                b"format" => {
                    text_target = TextTarget::Format;
                    text_buf.clear();
                }
                b"leadingDigits" => {
                    text_target = TextTarget::LeadingDigits;
                    text_buf.clear();
                }
                _ => {}
            },
            Ok(Event::Text(e)) => {
                if text_target != TextTarget::None {
                    text_buf.push_str(&e.unescape().expect("failed to unescape alt XML text"));
                }
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"territory" => {
                    let cc = cur_cc.take().expect("unmatched </territory> in alt XML");
                    assert!(!cur_formats.is_empty(), "empty alt formats for +{cc}");
                    groups.push((cc, std::mem::take(&mut cur_formats)));
                }
                b"numberFormat" => {
                    let cc = cur_cc.expect("alt numberFormat outside territory");
                    let nf = cur_nf.take().expect("unmatched </numberFormat> in alt XML");
                    let (built, _) = nf.finish(&format!("alt:{cc}"));
                    cur_formats.push(built);
                }
                b"format" => {
                    let nf = cur_nf.as_mut().expect("alt format outside numberFormat");
                    nf.format = Some(text_buf.clone());
                    text_target = TextTarget::None;
                    text_buf.clear();
                }
                b"leadingDigits" => {
                    let cc = cur_cc.expect("alt leadingDigits outside territory");
                    let nf = cur_nf
                        .as_mut()
                        .expect("alt leadingDigits outside numberFormat");
                    let id = pool.intern(&text_buf, false, &format!("alt:{cc}.nf.leadingDigits"));
                    if id != NO_PATTERN {
                        nf.leading_digits_patterns.push(id);
                    }
                    text_target = TextTarget::None;
                    text_buf.clear();
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(err) => panic!("XML parse error in PhoneNumberAlternateFormats.xml: {err}"),
        }
    }

    groups.sort_by_key(|(cc, _)| *cc);
    groups
}

fn read_metadata_version(path: &Path) -> String {
    let content = fs::read_to_string(path).expect("failed to read data/METADATA_VERSION");
    for line in content.lines() {
        if let Some(ver) = line.strip_prefix("version=") {
            return ver.trim().to_owned();
        }
    }
    panic!("data/METADATA_VERSION missing `version=` line");
}

fn fmt_opt_str(opt: Option<&str>) -> String {
    match opt {
        Some(s) => format!("Some({s:?})"),
        None => "None".to_owned(),
    }
}

fn write_desc(out: &mut String, desc: &RawDesc) {
    let _ = write!(
        out,
        "PhoneNumberDesc {{ pattern_id: {}, possible_length_mask: {:#x}, possible_length_local_only_mask: {:#x}, example_number: {} }}",
        desc.pattern_id,
        desc.possible_length_mask.unwrap_or(0),
        desc.possible_length_local_only_mask.unwrap_or(0),
        fmt_opt_str(desc.example_number.as_deref()),
    );
}

fn write_opt_desc(out: &mut String, desc: Option<&RawDesc>) {
    match desc {
        Some(d) => {
            out.push_str("Some(");
            write_desc(out, d);
            out.push(')');
        }
        None => out.push_str("None"),
    }
}

fn write_number_format(out: &mut String, nf: &RawNumberFormat) {
    out.push_str("NumberFormat { pattern_id: ");
    let _ = write!(
        out,
        "{}, format: {:?}, intl_format: ",
        nf.pattern_id, nf.format
    );
    match &nf.intl_format {
        RawIntlFormat::Inherit => out.push_str("IntlFormat::Inherit"),
        RawIntlFormat::Suppress => out.push_str("IntlFormat::Suppress"),
        RawIntlFormat::Custom(s) => {
            let _ = write!(out, "IntlFormat::Custom({s:?})");
        }
    }
    out.push_str(", leading_digits_patterns: &[");
    for (i, id) in nf.leading_digits_patterns.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{id}");
    }
    let _ = write!(
        out,
        "], national_prefix_formatting_rule: {}, national_prefix_optional_when_formatting: {}, domestic_carrier_code_formatting_rule: {} }}",
        fmt_opt_str(nf.national_prefix_formatting_rule.as_deref()),
        nf.national_prefix_optional_when_formatting,
        fmt_opt_str(nf.domestic_carrier_code_formatting_rule.as_deref()),
    );
}

#[allow(clippy::too_many_lines)]
fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set");
    let data_dir = Path::new(&manifest_dir).join("data");

    let primary_path = data_dir.join("PhoneNumberMetadata.xml");
    let alt_path = data_dir.join("PhoneNumberAlternateFormats.xml");
    let version_path = data_dir.join("METADATA_VERSION");

    println!("cargo:rerun-if-changed=data/PhoneNumberMetadata.xml");
    println!("cargo:rerun-if-changed=data/PhoneNumberAlternateFormats.xml");
    println!("cargo:rerun-if-changed=data/METADATA_VERSION");

    let metadata_version = read_metadata_version(&version_path);
    let primary_xml =
        fs::read_to_string(&primary_path).expect("failed to read data/PhoneNumberMetadata.xml");
    let alt_xml =
        fs::read_to_string(&alt_path).expect("failed to read data/PhoneNumberAlternateFormats.xml");

    let mut pool = PatternPool::default();
    let territories = parse_primary_xml(&primary_xml, &mut pool);
    let alt_groups = parse_alternate_xml(&alt_xml, &mut pool);

    // Build sorted REGION_INDEX (geo only, 2-byte uppercase ASCII -> territory index)
    let mut region_index: Vec<([u8; 2], u16)> = Vec::new();
    let mut non_geo_index: Vec<(u16, u16)> = Vec::new();
    let mut cc_map: HashMap<u16, Vec<u16>> = HashMap::new();

    for (idx, terr) in territories.iter().enumerate() {
        let tidx = u16::try_from(idx).expect("territory index exceeds u16");
        if terr.id == "001" {
            non_geo_index.push((terr.country_code, tidx));
        } else {
            let bytes = terr.id.as_bytes();
            assert!(
                bytes.len() == 2 && bytes[0].is_ascii_uppercase() && bytes[1].is_ascii_uppercase(),
                "invalid geo region code `{}`",
                terr.id
            );
            region_index.push(([bytes[0], bytes[1]], tidx));
        }
        cc_map.entry(terr.country_code).or_default().push(tidx);
    }

    region_index.sort_unstable_by_key(|(code, _)| *code);
    non_geo_index.sort_unstable_by_key(|(cc, _)| *cc);

    let mut country_code_index: Vec<(u16, Vec<u16>)> = cc_map
        .into_iter()
        .map(|(cc, mut list)| {
            // Put mainCountryForCode=true first, preserving relative XML order for the rest.
            if let Some(pos) = list
                .iter()
                .position(|&i| territories[usize::from(i)].main_country_for_code)
            {
                let main = list.remove(pos);
                list.insert(0, main);
            }
            (cc, list)
        })
        .collect();
    country_code_index.sort_unstable_by_key(|(cc, _)| *cc);

    // Emit flat static Rust code
    let mut out = String::with_capacity(512 * 1024);
    out.push_str(
        "// @generated by build.rs from Google libphonenumber XML metadata. Do not edit.\n\n",
    );
    let _ = writeln!(
        out,
        "pub const METADATA_VERSION: &str = {metadata_version:?};\n"
    );

    // PATTERNS
    let _ = writeln!(out, "pub static PATTERNS: &[&str] = &[");
    for pat in &pool.patterns {
        let _ = writeln!(out, "    {pat:?},");
    }
    out.push_str("];\n\n");

    // PATTERN_CAPTURES
    let _ = writeln!(out, "pub static PATTERN_CAPTURES: &[bool] = &[");
    for chunk in pool.captures.chunks(16) {
        out.push_str("    ");
        for &b in chunk {
            let _ = write!(out, "{b}, ");
        }
        out.push('\n');
    }
    out.push_str("];\n\n");

    // TERRITORIES
    out.push_str("pub static TERRITORIES: &[TerritoryMetadata] = &[\n");
    for terr in &territories {
        out.push_str("    TerritoryMetadata {\n");
        let _ = writeln!(out, "        id: {:?},", terr.id);
        let _ = writeln!(out, "        country_code: {},", terr.country_code);
        let _ = writeln!(
            out,
            "        main_country_for_code: {},",
            terr.main_country_for_code
        );
        let _ = writeln!(
            out,
            "        mobile_number_portable_region: {},",
            terr.mobile_number_portable_region
        );
        let _ = writeln!(
            out,
            "        same_mobile_and_fixed_line_pattern: {},",
            terr.same_mobile_and_fixed_line_pattern
        );
        let _ = writeln!(
            out,
            "        has_intl_number_formats: {},",
            terr.has_intl_number_formats
        );
        let _ = writeln!(
            out,
            "        leading_digits_pattern_id: {},",
            terr.leading_digits_pattern_id
        );
        let _ = writeln!(
            out,
            "        international_prefix_pattern_id: {},",
            terr.international_prefix_pattern_id
        );
        let _ = writeln!(
            out,
            "        preferred_international_prefix: {},",
            fmt_opt_str(terr.preferred_international_prefix.as_deref())
        );
        let _ = writeln!(
            out,
            "        national_prefix: {},",
            fmt_opt_str(terr.national_prefix.as_deref())
        );
        let _ = writeln!(
            out,
            "        national_prefix_for_parsing_pattern_id: {},",
            terr.national_prefix_for_parsing_pattern_id
        );
        let _ = writeln!(
            out,
            "        national_prefix_transform_rule: {},",
            fmt_opt_str(terr.national_prefix_transform_rule.as_deref())
        );
        let _ = writeln!(
            out,
            "        preferred_extn_prefix: {},",
            fmt_opt_str(terr.preferred_extn_prefix.as_deref())
        );
        out.push_str("        general_desc: ");
        write_desc(&mut out, &terr.general_desc);
        out.push_str(",\n");
        for (field, desc) in [
            ("fixed_line", terr.fixed_line.as_ref()),
            ("mobile", terr.mobile.as_ref()),
            ("toll_free", terr.toll_free.as_ref()),
            ("premium_rate", terr.premium_rate.as_ref()),
            ("shared_cost", terr.shared_cost.as_ref()),
            ("personal_number", terr.personal_number.as_ref()),
            ("voip", terr.voip.as_ref()),
            ("pager", terr.pager.as_ref()),
            ("uan", terr.uan.as_ref()),
            ("voicemail", terr.voicemail.as_ref()),
            (
                "no_international_dialling",
                terr.no_international_dialling.as_ref(),
            ),
        ] {
            let _ = write!(out, "        {field}: ");
            write_opt_desc(&mut out, desc);
            out.push_str(",\n");
        }
        out.push_str("        number_formats: &[\n");
        for nf in &terr.number_formats {
            out.push_str("            ");
            write_number_format(&mut out, nf);
            out.push_str(",\n");
        }
        out.push_str("        ],\n");
        out.push_str("    },\n");
    }
    out.push_str("];\n\n");

    // REGION_INDEX
    out.push_str("pub static REGION_INDEX: &[([u8; 2], u16)] = &[\n");
    for (code, idx) in &region_index {
        let _ = writeln!(out, "    ([{}, {}], {}),", code[0], code[1], idx);
    }
    out.push_str("];\n\n");

    // COUNTRY_CODE_INDEX
    out.push_str("pub static COUNTRY_CODE_INDEX: &[(u16, &[u16])] = &[\n");
    for (cc, list) in &country_code_index {
        let _ = write!(out, "    ({cc}, &[");
        for (i, idx) in list.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "{idx}");
        }
        out.push_str("]),\n");
    }
    out.push_str("];\n\n");

    // NON_GEO_INDEX
    out.push_str("pub static NON_GEO_INDEX: &[(u16, u16)] = &[\n");
    for (cc, idx) in &non_geo_index {
        let _ = writeln!(out, "    ({cc}, {idx}),");
    }
    out.push_str("];\n\n");

    // ALT_FORMATS_INDEX
    out.push_str("pub static ALT_FORMATS_INDEX: &[(u16, &[NumberFormat])] = &[\n");
    for (cc, formats) in &alt_groups {
        let _ = writeln!(out, "    ({cc}, &[");
        for nf in formats {
            out.push_str("        ");
            write_number_format(&mut out, nf);
            out.push_str(",\n");
        }
        out.push_str("    ]),\n");
    }
    out.push_str("];\n");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
    let dest = Path::new(&out_dir).join("metadata_gen.rs");
    fs::write(&dest, out).expect("failed to write metadata_gen.rs");
}
