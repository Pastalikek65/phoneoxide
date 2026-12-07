//! Thread-safe, lazy, strictly linear-time (`O(N)`) regex cache for metadata patterns.
//!
//! All vendored metadata patterns are verified at build time to be pure ASCII digit
//! regular expressions without lookarounds or backreferences, matched strictly anchored
//! at byte 0 against 2–17 byte ASCII strings.
//!
//! To keep RSS well below Python `phonenumbers` even when all 245 regions are touched:
//! - Pure ASCII digit literals (`"0"`, `"1"`, `"00"`, `"011"`, `"800"`, ...) bypass regex
//!   compilation entirely (**0 bytes heap**).
//! - Non-literal patterns compile a shrunk forward-only ASCII Thompson NFA (`unicode(false)`,
//!   `utf8(false)`, `shrink(true)`), promoting compact one-pass patterns (`<= 4 KiB`) into an
//!   `O(N)` `onepass::DFA` and keeping all others as compact `PikeVM` NFAs (zero dense DFAs,
//!   zero per-pattern hybrid caches, zero backtracking).
//! - Mutable search scratch (`pikevm::Cache` and `onepass::Cache`) is shared per thread via a
//!   single `thread_local!` rather than allocated per pattern, and capture slots live on the stack.

use std::cell::RefCell;
use std::sync::OnceLock;

use regex_automata::dfa::onepass;
use regex_automata::nfa::thompson::{self, pikevm, WhichCaptures};
use regex_automata::util::primitives::{NonMaxUsize, PatternID};
use regex_automata::util::syntax;
use regex_automata::{Anchored, Input};

use crate::metadata::{pattern_count, pattern_needs_captures, pattern_str, NO_PATTERN};

/// Maximum number of capture slots tracked on the stack (`0` = full match, `1..=9` = `$1..$9`).
const MAX_CAPTURE_GROUPS: usize = 10;

/// Maximum serialized transition-table budget for promoting a pattern to a `onepass::DFA` (4 KiB).
const ONEPASS_SIZE_LIMIT: usize = 4 * 1024;

/// Compiled representation of a single metadata pattern (prefix or full-match variant).
///
/// Automata variants are boxed so `OnceLock<CompiledPattern>` stays compact (~32 bytes),
/// keeping the lazy 2,172-entry table tiny (~139 KiB) before patterns are touched.
enum CompiledPattern {
    /// Pure ASCII digit literal (e.g. `"0"`, `"011"`, `"800"`): zero automaton heap allocation.
    Literal(&'static str),
    /// Single-pass anchored DFA (`<= 4 KiB`) supporting both matching and capture extraction.
    OnePass {
        dfa: Box<onepass::DFA>,
        group_len: u8,
    },
    /// Compact shrunk Thompson NFA executed by `PikeVM` (guaranteed `O(N)` linear time).
    Pike {
        vm: Box<pikevm::PikeVM>,
        group_len: u8,
    },
}

/// Per-thread reusable scratch caches shared across all 2,172 metadata patterns.
struct ThreadScratch {
    pike: Option<pikevm::Cache>,
    onepass: Option<onepass::Cache>,
}

impl ThreadScratch {
    const fn new() -> Self {
        Self {
            pike: None,
            onepass: None,
        }
    }

    #[inline]
    fn pike_cache(&mut self, vm: &pikevm::PikeVM) -> &mut pikevm::Cache {
        match self.pike {
            Some(ref mut cache) => {
                cache.reset(vm);
                cache
            }
            None => self.pike.insert(vm.create_cache()),
        }
    }

    #[inline]
    fn onepass_cache(&mut self, dfa: &onepass::DFA) -> &mut onepass::Cache {
        match self.onepass {
            Some(ref mut cache) => {
                cache.reset(dfa);
                cache
            }
            None => self.onepass.insert(dfa.create_cache()),
        }
    }
}

thread_local! {
    static SCRATCH: RefCell<ThreadScratch> = const { RefCell::new(ThreadScratch::new()) };
}

/// Per-pattern lazy cache entry splitting prefix (`Anchored::Yes`) and full-match
/// (`\A(?:pat)\z`) automata so neither is compiled unless actually queried.
struct PatternEntry {
    prefix: OnceLock<CompiledPattern>,
    full: OnceLock<CompiledPattern>,
}

impl PatternEntry {
    const fn new() -> Self {
        Self {
            prefix: OnceLock::new(),
            full: OnceLock::new(),
        }
    }
}

static CACHE: OnceLock<Box<[PatternEntry]>> = OnceLock::new();

#[inline]
fn cache_entries() -> &'static [PatternEntry] {
    CACHE.get_or_init(|| {
        let count = pattern_count();
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            entries.push(PatternEntry::new());
        }
        entries.into_boxed_slice()
    })
}

