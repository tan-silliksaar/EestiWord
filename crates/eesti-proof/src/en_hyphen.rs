use crate::en_words::split_compounds;

const SHY: char = '\u{00AD}';
const EDGE: usize = 3;
const INNER: usize = 4;
const MIN_WORD: usize = 6;
const MIN_LETTER: usize = 3;

struct Pattern {
    text: &'static str,
    levels: Vec<u8>,
}

fn patterns() -> &'static [Pattern] {
    static PATTERNS: std::sync::OnceLock<Vec<Pattern>> = std::sync::OnceLock::new();
    PATTERNS.get_or_init(|| {
        include_str!("../../../eestiword/language-data/en/en_US.patterns")
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| {
                let (text, levels) = line.split_once('\t').expect("pattern row");
                Pattern { text, levels: levels.split(',').map(|level| level.parse().expect("level")).collect() }
            })
            .collect()
    })
}

fn exceptions() -> &'static std::collections::HashMap<&'static str, Vec<u8>> {
    static EXCEPTIONS: std::sync::OnceLock<std::collections::HashMap<&str, Vec<u8>>> = std::sync::OnceLock::new();
    EXCEPTIONS.get_or_init(|| {
        include_str!("../../../eestiword/language-data/en/en_US.exceptions")
            .lines()
            .filter(|line| !line.is_empty())
            .map(|line| {
                let (word, mask) = line.split_once('\t').expect("exception row");
                let mask = mask.split(',').map(|bit| bit.parse().expect("mask")).collect();
                (word, mask)
            })
            .collect()
    })
}

/// Plain-text form of Publisher Hyphenate.RunEN.
///
/// Soft hyphens are removed, words are hyphenated with the English US
/// Liang patterns, compounds marked with '_' are hyphenated by part, and
/// a soft hyphen next to '-' is removed.
pub fn hyphenate(text: &str) -> String {
    let mut chars: Vec<char> = text.chars().filter(|character| *character != SHY).collect();
    if chars.is_empty() {
        return String::new();
    }
    let words = distinct_words(&chars);
    let mut table: Vec<(Vec<char>, Vec<char>)> = Vec::new();
    for word in &words {
        let hyphenated = hyphenate_en(word, EDGE, EDGE);
        if hyphenated != *word {
            upsert(&mut table, word.clone(), hyphenated);
        }
    }
    for word in &words {
        if !word.contains(&'-') {
            continue;
        }
        let hyphenated = hyphenate_parts(&split_on(word, '-'), '-');
        if hyphenated != *word {
            upsert(&mut table, word.clone(), hyphenated);
        }
    }
    let marked: Vec<char> = split_compounds(&chars.iter().collect::<String>()).chars().collect();
    add_compounds(&mut table, &marked);
    chars = apply_replacements(chars, &table);
    chars = strip_shy_before_hyphen(chars);
    chars = strip_shy_after_hyphen(chars);
    chars.into_iter().collect()
}

fn hyphenate_en(word: &[char], from_start: usize, from_end: usize) -> Vec<char> {
    let letters = !word.is_empty() && word.iter().all(|character| character.is_alphabetic());
    let upper = !word.is_empty() && word.iter().all(|character| character.is_uppercase());
    if !letters || upper || word.len() < from_start + from_end {
        return word.to_vec();
    }
    hyphenate_liang(word)
}

fn hyphenate_liang(word: &[char]) -> Vec<char> {
    if word.len() <= MIN_WORD {
        return word.to_vec();
    }
    let lower: String = word.iter().collect::<String>().to_lowercase();
    let mask = if let Some(exception) = exceptions().get(lower.as_str()) {
        exception.clone()
    } else {
        let mut mask = mask_from_levels(&levels_for(&lower));
        correct_mask(&mut mask);
        mask
    };
    apply_mask(word, &mask)
}

fn hyphenate_parts(parts: &[Vec<char>], join: char) -> Vec<char> {
    let mut joined = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            joined.push(join);
        }
        let from_start = if index == 0 { EDGE } else { INNER };
        let from_end = if index + 1 == parts.len() { EDGE } else { INNER };
        joined.extend(hyphenate_en(part, from_start, from_end));
    }
    joined
}

