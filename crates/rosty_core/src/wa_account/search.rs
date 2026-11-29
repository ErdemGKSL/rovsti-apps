//! Search inside chats: the folding the index and the query share, the query's terms and its FTS5 form, whether a
//! text matches, and the snippet and highlight ranges of a hit.
//!
//! Folding is the contact search's (`crate::search::fold`): case and diacritics go, Turkish letters fold to their
//! base (`ı İ I i -> i`, `ş -> s`, `ğ -> g`, `ü -> u`, `ö -> o`, `ç -> c`). The device index stores the folded text
//! in an FTS5 `unicode61` table; a word term is a prefix match at the start of a token, as FTS5 reads `"term"*`. A
//! term with no letter or digit (an emoji, a symbol) is not a token to FTS5 and matches the folded text anywhere.
//! Ranges are in UTF-16 units, as Kotlin strings count.

use serde::Serialize;

use crate::search::fold_char;

/// At most this many terms are read from a query.
pub const MAX_TERMS: usize = 8;
/// A longer term is cut.
pub const MAX_TERM_CHARS: usize = 64;

/// Case- and diacritic-folded copy of `text` (what the index stores).
#[must_use]
pub fn fold(text: &str) -> String {
    crate::search::fold(text)
}

/// A folded text that remembers where each original character went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folded {
    pub text: String,
    /// Per original character: its folded byte range (empty when folding dropped it).
    spans: Vec<(usize, usize)>,
    /// Per original character: its UTF-16 start; one more entry for the end.
    utf16: Vec<usize>,
}

impl Folded {
    #[must_use]
    pub fn new(original: &str) -> Self {
        let mut text = String::with_capacity(original.len());
        let mut spans = Vec::with_capacity(original.len());
        let mut utf16 = Vec::with_capacity(original.len() + 1);
        let mut unit = 0;
        for c in original.chars() {
            utf16.push(unit);
            unit += c.len_utf16();
            let start = text.len();
            fold_char(c, &mut text);
            spans.push((start, text.len()));
        }
        utf16.push(unit);
        Self { text, spans, utf16 }
    }

    /// The original characters a folded byte range covers, as a char range.
    fn chars_of(&self, start: usize, end: usize) -> Option<(usize, usize)> {
        let first = self.spans.iter().position(|&(s, e)| e > start && s < end)?;
        let mut last = self
            .spans
            .iter()
            .rposition(|&(s, e)| e > start && s < end)?;
        // Marks folding dropped (a combining accent) belong to the letter before them.
        while self.spans.get(last + 1).is_some_and(|&(s, e)| s == e) {
            last += 1;
        }
        Some((first, last + 1))
    }

    /// The original UTF-16 range of a char range.
    fn utf16_of(&self, (start, end): (usize, usize)) -> [usize; 2] {
        [self.utf16[start], self.utf16[end]]
    }
}

/// What kind of term: a word (letters and digits, a prefix of a token) or a symbol run (anywhere).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TermKind {
    Word,
    Symbol,
}

/// One folded term of a query.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Term {
    pub text: String,
    pub kind: TermKind,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric()
}

fn is_separator(c: char) -> bool {
    c.is_whitespace()
        || c.is_ascii_punctuation()
        || matches!(c, '\u{2010}'..='\u{2027}' | '«' | '»' | '¿' | '¡')
}

/// The terms of a query: folded runs of letters and digits (words) and of other visible characters (symbols such
/// as emoji), split at spaces and punctuation; once each, at most [`MAX_TERMS`].
#[must_use]
pub fn terms(query: &str) -> Vec<Term> {
    let folded = fold(query);
    let mut out: Vec<Term> = Vec::new();
    let mut current = String::new();
    let mut kind = TermKind::Word;
    let push = |text: &mut String, kind: TermKind, out: &mut Vec<Term>| {
        if !text.is_empty() {
            let cut: String = text.chars().take(MAX_TERM_CHARS).collect();
            if out.len() < MAX_TERMS && !out.iter().any(|t| t.text == cut) {
                out.push(Term { text: cut, kind });
            }
            text.clear();
        }
    };
    for c in folded.chars() {
        let this = if is_separator(c) {
            None
        } else if is_word(c) {
            Some(TermKind::Word)
        } else {
            Some(TermKind::Symbol)
        };
        match this {
            None => push(&mut current, kind, &mut out),
            Some(k) => {
                if k != kind {
                    push(&mut current, kind, &mut out);
                    kind = k;
                }
                current.push(c);
            }
        }
    }
    push(&mut current, kind, &mut out);
    out
}