#[inline]
fn is_plain_ascii_digits(pat: &str) -> bool {
    !pat.is_empty() && pat.bytes().all(|b| b.is_ascii_digit())
}

fn compile_ascii_automaton(pattern: &str, which_captures: WhichCaptures) -> CompiledPattern {
    let nfa = thompson::NFA::compiler()
        .syntax(syntax::Config::new().unicode(false).utf8(false))
        .configure(
            thompson::Config::new()
                .shrink(true)
                .utf8(false)
                .which_captures(which_captures),
        )
        .build(pattern)
        .expect("build.rs verified valid ASCII metadata pattern");

    let group_len = nfa
        .group_info()
        .group_len(PatternID::ZERO)
        .min(MAX_CAPTURE_GROUPS) as u8;

    // OnePass DFA requires at least Implicit group-0 slots to report match boundaries.
    if !matches!(which_captures, WhichCaptures::None) {
        if let Ok(dfa) = onepass::DFA::builder()
            .configure(
                onepass::Config::new()
                    .size_limit(Some(ONEPASS_SIZE_LIMIT))
                    .byte_classes(true),
            )
            .build_from_nfa(nfa.clone())
        {
            return CompiledPattern::OnePass {
                dfa: Box::new(dfa),
                group_len,
            };
        }
    }

    let vm = pikevm::PikeVM::new_from_nfa(nfa).expect("valid NFA must build PikeVM");
    CompiledPattern::Pike {
        vm: Box::new(vm),
        group_len,
    }
}

#[inline]
fn get_prefix_pattern(pattern_id: u16) -> Option<&'static CompiledPattern> {
    if pattern_id == NO_PATTERN {
        return None;
    }
    let idx = usize::from(pattern_id);
    let entry = cache_entries().get(idx)?;
    Some(entry.prefix.get_or_init(|| {
        let pat = pattern_str(pattern_id).expect("valid pattern_id");
        if is_plain_ascii_digits(pat) {
            return CompiledPattern::Literal(pat);
        }
        let which = if pattern_needs_captures(pattern_id) {
            WhichCaptures::All
        } else {
            WhichCaptures::Implicit
        };
        compile_ascii_automaton(pat, which)
    }))
}

#[inline]
fn get_full_pattern(pattern_id: u16) -> Option<&'static CompiledPattern> {
    if pattern_id == NO_PATTERN {
        return None;
    }
    let idx = usize::from(pattern_id);
    let entry = cache_entries().get(idx)?;
    Some(entry.full.get_or_init(|| {
        let pat = pattern_str(pattern_id).expect("valid pattern_id");
        if is_plain_ascii_digits(pat) {
            return CompiledPattern::Literal(pat);
        }
        let which = if pattern_needs_captures(pattern_id) {
            WhichCaptures::All
        } else {
            // Use Implicit so compact patterns can promote to fast OnePass DFA;
            // non-onepass patterns stay as shrunk PikeVM NFAs.
            WhichCaptures::Implicit
        };
        let mut anchored = String::with_capacity(pat.len() + 8);
        anchored.push_str("\\A(?:");
        anchored.push_str(pat);
        anchored.push_str(")\\z");
        compile_ascii_automaton(&anchored, which)
    }))
}

/// Zero-allocation stack-resident capture spans (`$0`..`$9`) returned by prefix or full matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchCaptures {
    spans: [Option<(usize, usize)>; MAX_CAPTURE_GROUPS],
    group_len: usize,
}

impl MatchCaptures {
    /// Returns the byte end offset of the overall match (group `0`).
    #[inline]
    pub fn full_end(&self) -> usize {
        self.spans[0].map_or(0, |(_, end)| end)
    }

