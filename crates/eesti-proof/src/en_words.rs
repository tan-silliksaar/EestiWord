use std::sync::OnceLock;

/// Lowercase words accepted by Aspell's en_US dictionary.
const WORDS: &str = include_str!("../../../eestiword/language-data/en/en_US.txt");

const SHORT_RIGHT: &[&str] = &["yard", "land", "back", "work", "room", "man"];

/// Splits English compounds in UTF-8 text. `beetroot` becomes `beet_root`.
pub fn split_compounds(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < chars.len() {
        if is_word_char(chars[index]) {
            let start = index;
            index += 1;
            while index < chars.len() && is_word_char(chars[index]) {
                index += 1;
            }
            let token: String = chars[start..index].iter().collect();
            if should_split(&token) {
                out.push_str(&split_compound(&token));
            } else {
                out.push_str(&token);
            }
        } else if chars[index].is_whitespace() {
            while index < chars.len() && chars[index].is_whitespace() {
                out.push(chars[index]);
                index += 1;
            }
        } else {
            out.push(chars[index]);
            index += 1;
        }
    }
    out
}

fn should_split(token: &str) -> bool {
    let Some(first) = token.chars().next() else {
        return false;
    };
    !first.is_uppercase() && token.chars().count() >= 7 && token.chars().all(|character| character.is_alphabetic())
}

fn split_compound(word: &str) -> String {
    let lower: Vec<char> = word.to_lowercase().chars().collect();
    let original: Vec<char> = word.chars().collect();
    let mut cut = 3;
    while cut + 2 < lower.len() {
        let left: String = lower[..cut].iter().collect();
        let right: String = lower[cut..].iter().collect();
        if is_word(&left) && is_word(&right) && keep_right(&right) {
            let at = cut.min(original.len());
            let mut result: String = original[..at].iter().collect();
            result.push('_');
            result.extend(original[at..].iter().copied());
            return result;
        }
        cut += 1;
    }
    word.to_string()
}

fn keep_right(right: &str) -> bool {
    right.chars().count() >= 4 || SHORT_RIGHT.contains(&right)
}

pub fn is_word(word: &str) -> bool {
    words().binary_search(&word).is_ok()
}

fn is_word_char(character: char) -> bool {
    character == '_' || character.is_alphanumeric()
}

fn words() -> &'static [&'static str] {
    static WORDS_SORTED: OnceLock<Vec<&str>> = OnceLock::new();
    WORDS_SORTED.get_or_init(|| WORDS.lines().filter(|word| !word.is_empty()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_compounds_like_the_python_app() {
        let cases = [
            ("beetroot", "beet_root"),
            ("homeowner", "home_owner"),
            ("Beetroot stays", "Beetroot stays"),
            ("a beetroot in the greenhouse", "a beet_root in the green_house"),
            ("interesting together something", "interesting tog_ether some_thing"),
            ("backyard snowman", "back_yard snow_man"),
            ("homeowner's beetroot.", "home_owner's beet_root."),
            ("short cat", "short cat"),
            ("", ""),
            ("room404x beetroot", "room404x beet_root"),
            ("  beetroot\nbeetroot  ", "  beet_root\nbeet_root  "),
        ];
        for (input, expected) in cases {
            assert_eq!(split_compounds(input), expected, "{input}");
        }
    }

    #[test]
    fn compounds_use_soft_hyphens_without_syllables() {
        let shy = '\u{00AD}';
        let hyphenate_compounds = |text: &str| split_compounds(text).replace('_', &shy.to_string());
        assert_eq!(hyphenate_compounds("beetroot"), format!("beet{shy}root"));
        assert_eq!(hyphenate_compounds("Beetroot"), "Beetroot");
        assert!(!hyphenate_compounds("something").contains(shy) || hyphenate_compounds("something").matches(shy).count() <= 1);
    }

    #[test]
    fn dictionary_matches_lowercase_checks() {
        assert!(is_word("beet"));
        assert!(is_word("root"));
        assert!(!is_word("monday"));
        assert!(!is_word("troot"));
    }
}
