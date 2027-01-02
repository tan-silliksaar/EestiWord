//! Paragraph proofing and hyphenation results, keyed by checksum and engine.
//!
//! Unchanged paragraphs reuse the stored result. A document save writes the store
//! into a custom XML part; opening the document loads it again. Results for other
//! engines stay, so switching Tartu NLP to Vabamorf and back does not rerun the
//! first engine.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use wordcraft_proof::{Issue, IssueKind, ProofLang};

use crate::llm::DetectedLang;
use crate::tools::{BuiltinChecker, ProofMode};

/// Engine name stored with hyphenation results. Hyphenation always uses the built-in lists.
pub const HYPHEN_ENGINE: &str = "hyphen";

static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
static PENDING: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Store {
    entries: Vec<Entry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    checksum: String,
    engine: String,
    text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    issues: Vec<StoredIssue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<StoredLang>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    hyphen: BTreeMap<String, Vec<usize>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredIssue {
    start: usize,
    end: usize,
    kind: String,
    message: String,
    suggestions: Vec<String>,
    lang: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredLang {
    tag: String,
    name: String,
}

fn store() -> &'static Mutex<Store> {
    STORE.get_or_init(|| Mutex::new(Store::default()))
}

fn pending() -> &'static Mutex<HashMap<String, String>> {
    PENDING.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Remembers which paragraph checksum an in-flight Tartu or AI check belongs to.
/// Proof text can differ from the paragraph text the checksum is taken from.
pub fn note_pending(proof_text: &str, checksum: &str) {
    if let Ok(mut pending) = pending().lock() {
        pending.insert(proof_text.to_string(), checksum.to_string());
    }
}

/// SHA-256 hex of the paragraph text. The same paragraph keeps the same key after a reopen.
pub fn paragraph_checksum(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    hasher.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The proofing engine now in use, or `None` when checking is off.
pub fn current_proof_engine() -> Option<String> {
    match crate::tools::mode() {
        ProofMode::Off => None,
        ProofMode::Byok => {
            let provider = crate::tools::llm().provider;
            let provider = if provider.trim().is_empty() { "custom".into() } else { provider };
            Some(format!("byok:{provider}"))
        }
        ProofMode::Builtin => Some(crate::tools::checker().as_str().to_string()),
    }
}

fn find<'a>(store: &'a Store, checksum: &str, engine: &str) -> Option<&'a Entry> {
    store.entries.iter().find(|e| e.checksum == checksum && e.engine == engine)
}

fn upsert(store: &mut Store, entry: Entry) {
    if let Some(existing) = store.entries.iter_mut().find(|e| e.checksum == entry.checksum && e.engine == entry.engine) {
        *existing = entry;
    } else {
        store.entries.push(entry);
    }
}

fn issue_from_stored(issue: &StoredIssue) -> Issue {
    Issue {
        start: issue.start,
        end: issue.end,
        kind: if issue.kind == "grammar" { IssueKind::Grammar } else { IssueKind::Spelling },
        message: issue.message.clone(),
        suggestions: issue.suggestions.clone(),
        lang: ProofLang::from_tag(Some(&issue.lang)),
    }
}

fn stored_from_issue(issue: &Issue) -> StoredIssue {
    StoredIssue {
        start: issue.start,
        end: issue.end,
        kind: match issue.kind {
            IssueKind::Grammar => "grammar".into(),
            IssueKind::Spelling => "spelling".into(),
        },
        message: issue.message.clone(),
        suggestions: issue.suggestions.clone(),
        lang: if crate::is_estonian(issue.lang) { "et-EE".into() } else { "en-US".into() },
    }
}

/// Cached proofing issues for this paragraph and engine, if a finished check was stored.
pub fn proof_hit(checksum: &str, engine: &str) -> Option<Vec<Issue>> {
    let store = store().lock().ok()?;
    let entry = find(&store, checksum, engine)?;
    Some(entry.issues.iter().map(issue_from_stored).collect())
}

/// Cached BYOK language for this paragraph, if the check stored one.
pub fn language_hit(checksum: &str, engine: &str) -> Option<DetectedLang> {
    let store = store().lock().ok()?;
    let lang = find(&store, checksum, engine)?.language.as_ref()?;
    Some(DetectedLang { tag: lang.tag.clone(), name: lang.name.clone() })
}

/// Records a finished proofing result. Incomplete Tartu or AI checks are not stored here.
pub fn store_proof(checksum: String, engine: String, text: String, issues: Vec<Issue>, language: Option<DetectedLang>) {
    let Ok(mut store) = store().lock() else { return };
    let hyphen = find(&store, &checksum, HYPHEN_ENGINE).map(|e| e.hyphen.clone()).unwrap_or_default();
    upsert(
        &mut store,
        Entry {
            checksum,
            engine,
            text,
            issues: issues.iter().map(stored_from_issue).collect(),
            language: language.map(|l| StoredLang { tag: l.tag, name: l.name }),
            hyphen,
        },
    );
}