    /// Returns the number of capture groups in the pattern (including group `0`).
    #[inline]
    pub const fn group_len(&self) -> usize {
        self.group_len
    }

    /// Returns the matched substring for capture group `index` (`0` = full match, `1` = `$1`, ...).
    #[inline]
    pub fn group<'a>(&self, index: usize, haystack: &'a str) -> Option<&'a str> {
        let (start, end) = (*self.spans.get(index)?)?;
        haystack.get(start..end)
    }

    /// Expands a replacement template containing `$1`..`$9` (and `$$`) against `haystack`.
    ///
    /// Unrecognized tokens such as `$CC` are preserved verbatim so callers can substitute
    /// carrier codes separately when needed.
    pub fn expand_template(&self, template: &str, haystack: &str) -> String {
        expand_captures_template(self, template, haystack)
    }
}

#[inline]
fn slots_to_captures(
    slots: &[Option<NonMaxUsize>; MAX_CAPTURE_GROUPS * 2],
    group_len: usize,
) -> MatchCaptures {
    let mut spans = [None; MAX_CAPTURE_GROUPS];
    let capped = group_len.min(MAX_CAPTURE_GROUPS);
    for (i, slot) in spans.iter_mut().enumerate().take(capped) {
        if let (Some(s), Some(e)) = (slots[i * 2], slots[i * 2 + 1]) {
            *slot = Some((s.get(), e.get()));
        }
    }
    MatchCaptures {
        spans,
        group_len: capped,
    }
}

#[inline]
fn run_is_match(compiled: &CompiledPattern, text: &str, full_literal: bool) -> bool {
    match compiled {
        CompiledPattern::Literal(lit) => {
            if full_literal {
                text == *lit
            } else {
                text.starts_with(lit)
            }
        }
        CompiledPattern::OnePass { dfa, .. } => {
            let input = Input::new(text).anchored(Anchored::Yes);
            let mut slots = [None; 2];
            SCRATCH.with(|cell| {
                let mut scratch = cell.borrow_mut();
                let cache = scratch.onepass_cache(dfa);
                dfa.try_search_slots(cache, &input, &mut slots)
                    .ok()
                    .flatten()
                    .is_some()
            })
        }
        CompiledPattern::Pike { vm, .. } => {
            let input = Input::new(text).anchored(Anchored::Yes);
            SCRATCH.with(|cell| {
                let mut scratch = cell.borrow_mut();
                let cache = scratch.pike_cache(vm);
                vm.is_match(cache, input)
            })
        }
    }
}

#[inline]
fn run_find_end(compiled: &CompiledPattern, text: &str) -> Option<usize> {
    match compiled {
        CompiledPattern::Literal(lit) => text.starts_with(lit).then_some(lit.len()),
        CompiledPattern::OnePass { dfa, .. } => {
            let input = Input::new(text).anchored(Anchored::Yes);
            let mut slots = [None; 2];
            SCRATCH.with(|cell| {
                let mut scratch = cell.borrow_mut();
                let cache = scratch.onepass_cache(dfa);
                dfa.try_search_slots(cache, &input, &mut slots)
                    .ok()
                    .flatten()?;
                slots[1].map(NonMaxUsize::get)
            })
        }
        CompiledPattern::Pike { vm, .. } => {
            let input = Input::new(text).anchored(Anchored::Yes);
            let mut slots = [None; 2];
            SCRATCH.with(|cell| {
                let mut scratch = cell.borrow_mut();
                let cache = scratch.pike_cache(vm);
                vm.search_slots(cache, &input, &mut slots)?;
                slots[1].map(NonMaxUsize::get)
            })
        }
    }
}

