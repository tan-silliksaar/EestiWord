//! Estonian spelling and hyphenation from the EKI word lists.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const SILBITUS: &str = include_str!("../../../eestiword/language-data/et/silbitus.dic");
const VORMID: &str = include_str!("../../../eestiword/language-data/et/vormid.txt");
const LEMMAD: &str = include_str!("../../../eestiword/language-data/et/lemmad.txt");

/// Common case, plural and verb endings. A stem must itself be a dictionary word.
const SUFFIXES: &[&str] = &[
    "desse", "tesse", "mata", "mine", "mise", "mist", "nud", "tud", "ksid", "vad", "sid", "sse", "st", "le", "lt", "ni", "na", "ta", "ga", "ks",
    "id", "ud", "de", "te", "d", "t", "s", "l", "a", "e", "i", "u",
];

struct EtData {
    words: BTreeSet<String>,
    hyph: BTreeMap<String, Vec<usize>>,
}

fn data() -> &'static EtData {
    static DATA: OnceLock<EtData> = OnceLock::new();
    DATA.get_or_init(load)
}

fn load() -> EtData {
    let mut words = BTreeSet::new();
    let mut hyph = BTreeMap::new();
    for line in SILBITUS.lines() {
        let marked = line.trim();
        if marked.is_empty() {
            continue;
        }
        insert_plain(&mut words, marked);
        insert_parts(&mut words, marked);
        let plain = strip_marks(marked);
        if plain.is_empty() {
            continue;
        }
        let key = plain.to_lowercase();
        hyph.entry(key).or_insert_with(|| break_chars(marked));
    }
    for line in VORMID.lines().chain(LEMMAD.lines()) {
        let marked = line.trim();
        insert_plain(&mut words, marked);
        insert_parts(&mut words, marked);
    }
    EtData { words, hyph }
}

fn insert_plain(words: &mut BTreeSet<String>, marked: &str) {
    let plain = strip_marks(marked);
    if !plain.is_empty() && !plain.contains(char::is_whitespace) {
        words.insert(plain.to_lowercase());
    }
}

fn insert_parts(words: &mut BTreeSet<String>, marked: &str) {
    if marked.contains('+') || marked.contains('|') {
        for part in marked.split(['+', '|']) {
            insert_plain(words, part);
        }
    }
}

fn strip_marks(marked: &str) -> String {
    marked.chars().filter(|c| *c != '-' && *c != '+' && *c != '|' && *c != '?').collect()
}

/// Character indices where a hyphen may go, from `-` syllable marks and `+` compound marks.
fn break_chars(marked: &str) -> Vec<usize> {
    let mut pts = Vec::new();
    let mut chars = 0usize;
    for c in marked.chars() {
        if c == '-' || c == '+' {
            if chars > 0 {
                pts.push(chars);
            }
        } else if c != '?' && c != '|' {
            chars += 1;
        }
    }
    pts
}

/// Whether `word` is accepted by the Estonian dictionary, ignoring case.
pub fn is_word(word: &str) -> bool {
    let key = normalize(word);
    if key.is_empty() {
        return false;
    }
    if key.contains('-') {
        return key.split('-').filter(|p| !p.is_empty()).all(|p| known(p, 0));
    }
    known(&key, 0)
}

fn known(key: &str, depth: usize) -> bool {
    if data().words.contains(key) || prefix_form(key) || compound_split(key, depth).is_some() {
        return true;
    }
    if depth > 0 {
        return false;
    }
    SUFFIXES.iter().any(|suf| key.strip_suffix(suf).is_some_and(|stem| stem.chars().count() >= 4 && data().words.contains(stem)))
}

/// A missing inflection is accepted when a dictionary form continues the same stem.
fn prefix_form(key: &str) -> bool {
    let n = key.chars().count();
    if n < 6 {
        return false;
    }
    data().words.range(key.to_string()..).next().is_some_and(|next| {
        next.starts_with(key) && {
            let extra = next.chars().count().saturating_sub(n);
            (1..=3).contains(&extra)
        }
    })
}

fn compound_split(key: &str, depth: usize) -> Option<usize> {
    if depth > 3 {
        return None;
    }
    let chars: Vec<char> = key.chars().collect();
    let n = chars.len();
    if n < 6 {
        return None;
    }
    for i in 3..n.saturating_sub(2) {
        let left: String = chars[..i].iter().collect();
        if !compound_left(&left) {
            continue;
        }
        for link in ["", "i", "e"] {
            let rest: String = chars[i..].iter().collect();
            let Some(right) = rest.strip_prefix(link) else {
                continue;
            };
            if right.chars().count() >= 3 && known(right, depth + 1) {
                return Some(i + link.chars().count());
            }
        }
    }
    None
}

fn compound_left(left: &str) -> bool {
    if data().words.contains(left) {
        return true;
    }
    left.strip_suffix("mis").is_some_and(|stem| stem.chars().count() >= 3 && data().words.contains(&format!("{stem}mine")))
}

/// Hyphenation points in `word` as character indices, from the EKI syllable list.
/// Unknown words fall back to a consonant-vowel syllable rule.
pub fn hyphen_points(word: &str) -> Vec<usize> {
    let key = normalize(word);
    if key.is_empty() {
        return Vec::new();
    }
    if key.contains('-') {
        return hyphen_hyphenated(word);
    }
    points_for_key(&key)
}

fn points_for_key(key: &str) -> Vec<usize> {
    if let Some(pts) = data().hyph.get(key) {
        return pts.clone();
    }
    if let Some(at) = compound_split(key, 0) {
        let chars: Vec<char> = key.chars().collect();
        let left: String = chars[..at].iter().collect();
        let right: String = chars[at..].iter().collect();
        let mut pts = points_for_key(&left);
        pts.push(at);
        pts.extend(points_for_key(&right).into_iter().map(|p| p + at));
        pts.sort_unstable();
        pts.dedup();
        return pts;
    }
    syllable_points(key)
}

fn hyphen_hyphenated(word: &str) -> Vec<usize> {
    let mut pts = Vec::new();
    let mut offset = 0usize;
    for part in word.split('-') {
        let part_pts = hyphen_points(part);
        pts.extend(part_pts.into_iter().map(|p| p + offset));
        offset += part.chars().count();
        if offset < word.chars().count() {
            pts.push(offset);
            offset += 1;
        }
    }
    pts
}

fn normalize(word: &str) -> String {
    word.chars().filter(|c| c.is_alphabetic() || *c == '-').collect::<String>().to_lowercase()
}

fn is_vowel(c: char) -> bool {
    matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'õ' | 'ä' | 'ö' | 'ü')
}

/// Keeleabi's Estonian rule: a consonant followed by a vowel, away from the edges.
fn syllable_points(word: &str) -> Vec<usize> {
    let chars: Vec<char> = word.chars().collect();
    let mut pts = Vec::new();
    if chars.len() < 6 {
        return pts;
    }
    for i in 3..chars.len().saturating_sub(3) {
        if !is_vowel(chars[i - 1]) && is_vowel(chars[i]) {
            pts.push(i);
        }
    }
    pts
}

pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphabetic() && c != '-' && c != '\'').filter(|w| w.chars().any(char::is_alphabetic))
}