/// Cached hyphenation points for `word` in this paragraph, if the paragraph was hyphenated before.
pub fn hyphen_hit(checksum: &str, word: &str) -> Option<Vec<usize>> {
    let store = store().lock().ok()?;
    find(&store, checksum, HYPHEN_ENGINE)?.hyphen.get(word).cloned()
}

/// Records hyphenation points for one word of a paragraph.
pub fn store_hyphen_word(checksum: &str, text: &str, word: &str, points: Vec<usize>) {
    let Ok(mut store) = store().lock() else { return };
    if let Some(entry) = store.entries.iter_mut().find(|e| e.checksum == checksum && e.engine == HYPHEN_ENGINE) {
        entry.hyphen.insert(word.to_string(), points);
        if entry.text.is_empty() {
            entry.text = text.to_string();
        }
        return;
    }
    let mut hyphen = BTreeMap::new();
    hyphen.insert(word.to_string(), points);
    store.entries.push(Entry {
        checksum: checksum.to_string(),
        engine: HYPHEN_ENGINE.into(),
        text: text.to_string(),
        issues: Vec::new(),
        language: None,
        hyphen,
    });
}

/// Drops entries whose paragraph checksum is gone. Other engines for a remaining paragraph stay.
pub fn prune_to_checksums(live: &HashSet<String>) {
    let Ok(mut store) = store().lock() else { return };
    store.entries.retain(|e| live.contains(&e.checksum));
}

/// Drops the given paragraph checksums. Other documents' entries stay.
pub fn drop_checksums(gone: &HashSet<String>) {
    if gone.is_empty() {
        return;
    }
    let Ok(mut store) = store().lock() else { return };
    store.entries.retain(|e| !gone.contains(&e.checksum));
}

/// JSON of the current store, for the custom XML part.
pub fn to_json() -> String {
    store().lock().ok().and_then(|s| serde_json::to_string(&*s).ok()).unwrap_or_else(|| "{\"entries\":[]}".into())
}

/// JSON of the entries whose paragraph is still in the document being saved.
pub fn to_json_for_checksums(live: &HashSet<String>) -> String {
    let Ok(store) = store().lock() else {
        return "{\"entries\":[]}".into();
    };
    let filtered = Store { entries: store.entries.iter().filter(|e| live.contains(&e.checksum)).cloned().collect() };
    serde_json::to_string(&filtered).unwrap_or_else(|_| "{\"entries\":[]}".into())
}

/// Loads a store from JSON and refills the Tartu and AI in-memory caches.
pub fn load_json(json: &str) {
    let Ok(loaded) = serde_json::from_str::<Store>(json) else { return };
    if let Ok(mut store) = store().lock() {
        for entry in loaded.entries {
            if entry.engine == "tartu" {
                let grammar: Vec<Issue> = entry.issues.iter().filter(|i| i.kind == "grammar").map(issue_from_stored).collect();
                crate::grammar::store(entry.text.clone(), grammar);
            }
            if entry.engine.starts_with("byok:") {
                let issues: Vec<Issue> = entry.issues.iter().map(issue_from_stored).collect();
                let lang = entry.language.as_ref().map(|l| DetectedLang { tag: l.tag.clone(), name: l.name.clone() });
                crate::llm::store(entry.text.clone(), issues, lang);
            }
            upsert(&mut store, entry);
        }
    }
}

/// Clears the in-memory store. Tests use this so one case cannot leak into the next.
pub fn clear() {
    if let Ok(mut store) = store().lock() {
        store.entries.clear();
    }
    if let Ok(mut pending) = pending().lock() {
        pending.clear();
    }
}

/// Whether the store has any entry for `checksum`.
pub fn has_checksum(checksum: &str) -> bool {
    store().lock().map(|s| s.entries.iter().any(|e| e.checksum == checksum)).unwrap_or(false)
}

/// Engines stored for `checksum`.
pub fn engines_for(checksum: &str) -> Vec<String> {
    store().lock().map(|s| s.entries.iter().filter(|e| e.checksum == checksum).map(|e| e.engine.clone()).collect()).unwrap_or_default()
}

/// Hyphenation points for `word`, reusing a stored paragraph result when the checksum matches.
pub fn hyphen_points_for_paragraph(checksum: &str, text: &str, word: &str, lim: &wordcraft_proof::hyphen::Limits, lang: ProofLang) -> Vec<usize> {
    if let Some(points) = hyphen_hit(checksum, word) {
        return points;
    }
    let points = crate::hyphen_points_in(word, lim, lang);
    store_hyphen_word(checksum, text, word, points.clone());
    points
}

