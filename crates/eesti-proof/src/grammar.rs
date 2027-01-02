//! Optional TartuNLP grammar check for Estonian: https://api.tartunlp.ai/grammar/

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use wordcraft_proof::{Issue, IssueKind, ProofLang};

/// TartuNLP grammar endpoint used by Korrektor.
pub const GRAMMAR_URL: &str = "https://api.tartunlp.ai/grammar/";

static CACHE: OnceLock<Mutex<HashMap<String, Vec<Issue>>>> = OnceLock::new();
static ENABLED: OnceLock<Mutex<bool>> = OnceLock::new();
static PENDING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
static GENERATION: AtomicU64 = AtomicU64::new(1);

fn cache() -> &'static Mutex<HashMap<String, Vec<Issue>>> {
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn enabled_flag() -> &'static Mutex<bool> {
    ENABLED.get_or_init(|| Mutex::new(false))
}

fn pending_set() -> &'static Mutex<HashSet<String>> {
    PENDING.get_or_init(|| Mutex::new(HashSet::new()))
}

fn bump() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// Layout cache key: changes when TartuNLP results arrive or the switch flips.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Turns the external Estonian grammar service on or off.
pub fn set_enabled(on: bool) {
    if let Ok(mut g) = enabled_flag().lock()
        && *g != on
    {
        *g = on;
        bump();
    }
}

/// Whether the external Estonian grammar service is on.
pub fn enabled() -> bool {
    enabled_flag().lock().map(|g| *g).unwrap_or(false)
}

/// Cached TartuNLP issues for `text`, if a check has finished.
pub fn cached(text: &str) -> Vec<Issue> {
    cache().lock().ok().and_then(|c| c.get(text).cloned()).unwrap_or_default()
}

/// Records issues for `text` and returns whether the cache changed.
pub fn store(text: String, issues: Vec<Issue>) {
    if let Ok(mut c) = cache().lock() {
        c.insert(text.clone(), issues);
    }
    if let Ok(mut p) = pending_set().lock() {
        p.remove(&text);
    }
    bump();
    crate::remember_async(&text);
}

/// Whether `text` still needs a TartuNLP check.
pub fn needs_check(text: &str) -> bool {
    enabled() && !text.trim().is_empty() && cache().lock().map(|c| !c.contains_key(text)).unwrap_or(false)
}

/// Queues `text` for a TartuNLP check when the switch is on and the cache has no answer yet.
pub fn queue(text: &str) {
    if !needs_check(text) {
        return;
    }
    if let Ok(mut p) = pending_set().lock() {
        p.insert(text.to_string());
    }
    #[cfg(not(target_arch = "wasm32"))]
    start_worker();
}

/// Paragraphs waiting for a TartuNLP check.
pub fn pending() -> Vec<String> {
    pending_set().lock().map(|p| p.iter().cloned().collect()).unwrap_or_default()
}

/// Takes the queued paragraphs so a host can check them.
pub fn take_pending() -> Vec<String> {
    pending_set().lock().map(|mut p| p.drain().collect()).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn start_worker() {
    static WORKER: OnceLock<()> = OnceLock::new();
    WORKER.get_or_init(|| {
        let _ = std::thread::Builder::new().name("eesti-grammar".into()).spawn(|| {
            loop {
                let batch = take_pending();
                if batch.is_empty() {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
                for text in batch {
                    let issues = check_blocking(&text).unwrap_or_default();
                    store(text, issues);
                }
            }
        });
    });
}

/// Parses a TartuNLP JSON body into grammar issues. Spans in the API are character offsets
/// into the trimmed paragraph.
pub fn parse_response(original: &str, body: &str) -> Vec<Issue> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let trimmed = original.trim();
    let lead = original.len() - original.trim_start().len();
    let Some(items) = value.get("corrections").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let lang = ProofLang::from_tag(Some("et-EE"));
    let mut out = Vec::new();
    for item in items {
        let Some(span) = item.get("span") else { continue };
        let value = span.get("value").and_then(|v| v.as_str()).unwrap_or("");
        if value.trim().is_empty() || value.starts_with("Jehoova") {
            continue;
        }
        let start_ch = span.get("start").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let end_ch = span.get("end").and_then(|v| v.as_u64()).unwrap_or(start_ch as u64 + value.chars().count() as u64) as usize;
        let Some(start) = char_to_byte(trimmed, start_ch).map(|b| b + lead) else { continue };
        let Some(end) = char_to_byte(trimmed, end_ch).map(|b| b + lead) else { continue };
        if start >= end || end > original.len() {
            continue;
        }
        let mut suggestions = Vec::new();
        if let Some(reps) = item.get("replacements").and_then(|v| v.as_array()) {
            for rep in reps {
                if let Some(s) = rep.as_str() {
                    suggestions.push(s.to_string());
                } else if let Some(s) = rep.get("value").and_then(|v| v.as_str()) {
                    suggestions.push(s.to_string());
                } else if rep.get("value").is_some_and(|v| v.is_null()) {
                    suggestions.push(String::new());
                }
            }
        }
        if suggestions.iter().any(|s| s.starts_with("Jehoova")) {
            continue;
        }
        let message = if suggestions.iter().any(|s| !s.is_empty()) {
            format!("Soovitus: {}", suggestions.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · "))
        } else {
            "Soovitus: eemalda".into()
        };
        out.push(Issue { start, end, kind: IssueKind::Grammar, message, suggestions, lang });
    }
    out
}

fn char_to_byte(text: &str, chars: usize) -> Option<usize> {
    if chars == 0 {
        return Some(0);
    }
    text.char_indices().nth(chars).map(|(i, _)| i).or_else(|| (chars == text.chars().count()).then_some(text.len()))
}

/// Checks one paragraph with TartuNLP. Native only; the web build uses [`check_async`].
#[cfg(not(target_arch = "wasm32"))]
pub fn check_blocking(text: &str) -> Result<Vec<Issue>, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let body = serde_json::json!({"language": "et", "text": trimmed}).to_string();
    let response = ureq::post(GRAMMAR_URL)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(&body)
        .map_err(|e| e.to_string())?;
    let text_body = response.into_body().read_to_string().map_err(|e| e.to_string())?;
    Ok(parse_response(text, &text_body))
}

/// Checks one paragraph with TartuNLP in the browser.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub async fn check_async(text: &str) -> Result<Vec<Issue>, String> {
    use wasm_bindgen::JsCast as _;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let body = serde_json::json!({"language": "et", "text": trimmed}).to_string();
    let opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));
    let request = Request::new_with_str_and_init(GRAMMAR_URL, &opts).map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").map_err(|e| format!("{e:?}"))?;
    request.headers().set("Accept", "application/json").map_err(|e| format!("{e:?}"))?;
    let window = web_sys::window().ok_or_else(|| "no window".to_string())?;
    let resp = JsFuture::from(window.fetch_with_request(&request)).await.map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp.dyn_into().map_err(|e| format!("{e:?}"))?;
    if !resp.ok() {
        return Err(format!("grammar API {}", resp.status()));
    }
    let text_body = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?).await.map_err(|e| format!("{e:?}"))?;
    let body = text_body.as_string().unwrap_or_default();
    Ok(parse_response(text, &body))
}