fn levels_for(word: &str) -> Vec<u8> {
    let marked = format!(".{word}.");
    let chars: Vec<char> = marked.chars().collect();
    let mut levels = vec![0u8; chars.len()];
    let patterns = patterns();
    if patterns.is_empty() || chars.len() < 2 {
        return levels;
    }
    for start in 0..chars.len().saturating_sub(2) {
        let mut pattern_index = 0usize;
        let mut count = 1usize;
        while start + count <= chars.len() {
            let needle: String = chars[start..start + count].iter().collect();
            if pattern_cmp(&needle, patterns[pattern_index].text) < 0 {
                count += 1;
                continue;
            }
            let found = patterns[pattern_index..].iter().position(|pattern| pattern_cmp(pattern.text, &needle) > 0);
            let Some(offset) = found else {
                break;
            };
            pattern_index += offset;
            if pattern_cmp(&needle, patterns[pattern_index].text) >= 0 {
                let usable = patterns[pattern_index].levels.len().saturating_sub(1);
                for (level_index, level) in patterns[pattern_index].levels.iter().take(usable).enumerate() {
                    let at = start + level_index;
                    if at < levels.len() && *level > levels[at] {
                        levels[at] = *level;
                    }
                }
            }
            count += 1;
        }
    }
    levels
}

/// NHyphenator's pattern order: equal strings compare as greater.
fn pattern_cmp(left: &str, right: &str) -> i32 {
    let left_chars: Vec<char> = left.chars().collect();
    let right_chars: Vec<char> = right.chars().collect();
    let left_shorter = left_chars.len() < right_chars.len();
    let size = if left_shorter { left_chars.len() } else { right_chars.len() };
    for index in 0..size {
        if left_chars[index] < right_chars[index] {
            return -1;
        }
        if left_chars[index] > right_chars[index] {
            return 1;
        }
    }
    if left_shorter { -1 } else { 1 }
}

fn mask_from_levels(levels: &[u8]) -> Vec<u8> {
    let length = levels.len().saturating_sub(2);
    let mut mask = vec![0u8; length];
    for index in 0..length {
        if index != 0 && !levels[index + 1].is_multiple_of(2) {
            mask[index] = 1;
        }
    }
    mask
}

fn correct_mask(mask: &mut [u8]) {
    if mask.len() > MIN_LETTER {
        mask[..MIN_LETTER].fill(0);
        let tail = MIN_LETTER - 1;
        let from = mask.len() - tail;
        mask[from..].fill(0);
    } else {
        mask.fill(0);
    }
}

fn apply_mask(word: &[char], mask: &[u8]) -> Vec<char> {
    let mut result = Vec::new();
    for (index, character) in word.iter().enumerate() {
        if mask.get(index).copied().unwrap_or(0) > 0 {
            result.push(SHY);
        }
        result.push(*character);
    }
    result
}

fn is_ld(character: char) -> bool {
    character.is_alphanumeric() || character == '-' || character == SHY
}

fn distinct_words(text: &[char]) -> Vec<Vec<char>> {
    let mut words = Vec::new();
    let mut current = Vec::new();
    let flush = |current: &mut Vec<char>, words: &mut Vec<Vec<char>>| {
        if current.is_empty() {
            return;
        }
        if !words.iter().any(|word| word == current) {
            words.push(current.clone());
        }
        current.clear();
    };
    for character in text {
        if is_ld(*character) {
            current.push(*character);
        } else {
            flush(&mut current, &mut words);
        }
    }
    flush(&mut current, &mut words);
    words
}

fn split_on(word: &[char], separator: char) -> Vec<Vec<char>> {
    let mut parts = Vec::new();
    let mut current = Vec::new();
    for character in word {
        if *character == separator {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(*character);
        }
    }
    parts.push(current);
    parts
}

fn upsert(table: &mut Vec<(Vec<char>, Vec<char>)>, key: Vec<char>, value: Vec<char>) {
    if let Some(entry) = table.iter_mut().find(|entry| entry.0 == key) {
        entry.1 = value;
    } else {
        table.push((key, value));
    }
}

