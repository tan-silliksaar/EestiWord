//! Paragraph language from the Estonian and English dictionaries.
//! English wins when more words belong only to the English dictionary; otherwise Estonian,
//! including when the dictionaries are unsure.

use crate::en_words;
use crate::et;

/// `et-EE` or `en-US`.
pub fn paragraph_lang(text: &str, fallback_et: bool) -> &'static str {
    let mut et_only = 0usize;
    let mut en_only = 0usize;
    let mut words = 0usize;
    for word in et::words(text) {
        if word.chars().count() < 2 {
            continue;
        }
        words += 1;
        let et = et::is_word(word);
        let en = en_words::is_word(&word.to_lowercase()) || wordcraft_proof::is_correct_in(word, wordcraft_proof::ProofLang::En);
        if et && !en {
            et_only += 1;
        }
        if en && !et {
            en_only += 1;
        }
    }
    if words == 0 {
        return if fallback_et { "et-EE" } else { "en-US" };
    }
    if en_only > et_only { "en-US" } else { "et-EE" }
}