/// The FTS5 `MATCH` text of the word terms (each a quoted prefix, all required); `None` when the query has none.
#[must_use]
pub fn fts_query(terms: &[Term]) -> Option<String> {
    let words: Vec<String> = terms
        .iter()
        .filter(|t| t.kind == TermKind::Word)
        .map(|t| format!("\"{}\"*", t.text.replace('"', "")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// The symbol terms, for the substring filter that follows the FTS match.
#[must_use]
pub fn symbol_terms(terms: &[Term]) -> Vec<&str> {
    terms
        .iter()
        .filter(|t| t.kind == TermKind::Symbol)
        .map(|t| t.text.as_str())
        .collect()
}

/// Where `term` occurs in a folded text: byte ranges; a word only at the start of a token.
fn occurrences(folded: &str, term: &Term) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    if term.text.is_empty() {
        return out;
    }
    for (at, _) in folded.match_indices(term.text.as_str()) {
        let starts_token = folded[..at].chars().next_back().is_none_or(|p| !is_word(p));
        if term.kind == TermKind::Symbol || starts_token {
            out.push((at, at + term.text.len()));
        }
    }
    out
}

/// Whether every term occurs in `text` (folded here).
#[must_use]
pub fn matches(text: &str, terms: &[Term]) -> bool {
    if terms.is_empty() {
        return false;
    }
    let folded = fold(text);
    terms.iter().all(|t| !occurrences(&folded, t).is_empty())
}

/// The char ranges of every occurrence of every term in `folded`, sorted and merged.
fn char_ranges(folded: &Folded, terms: &[Term]) -> Vec<(usize, usize)> {
    let mut ranges: Vec<(usize, usize)> = terms
        .iter()
        .flat_map(|t| occurrences(&folded.text, t))
        .filter_map(|(s, e)| folded.chars_of(s, e))
        .collect();
    ranges.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(ranges.len());
    for (s, e) in ranges {
        match merged.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    merged
}

/// The highlight ranges of the terms in `text`, in UTF-16 units of `text`.
#[must_use]
pub fn highlight(text: &str, terms: &[Term]) -> Vec<[usize; 2]> {
    let folded = Folded::new(text);
    char_ranges(&folded, terms)
        .into_iter()
        .map(|r| folded.utf16_of(r))
        .collect()
}

/// A hit's text cut around its first match, with the match ranges in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Snippet {
    /// On one line; `…` marks a cut at either end.
    pub text: String,
    /// In UTF-16 units of [`Self::text`].
    pub ranges: Vec<[usize; 2]>,
}

/// Characters of context before the first match.
pub const SNIPPET_BEFORE: usize = 32;
/// The longest snippet, in characters (without the ellipses).
pub const SNIPPET_CHARS: usize = 140;

/// The snippet of `text` for `terms`: from a little before the first match (at a word start when one is near),
/// at most [`SNIPPET_CHARS`], newlines as spaces. A text with no match starts at its beginning.
#[must_use]
pub fn snippet(text: &str, terms: &[Term]) -> Snippet {
    let folded = Folded::new(text);
    let ranges = char_ranges(&folded, terms);
    let chars: Vec<char> = text.chars().collect();
    let first = ranges.first().map_or(0, |r| r.0);
    let mut start = first.saturating_sub(SNIPPET_BEFORE);
    if start > 0 {
        // Begin after a space when one is near, so the snippet does not open mid-word.
        if let Some(space) = (start..first).find(|&i| chars[i].is_whitespace()) {
            start = space + 1;
        }
    }
    let end = (start + SNIPPET_CHARS).min(chars.len());
    let mut out = String::new();
    let mut units = 0;
    if start > 0 {
        out.push('…');
        units += 1;
    }
    let base = units;
    let mut unit_at = Vec::with_capacity(end - start + 1);
    for &c in &chars[start..end] {
        unit_at.push(units);
        let c = if c == '\n' || c == '\r' || c == '\t' {
            ' '
        } else {
            c
        };
        out.push(c);
        units += c.len_utf16();
    }
    unit_at.push(units);
    if end < chars.len() {
        out.push('…');
    }
    let ranges = ranges
        .into_iter()
        .filter(|&(s, e)| e > start && s < end)
        .map(|(s, e)| {
            let (s, e) = (s.max(start) - start, e.min(end) - start);
            [unit_at[s], unit_at[e]]
        })
        .collect();
    debug_assert!(base <= units);
    Snippet {
        text: out.trim_end().to_owned(),
        ranges,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn word(t: &str) -> Term {
        Term {
            text: t.to_owned(),
            kind: TermKind::Word,
        }
    }

    #[test]
    fn turkish_letters_fold_both_ways() {
        assert_eq!(fold("İSTANBUL ılık Şağüöç"), "istanbul ilik saguoc");
        assert_eq!(terms("IŞIK"), vec![word("isik")]);
        assert!(matches("Işık geldi", &terms("isik")));
        assert!(matches("isik", &terms("IŞIK")));
        assert!(matches("Gönül Çiçek", &terms("gonul cicek")));
        assert!(matches("ĞÜÖÇ", &terms("guoc")));
    }

    #[test]
    fn words_are_prefixes_of_tokens() {
        let t = terms("yar");
        assert!(matches("Yarın görüşürüz", &t));
        assert!(!matches("hayat", &t), "not inside a word");
        assert!(matches("hayat ve yarın", &t));
        // Every term must be there.
        assert!(!matches("yarın", &terms("yarın akşam")));
    }

    #[test]
    fn query_terms_split_words_and_symbols() {
        let got = terms("  Toplantı, 🎉🎉 saat-3  toplantı ");
        assert_eq!(
            got,
            vec![
                word("toplanti"),
                Term {
                    text: "🎉🎉".into(),
                    kind: TermKind::Symbol
                },
                word("saat"),
                word("3"),
            ]
        );
        assert_eq!(
            fts_query(&got).as_deref(),
            Some(r#""toplanti"* "saat"* "3"*"#)
        );
        assert_eq!(symbol_terms(&got), vec!["🎉🎉"]);
        assert_eq!(fts_query(&terms("🎉")), None);
        assert!(terms(" ,.; ").is_empty());
        assert_eq!(terms(&"a ".repeat(20)).len(), 1);
        let many: String = (0..20).map(|i| format!("w{i} ")).collect();
        assert_eq!(terms(&many).len(), MAX_TERMS);
    }

    #[test]
    fn emoji_and_mixed_scripts_match() {
        assert!(matches("Doğum günün kutlu olsun 🎂🎉", &terms("🎉")));
        assert!(matches("Doğum günün 🎂🎉", &terms("dogum 🎂")));
        // A ZWJ family emoji stays one symbol term.
        let family = "👨‍👩‍👧";
        assert_eq!(terms(family).len(), 1);
        assert!(matches(&format!("aile {family}"), &terms(family)));
        assert!(matches(
            "Привет İstanbul 東京",
            &terms("привет istanbul 東京")
        ));
        assert!(matches("ΕΛΛΆΔΑ", &terms("ελλάδα")));
    }

    #[test]
    fn highlights_cover_the_original_characters() {
        // "İ" folds to one byte in "i"; the range is one UTF-16 unit of the original.
        assert_eq!(
            highlight("Merhaba İstanbul", &terms("istanbul")),
            vec![[8, 16]]
        );
        // An emoji is two UTF-16 units.
        assert_eq!(highlight("a 🎉 b", &terms("🎉")), vec![[2, 4]]);
        // Two terms next to each other merge; occurrences are all found.
        assert_eq!(highlight("çay çay", &terms("cay")), vec![[0, 3], [4, 7]]);
        // A combining accent folded away stays inside the range.
        assert_eq!(highlight("cafe\u{301} x", &terms("cafe")), vec![[0, 5]]);
        assert!(highlight("nothing", &terms("zzz")).is_empty());
    }

    #[test]
    fn snippets_cut_around_the_first_hit() {
        let text = format!(
            "{} önemli toplantı yarın\nsaat üçte {}",
            "x ".repeat(60),
            "y ".repeat(80)
        );
        let s = snippet(&text, &terms("toplanti"));
        assert!(s.text.starts_with('…'));
        assert!(s.text.ends_with('…'));
        assert!(!s.text.contains('\n'));
        let [a, b] = s.ranges[0];
        let units: Vec<u16> = s.text.encode_utf16().collect();
        assert_eq!(String::from_utf16(&units[a..b]).unwrap(), "toplantı");
        // A short text is whole.
        let short = snippet("Çok güzel 🎉", &terms("🎉"));
        assert_eq!(short.text, "Çok güzel 🎉");
        assert_eq!(short.ranges, vec![[10, 12]]);
        // No hit: the beginning.
        assert_eq!(snippet("abc", &terms("zzz")).text, "abc");
    }
}