fn add_compounds(table: &mut Vec<(Vec<char>, Vec<char>)>, marked: &[char]) {
    let mut word = Vec::new();
    let flush = |word: &mut Vec<char>, table: &mut Vec<(Vec<char>, Vec<char>)>| {
        if !word.contains(&'_') {
            word.clear();
            return;
        }
        let parts = split_on(word, '_');
        if parts.len() > 1 {
            let entry = hyphenate_parts(&parts, SHY);
            let key = entry.iter().copied().filter(|character| *character != SHY).collect();
            upsert(table, key, entry);
        }
        word.clear();
    };
    for character in marked {
        if is_ld(*character) || *character == '_' {
            word.push(*character);
        } else {
            flush(&mut word, table);
        }
    }
    flush(&mut word, table);
}

fn apply_replacements(mut text: Vec<char>, table: &[(Vec<char>, Vec<char>)]) -> Vec<char> {
    for (key, value) in table {
        if key.is_empty() {
            continue;
        }
        let mut from = 0usize;
        while from <= text.len() {
            let Some(at) = find_word(&text, key, from) else {
                break;
            };
            let after = at + key.len();
            let left_free = at == 0 || !is_ld(text[at - 1]);
            let right_free = after == text.len() || !is_ld(text[after]);
            if left_free && right_free {
                text.splice(at..after, value.iter().copied());
            }
            let next = at + value.len();
            if next < from {
                break;
            }
            from = next;
        }
    }
    text
}

fn find_word(text: &[char], key: &[char], from: usize) -> Option<usize> {
    if key.is_empty() || from > text.len() || key.len() > text.len().saturating_sub(from) {
        return None;
    }
    (from..=text.len() - key.len()).find(|index| text[*index..*index + key.len()] == *key)
}

fn strip_shy_before_hyphen(text: Vec<char>) -> Vec<char> {
    replace_pair(text, SHY, '-')
}

fn strip_shy_after_hyphen(text: Vec<char>) -> Vec<char> {
    replace_pair(text, '-', SHY)
}

fn replace_pair(text: Vec<char>, first: char, second: char) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        if text[index] == first && index + 1 < text.len() && text[index + 1] == second {
            out.push('-');
            index += 2;
        } else {
            out.push(text[index]);
            index += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(word: &str) -> String {
        hyphenate(word).replace(SHY, "|")
    }

    #[test]
    fn matches_nhyphenator_samples() {
        let cases = [
            ("hyphenation", "hyphen|a|tion"),
            ("beetroot", "beet|root"),
            ("computer", "com|puter"),
            ("algorithm", "algorithm"),
            ("something", "some|thing"),
            ("together", "tog|ether"),
            ("interesting", "inter|est|ing"),
            ("beautiful", "beau|ti|ful"),
            ("information", "infor|ma|tion"),
            ("extraordinary", "extra|ordi|nary"),
            ("playgrounds", "play|grounds"),
            ("responsibility", "respon|si|bil|ity"),
            ("misunderstanding", "misun|der|s|tand|ing"),
            ("greenhouse", "green|house"),
            ("hyphen", "hyphen"),
            ("Hello", "Hello"),
            ("COMPUTER", "COMPUTER"),
            ("playground", "play|ground"),
        ];
        for (word, expected) in cases {
            assert_eq!(shown(word), expected, "{word}");
        }
    }

    #[test]
    fn patterns_match_before_compound_splitting() {
        let word: Vec<char> = "extraordinary".chars().collect();
        let shown: String = hyphenate_liang(&word).into_iter().collect::<String>().replace(SHY, "|");
        assert_eq!(shown, "extraor|di|nary");
    }

    #[test]
    fn hyphenates_a_sentence_and_keeps_boundaries() {
        assert_eq!(shown("The computer hyphenation is interesting."), "The com|puter hyphen|a|tion is inter|est|ing.");
    }

    #[test]
    fn removes_soft_hyphens_beside_a_hard_hyphen() {
        assert_eq!(shown("self-hyphenation"), "self-hyphen|a|tion");
    }
}