/// Proofing issues for a paragraph, reusing a stored result for the current engine.
pub fn cached_or_check(
    checksum: &str,
    text: &str,
    spans: &[(std::ops::Range<usize>, ProofLang)],
    opts: &wordcraft_proof::Options,
    grammar: bool,
    list_item: bool,
) -> Vec<Issue> {
    let Some(engine) = current_proof_engine() else {
        return Vec::new();
    };
    if engine == BuiltinChecker::Vabamorf.as_str() && !crate::vabamorf::ready() {
        return crate::check_text_with(text, spans, opts, grammar, list_item);
    }
    if let Some(mut issues) = proof_hit(checksum, &engine) {
        if !grammar {
            issues.retain(|i| i.kind == IssueKind::Spelling);
        }
        if engine.starts_with("byok:")
            && let Some(lang) = language_hit(checksum, &engine)
        {
            crate::llm::store(text.to_string(), issues.clone(), Some(lang));
        }
        return issues;
    }
    if engine == "tartu" && crate::grammar::needs_check(text) {
        note_pending(text, checksum);
        return crate::check_text_with(text, spans, opts, grammar, list_item);
    }
    if engine.starts_with("byok:") && crate::llm::needs_check(text) {
        note_pending(text, checksum);
        let issues = crate::check_text_with(text, spans, opts, grammar, list_item);
        if crate::llm::needs_check(text) {
            return issues;
        }
    }
    let issues = crate::check_text_with(text, spans, opts, grammar, list_item);
    let language = if engine.starts_with("byok:") { crate::llm::detected(text) } else { None };
    let complete = match engine.as_str() {
        "tartu" => !crate::grammar::needs_check(text),
        e if e.starts_with("byok:") => !crate::llm::needs_check(text),
        _ => true,
    };
    if complete {
        store_proof(checksum.to_string(), engine, text.to_string(), issues.clone(), language);
    }
    issues
}

/// After an async Tartu or AI check finishes, copy the result into the paragraph store.
pub fn remember_async(text: &str) {
    let Some(engine) = current_proof_engine() else { return };
    let checksum = pending_checksum(text).or_else(|| existing_checksum_for_text(text)).unwrap_or_else(|| paragraph_checksum(text));
    if engine.starts_with("byok:") && !crate::llm::needs_check(text) {
        let issues = crate::llm::cached(text);
        store_proof(checksum, engine, text.to_string(), issues, crate::llm::detected(text));
        return;
    }
    if engine == "tartu" && !crate::grammar::needs_check(text) {
        // Layout stores the combined spelling and grammar result on the next pass.
        // Keep the checksum mapping so that pass can find this paragraph.
        note_pending(text, &checksum);
    }
}

fn pending_checksum(text: &str) -> Option<String> {
    pending().lock().ok()?.get(text).cloned()
}

fn existing_checksum_for_text(text: &str) -> Option<String> {
    let store = store().lock().ok()?;
    store.entries.iter().find(|e| e.text == text).map(|e| e.checksum.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{BuiltinChecker, LlmConfig, ProofMode, apply};

    fn reset() {
        clear();
        apply(ProofMode::Builtin, BuiltinChecker::Dictionary, LlmConfig::default());
    }

    #[test]
    fn unchanged_paragraph_reuses_the_stored_engine_result() {
        reset();
        let text = "Tere xyzzyqwert maailm";
        let sum = paragraph_checksum(text);
        store_proof(sum.clone(), "dictionary".into(), text.into(), Vec::new(), None);
        let spans = [(0..text.len(), ProofLang::En)];
        let issues = cached_or_check(&sum, text, &spans, &Default::default(), true, false);
        assert!(issues.is_empty(), "the stored empty result is reused");
        reset();
    }

    #[test]
    fn switching_engines_keeps_the_earlier_result() {
        reset();
        let text = "Sama lõik";
        let sum = paragraph_checksum(text);
        store_proof(sum.clone(), "tartu".into(), text.into(), Vec::new(), None);
        store_proof(sum.clone(), "vabamorf".into(), text.into(), Vec::new(), None);
        let mut live = HashSet::new();
        live.insert(sum.clone());
        prune_to_checksums(&live);
        let mut engines = engines_for(&sum);
        engines.sort();
        assert_eq!(engines, vec!["tartu".to_string(), "vabamorf".to_string()]);
        reset();
    }

    #[test]
    fn prune_drops_paragraphs_that_are_gone() {
        reset();
        store_proof(paragraph_checksum("vana"), "dictionary".into(), "vana".into(), Vec::new(), None);
        store_proof(paragraph_checksum("uus"), "dictionary".into(), "uus".into(), Vec::new(), None);
        let mut live = HashSet::new();
        live.insert(paragraph_checksum("uus"));
        prune_to_checksums(&live);
        assert!(!has_checksum(&paragraph_checksum("vana")));
        assert!(has_checksum(&paragraph_checksum("uus")));
        reset();
    }

    #[test]
    fn json_round_trip_keeps_checksum_and_engine() {
        reset();
        let text = "Taastatav";
        let sum = paragraph_checksum(text);
        store_proof(sum.clone(), "dictionary".into(), text.into(), Vec::new(), None);
        let json = to_json();
        clear();
        load_json(&json);
        assert!(proof_hit(&sum, "dictionary").is_some());
        reset();
    }
}
