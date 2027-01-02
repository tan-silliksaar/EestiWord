//! EestiWord proofing overlay: Estonian dictionaries, Keeleabi hyphenation, paragraph
//! language detection, and optional TartuNLP grammar.

mod cache;
mod detect;
mod en_hyphen;
mod en_words;
mod et;
mod grammar;
mod llm;
mod tools;
mod vabamorf;

use wordcraft_proof::hyphen::Limits;
use wordcraft_proof::{Issue, IssueKind, Options, ProofLang};

pub use cache::{
    cached_or_check, clear as clear_proof_cache, current_proof_engine, drop_checksums, engines_for, has_checksum, hyphen_points_for_paragraph,
    load_json as load_proof_cache, paragraph_checksum, prune_to_checksums, remember_async, to_json as proof_cache_json,
    to_json_for_checksums as proof_cache_json_for,
};
pub use detect::paragraph_lang;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub use grammar::check_async;
#[cfg(not(target_arch = "wasm32"))]
pub use grammar::check_blocking;
pub use grammar::{
    cached as grammar_cached, enabled as grammar_enabled, generation as grammar_generation, needs_check, parse_response, pending as grammar_pending,
    set_enabled as set_grammar_enabled, store as store_grammar, take_pending as take_grammar_pending,
};
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub use llm::check_async as llm_check_async;
pub use llm::{
    DetectedLang, PROOF_PROMPT, Provider, detected as llm_detected, enabled as llm_enabled, parse_response as parse_llm_response, prompt_for,
    providers, set_ui_language as set_llm_ui_language, store as store_llm, take_pending as take_llm_pending,
};
pub use tools::{
    BuiltinChecker, LlmConfig, ProofMode, apply as apply_proof_tools, apply_prefs as apply_proof_prefs, generation as proof_generation,
    llm as llm_config,
};
pub use vabamorf::{
    LoadStatus as VabamorfStatus, WASM_PATH as VABAMORF_WASM_PATH, WASM_URL as VABAMORF_WASM_URL, load_async as vabamorf_load_async,
    mark_unavailable as vabamorf_mark_unavailable, needs_load as vabamorf_needs_load, ready as vabamorf_ready, status as vabamorf_status,
    wanted as vabamorf_wanted,
};

/// Whether `lang` is Estonian.
pub fn is_estonian(lang: ProofLang) -> bool {
    lang.pack_locale().is_some_and(|l| l.primary() == "et")
}

/// Detect Estonian vs English for a paragraph and rewrite Estonian/English runs.
pub fn detect_runs(text: &str, spans: &mut [(std::ops::Range<usize>, ProofLang)], fallback_et: bool) {
    let tag = paragraph_lang(text, fallback_et);
    let detected = ProofLang::from_tag(Some(tag));
    for (_, lang) in spans.iter_mut() {
        if lang.is_english() || is_estonian(*lang) {
            *lang = detected;
        }
    }
}

/// Spelling and grammar for the chosen proofing tools. Hyphenation stays on [`hyphen_points_in`].
pub fn check_text_with(text: &str, spans: &[(std::ops::Range<usize>, ProofLang)], opts: &Options, grammar: bool, list_item: bool) -> Vec<Issue> {
    let mut spans = spans.to_vec();
    let fallback_et = spans.iter().any(|(_, lang)| is_estonian(*lang));
    detect_runs(text, &mut spans, fallback_et);
    match tools::mode() {
        ProofMode::Off => return Vec::new(),
        ProofMode::Byok => {
            llm::queue(text);
            let mut issues = llm::cached(text);
            if !grammar {
                issues.retain(|i| i.kind == IssueKind::Spelling);
            }
            issues.sort_by_key(|i| (i.start, i.end));
            return issues;
        }
        ProofMode::Builtin => {}
    }
    let mut issues = wordcraft_proof::check_text_with(text, &spans, opts, grammar, list_item);
    issues.extend(estonian_spelling(text, &spans, opts));
    if grammar && grammar_enabled() && spans.iter().any(|(_, lang)| is_estonian(*lang)) {
        grammar::queue(text);
        issues.extend(grammar_cached(text));
    }
    issues.sort_by_key(|i| (i.start, i.end));
    issues
}

fn estonian_word_ok(word: &str, opts: &Options) -> bool {
    if tools::checker() == BuiltinChecker::Vabamorf
        && let Some(ok) = vabamorf::check_word(word)
    {
        return ok;
    }
    et::is_word(word) || wordcraft_proof::is_correct_with(word, opts)
}

fn estonian_suggestions(word: &str) -> Vec<String> {
    if tools::checker() == BuiltinChecker::Vabamorf { vabamorf::suggest_word(word).unwrap_or_default() } else { Vec::new() }
}