#[inline]
fn run_captures(
    compiled: &CompiledPattern,
    text: &str,
    full_literal: bool,
) -> Option<MatchCaptures> {
    match compiled {
        CompiledPattern::Literal(lit) => {
            let matched = if full_literal {
                text == *lit
            } else {
                text.starts_with(lit)
            };
            if !matched {
                return None;
            }
            let mut spans = [None; MAX_CAPTURE_GROUPS];
            spans[0] = Some((0, lit.len()));
            Some(MatchCaptures {
                spans,
                group_len: 1,
            })
        }
        CompiledPattern::OnePass { dfa, group_len } => {
            let group_len = usize::from(*group_len);
            let input = Input::new(text).anchored(Anchored::Yes);
            let mut slots = [None; MAX_CAPTURE_GROUPS * 2];
            let slot_count = (group_len * 2).min(slots.len());
            let matched = SCRATCH.with(|cell| {
                let mut scratch = cell.borrow_mut();
                let cache = scratch.onepass_cache(dfa);
                dfa.try_search_slots(cache, &input, &mut slots[..slot_count])
                    .ok()
                    .flatten()
                    .is_some()
            });
            matched.then(|| slots_to_captures(&slots, group_len))
        }
        CompiledPattern::Pike { vm, group_len } => {
            let group_len = usize::from(*group_len);
            let input = Input::new(text).anchored(Anchored::Yes);
            let mut slots = [None; MAX_CAPTURE_GROUPS * 2];
            let slot_count = (group_len * 2).min(slots.len());
            let matched = SCRATCH.with(|cell| {
                let mut scratch = cell.borrow_mut();
                let cache = scratch.pike_cache(vm);
                vm.search_slots(cache, &input, &mut slots[..slot_count])
                    .is_some()
            });
            matched.then(|| slots_to_captures(&slots, group_len))
        }
    }
}

/// Returns `true` if `pattern_id` matches the entire string `text` (`\A(?:pattern)\z`).
#[inline]
pub fn is_full_match(pattern_id: u16, text: &str) -> bool {
    let Some(compiled) = get_full_pattern(pattern_id) else {
        return false;
    };
    run_is_match(compiled, text, true)
}

/// Returns `true` if `pattern_id` matches a prefix starting at byte 0 of `text`.
#[inline]
pub fn is_prefix_match(pattern_id: u16, text: &str) -> bool {
    let Some(compiled) = get_prefix_pattern(pattern_id) else {
        return false;
    };
    run_is_match(compiled, text, false)
}

/// Matches `pattern_id` anchored at byte 0 of `text` and returns the match end byte offset.
#[inline]
pub fn find_prefix_end(pattern_id: u16, text: &str) -> Option<usize> {
    let compiled = get_prefix_pattern(pattern_id)?;
    run_find_end(compiled, text)
}

/// Matches `pattern_id` anchored at byte 0 of `text` and returns capture spans (`$0..$9`).
#[inline]
pub fn captures_prefix(pattern_id: u16, text: &str) -> Option<MatchCaptures> {
    let compiled = get_prefix_pattern(pattern_id)?;
    run_captures(compiled, text, false)
}

/// Matches `pattern_id` against the entire `text` (`\A(?:pattern)\z`) and returns capture spans.
#[inline]
pub fn captures_full(pattern_id: u16, text: &str) -> Option<MatchCaptures> {
    let compiled = get_full_pattern(pattern_id)?;
    run_captures(compiled, text, true)
}

/// Formats `text` by matching `pattern_id` against the entire string and expanding `template`
/// (`$1`..`$9`). Returns `None` if `pattern_id` does not match the full string.
#[inline]
pub fn replace_full(pattern_id: u16, text: &str, template: &str) -> Option<String> {
    let caps = captures_full(pattern_id, text)?;
    Some(expand_captures_template(&caps, template, text))
}

/// Expands `$1`..`$9` (and `$$`) placeholders in `template` using `caps` over `haystack`.
pub fn expand_captures_template(caps: &MatchCaptures, template: &str, haystack: &str) -> String {
    let mut out = String::with_capacity(template.len() + haystack.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    let mut literal_start = 0;

    while i < bytes.len() {
        if bytes[i] == b'$' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if next.is_ascii_digit() && next != b'0' {
                out.push_str(&template[literal_start..i]);
                let group_idx = usize::from(next - b'0');
                if let Some(val) = caps.group(group_idx, haystack) {
                    out.push_str(val);
                }
                i += 2;
                literal_start = i;
                continue;
            }
            if next == b'$' {
                out.push_str(&template[literal_start..i]);
                out.push('$');
                i += 2;
                literal_start = i;
                continue;
            }
        }
        i += 1;
    }

    if literal_start < template.len() {
        out.push_str(&template[literal_start..]);
    }
    out
}