fn estonian_spelling(text: &str, spans: &[(std::ops::Range<usize>, ProofLang)], opts: &Options) -> Vec<Issue> {
    let lang_at = |i: usize| -> ProofLang { spans.iter().find(|(r, _)| r.start <= i && i < r.end).map(|s| s.1).unwrap_or(ProofLang::En) };
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        let word_char = c.is_alphabetic() || c == '-' || c == '\'';
        match (start, word_char) {
            (None, true) => start = Some(i),
            (Some(a), false) => {
                if is_estonian(lang_at(a))
                    && let Some(word) = text.get(a..i)
                    && !estonian_word_ok(word, opts)
                    && word.chars().any(char::is_alphabetic)
                    && word.chars().count() > 1
                    && !word.chars().any(|ch| ch.is_ascii_digit())
                {
                    out.push(Issue {
                        start: a,
                        end: i,
                        kind: IssueKind::Spelling,
                        message: "Tundmatu sõna".into(),
                        suggestions: estonian_suggestions(word),
                        lang: lang_at(a),
                    });
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Hyphenation points: Estonian from the EKI syllable list, English from Keeleabi plus
/// WordCraft's own patterns, otherwise WordCraft's own patterns.
pub fn hyphen_points_in(word: &str, lim: &Limits, lang: ProofLang) -> Vec<usize> {
    if is_estonian(lang) {
        return apply_limits(word, &et::hyphen_points(word), lim);
    }
    let mut pts = wordcraft_proof::hyphen::hyphen_points_in(word, lim, lang);
    if lang.is_english() {
        let marked = en_hyphen::hyphenate(word);
        pts.extend(apply_limits(word, &points_from_shy(word, &marked), lim));
        pts.sort_unstable();
        pts.dedup();
    }
    pts
}

fn points_from_shy(word: &str, marked: &str) -> Vec<usize> {
    let mut pts = Vec::new();
    let mut chars = 0usize;
    let mut src = word.chars();
    for c in marked.chars() {
        if c == '\u{00AD}' {
            pts.push(chars);
        } else {
            chars += 1;
            let _ = src.next();
        }
    }
    pts
}

fn apply_limits(word: &str, pts: &[usize], lim: &Limits) -> Vec<usize> {
    let n = word.chars().count();
    if n < lim.min_word {
        return Vec::new();
    }
    let min_before = lim.after_first.max(1);
    let min_after = lim.before_last.max(1);
    pts.iter().copied().filter(|&p| p >= min_before && n.saturating_sub(p) >= min_after).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estonian_dictionary_and_hyphenation() {
        assert!(et::is_word("käsiraamat"));
        assert!(et::is_word("stuudio"));
        assert!(et::is_word("tööriistu"));
        assert!(et::is_word("rutiinid"));
        assert!(et::is_word("glasuurikeemiat"));
        assert!(et::is_word("natüürmordi"));
        assert!(et::is_word("veekeetja"));
        assert!(!et::is_word("xyzzyqwert"));
        assert!(!et::is_word("käsiraamt"));
        let pts = et::hyphen_points("käsiraamat");
        assert!(!pts.is_empty(), "käsiraamat hyphenates");
        assert!(pts.iter().all(|&p| p > 0 && p < "käsiraamat".chars().count()));
    }

    #[test]
    fn detects_english_only_when_clear_otherwise_estonian() {
        assert_eq!(paragraph_lang("Hello world, this is a long English sentence about saving files.", true), "en-US");
        assert_eq!(paragraph_lang("Kuidas väike tegutsev kogukond jagab ruumi.", true), "et-EE");
        assert_eq!(paragraph_lang("xyzzy qzxqv", true), "et-EE");
        assert_eq!(paragraph_lang("xyzzy qzxqv", false), "et-EE");
    }

    #[test]
    fn english_compounds_hyphenate() {
        let pts = hyphen_points_in("beetroot", &Limits::default(), ProofLang::En);
        assert!(!pts.is_empty() || en_hyphen::hyphenate("greenhouse").contains('\u{00AD}'));
    }

    #[test]
    fn tartunlp_json_becomes_grammar_issues() {
        let body = r#"{"corrections":[{"span":{"start":0,"end":4,"value":"Tere"},"replacements":[{"value":"Tervist"}]}]}"#;
        let issues = parse_response("Tere maailm", body);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, IssueKind::Grammar);
        assert_eq!(&"Tere maailm"[issues[0].start..issues[0].end], "Tere");
    }

    #[test]
    fn llm_prompt_asks_for_json_and_language() {
        assert!(PROOF_PROMPT.contains("Detect the language"));
        assert!(PROOF_PROMPT.contains("\"language\""));
        assert!(PROOF_PROMPT.contains("\"languageName\""));
        assert!(PROOF_PROMPT.contains("\"issues\""));
        let prompt = prompt_for("Tere maailm");
        assert!(prompt.contains("Tere maailm"));
        set_llm_ui_language("et", "Eesti");
        let prompt = prompt_for("Tere maailm");
        assert!(prompt.contains("Eesti"));
        assert!(prompt.contains("(et)"));
        set_llm_ui_language("en", "English");
    }

    #[test]
    fn llm_json_becomes_issues_and_detected_language() {
        let body = r#"{"language":"et-EE","languageName":"Estonian","issues":[{"start":0,"end":4,"kind":"spelling","message":"Unknown word","suggestion":"Tere"}]}"#;
        let (issues, lang) = parse_llm_response("Tere maailm", body);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].kind, IssueKind::Spelling);
        assert_eq!(&"Tere maailm"[issues[0].start..issues[0].end], "Tere");
        let lang = lang.expect("language");
        assert_eq!(lang.tag, "et-EE");
        assert_eq!(lang.name, "Estonian");
    }

    #[test]
    fn proof_mode_off_returns_no_issues() {
        apply_proof_tools(ProofMode::Off, BuiltinChecker::Dictionary, LlmConfig::default());
        let text = "xyzzyqwert hello";
        let spans = [(0..text.len(), ProofLang::En)];
        let issues = check_text_with(text, &spans, &Options::default(), true, false);
        assert!(issues.is_empty());
        apply_proof_tools(ProofMode::Builtin, BuiltinChecker::Dictionary, LlmConfig::default());
    }

    #[test]
    fn vabamorf_urls_are_the_published_module() {
        assert_eq!(VABAMORF_WASM_URL, "https://app.eestiword.ee/vabamorf/vabamorf-2.wasm");
        assert_eq!(VABAMORF_WASM_PATH, "/vabamorf/vabamorf-2.wasm");
    }
}
