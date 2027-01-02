//! Bring-your-own-key proofreading: one JSON prompt, language detection included.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use wordcraft_proof::{Issue, IssueKind, ProofLang};

use crate::tools::LlmConfig;

/// The instruction sent with every paragraph. Offsets are Unicode scalar values.
pub const PROOF_PROMPT: &str = "\
Proofread the paragraph below. Detect the language of the paragraph.

Return only a JSON object with this shape and no markdown:
{
  \"language\": \"<BCP 47 language tag>\",
  \"languageName\": \"<language name in the interface language>\",
  \"issues\": [
    {
      \"start\": <character offset>,
      \"end\": <character offset>,
      \"kind\": \"spelling\" or \"grammar\",
      \"message\": \"<short explanation>\",
      \"suggestion\": \"<replacement text>\"
    }
  ]
}

Character offsets count Unicode scalar values in the paragraph, start inclusive and end exclusive.
If there are no issues, return an empty issues array.
Keep each suggestion the same language as the original span.
";

/// One detected language for a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedLang {
    pub tag: String,
    pub name: String,
}

static CACHE: OnceLock<Mutex<HashMap<String, Cached>>> = OnceLock::new();
static LANGS: OnceLock<Mutex<HashMap<String, DetectedLang>>> = OnceLock::new();
static ENABLED: OnceLock<Mutex<bool>> = OnceLock::new();
static PENDING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
static UI_LANG: OnceLock<Mutex<(String, String)>> = OnceLock::new();
static GENERATION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Default)]
struct Cached {
    issues: Vec<Issue>,
}

fn cache() -> &'static Mutex<HashMap<String, Cached>> {
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn langs() -> &'static Mutex<HashMap<String, DetectedLang>> {
    LANGS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn enabled_flag() -> &'static Mutex<bool> {
    ENABLED.get_or_init(|| Mutex::new(false))
}

fn pending_set() -> &'static Mutex<HashSet<String>> {
    PENDING.get_or_init(|| Mutex::new(HashSet::new()))
}

fn ui_lang() -> &'static Mutex<(String, String)> {
    UI_LANG.get_or_init(|| Mutex::new(("en".into(), "English".into())))
}

/// The interface language the model should name detected languages in.
pub fn set_ui_language(code: &str, name: &str) {
    let code = if code.trim().is_empty() { "en" } else { code.trim() };
    let name = if name.trim().is_empty() { "English" } else { name.trim() };
    let Ok(mut g) = ui_lang().lock() else {
        return;
    };
    if g.0 == code && g.1 == name {
        return;
    }
    *g = (code.to_string(), name.to_string());
    if let Ok(mut c) = cache().lock() {
        c.clear();
    }
    if let Ok(mut l) = langs().lock() {
        l.clear();
    }
    bump();
}

fn ui_language() -> (String, String) {
    ui_lang().lock().map(|g| g.clone()).unwrap_or_else(|_| ("en".into(), "English".into()))
}

fn bump() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

pub fn set_enabled(on: bool) {
    if let Ok(mut g) = enabled_flag().lock()
        && *g != on
    {
        *g = on;
        if let Ok(mut c) = cache().lock() {
            c.clear();
        }
        if let Ok(mut l) = langs().lock() {
            l.clear();
        }
        bump();
    }
}

pub fn enabled() -> bool {
    enabled_flag().lock().map(|g| *g).unwrap_or(false)
}

pub fn cached(text: &str) -> Vec<Issue> {
    cache().lock().ok().and_then(|c| c.get(text).map(|v| v.issues.clone())).unwrap_or_default()
}

pub fn detected(text: &str) -> Option<DetectedLang> {
    langs().lock().ok().and_then(|l| l.get(text).cloned())
}

pub fn store(text: String, issues: Vec<Issue>, lang: Option<DetectedLang>) {
    if let Ok(mut c) = cache().lock() {
        c.insert(text.clone(), Cached { issues });
    }
    if let Some(lang) = lang
        && let Ok(mut l) = langs().lock()
    {
        l.insert(text.clone(), lang);
    }
    if let Ok(mut p) = pending_set().lock() {
        p.remove(&text);
    }
    bump();
    crate::remember_async(&text);
}

pub fn needs_check(text: &str) -> bool {
    enabled() && !text.trim().is_empty() && cache().lock().map(|c| !c.contains_key(text)).unwrap_or(false)
}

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

pub fn take_pending() -> Vec<String> {
    pending_set().lock().map(|mut p| p.drain().collect()).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn start_worker() {
    static WORKER: OnceLock<()> = OnceLock::new();
    WORKER.get_or_init(|| {
        let _ = std::thread::Builder::new().name("eesti-llm".into()).spawn(|| {
            loop {
                let batch = take_pending();
                if batch.is_empty() {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
                let cfg = crate::tools::llm();
                for text in batch {
                    match check_blocking(&text, &cfg) {
                        Ok((issues, lang)) => store(text, issues, lang),
                        Err(_) => store(text, Vec::new(), None),
                    }
                }
            }
        });
    });
}

/// Builds the full prompt for one paragraph.
pub fn prompt_for(paragraph: &str) -> String {
    let (code, name) = ui_language();
    format!("{PROOF_PROMPT}\nWrite languageName in {name} ({code}).\nParagraph:\n\"\"\"\n{paragraph}\n\"\"\"\n")
}

/// Parses a model reply into issues and the detected language.
pub fn parse_response(original: &str, body: &str) -> (Vec<Issue>, Option<DetectedLang>) {
    let json = extract_json(body);
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return (Vec::new(), None);
    };
    let lang = detected_from(&value);
    let proof_lang = lang.as_ref().map(|l| ProofLang::from_tag(Some(&l.tag))).unwrap_or(ProofLang::En);
    let Some(items) = value.get("issues").and_then(|v| v.as_array()) else {
        return (Vec::new(), lang);
    };
    let mut out = Vec::new();
    for item in items {
        let start_ch = item.get("start").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let end_ch = item.get("end").and_then(|v| v.as_u64()).unwrap_or(start_ch as u64) as usize;
        let Some(start) = char_to_byte(original, start_ch) else { continue };
        let Some(end) = char_to_byte(original, end_ch) else { continue };
        if start >= end || end > original.len() {
            continue;
        }
        let suggestion = item.get("suggestion").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let message = item
            .get("message")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| if suggestion.is_empty() { "Proofreading suggestion".into() } else { format!("Suggestion: {suggestion}") });
        let kind = match item.get("kind").and_then(|v| v.as_str()) {
            Some("spelling") => IssueKind::Spelling,
            _ => IssueKind::Grammar,
        };
        let suggestions = if suggestion.is_empty() { Vec::new() } else { vec![suggestion] };
        out.push(Issue { start, end, kind, message, suggestions, lang: proof_lang });
    }
    (out, lang)
}

fn detected_from(value: &serde_json::Value) -> Option<DetectedLang> {
    let tag = value.get("language").and_then(|v| v.as_str()).unwrap_or("").trim();
    let name = value.get("languageName").and_then(|v| v.as_str()).unwrap_or("").trim();
    if tag.is_empty() && name.is_empty() {
        return None;
    }
    Some(DetectedLang {
        tag: if tag.is_empty() { name.to_string() } else { tag.to_string() },
        name: if name.is_empty() { tag.to_string() } else { name.to_string() },
    })
}

fn extract_json(body: &str) -> &str {
    let trimmed = body.trim();
    if let Some(start) = trimmed.find('{')
        && let Some(end) = trimmed.rfind('}')
        && end >= start
    {
        return &trimmed[start..=end];
    }
    trimmed
}

fn char_to_byte(text: &str, chars: usize) -> Option<usize> {
    if chars == 0 {
        return Some(0);
    }
    text.char_indices().nth(chars).map(|(i, _)| i).or_else(|| (chars == text.chars().count()).then_some(text.len()))
}

/// Provider id, default model, and OpenAI-compatible base URL when there is one.
pub fn providers() -> &'static [Provider] {
    PROVIDERS
}

#[derive(Clone, Copy, Debug)]
pub struct Provider {
    pub id: &'static str,
    pub label: &'static str,
    pub model: &'static str,
    pub base_url: &'static str,
    pub kind: ProviderKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderKind {
    OpenAiCompat,
    Gemini,
    Anthropic,
    Custom,
}

const PROVIDERS: &[Provider] = &[
    Provider { id: "openai", label: "OpenAI", model: "gpt-4.1", base_url: "https://api.openai.com/v1", kind: ProviderKind::OpenAiCompat },
    Provider {
        id: "gemini",
        label: "Google Gemini",
        model: "gemini-2.5-flash",
        base_url: "https://generativelanguage.googleapis.com/v1beta",
        kind: ProviderKind::Gemini,
    },
    Provider {
        id: "anthropic",
        label: "Anthropic",
        model: "claude-sonnet-4-5",
        base_url: "https://api.anthropic.com/v1",
        kind: ProviderKind::Anthropic,
    },
    Provider { id: "xai", label: "xAI", model: "grok-3", base_url: "https://api.x.ai/v1", kind: ProviderKind::OpenAiCompat },
    Provider {
        id: "mistral",
        label: "Mistral",
        model: "mistral-large-latest",
        base_url: "https://api.mistral.ai/v1",
        kind: ProviderKind::OpenAiCompat,
    },
    Provider { id: "deepseek", label: "DeepSeek", model: "deepseek-chat", base_url: "https://api.deepseek.com", kind: ProviderKind::OpenAiCompat },
    Provider {
        id: "groq",
        label: "Groq",
        model: "llama-3.3-70b-versatile",
        base_url: "https://api.groq.com/openai/v1",
        kind: ProviderKind::OpenAiCompat,
    },
    Provider {
        id: "openrouter",
        label: "OpenRouter",
        model: "openai/gpt-4.1",
        base_url: "https://openrouter.ai/api/v1",
        kind: ProviderKind::OpenAiCompat,
    },
    Provider {
        id: "together",
        label: "Together AI",
        model: "meta-llama/Meta-Llama-3.1-70B-Instruct-Turbo",
        base_url: "https://api.together.xyz/v1",
        kind: ProviderKind::OpenAiCompat,
    },
    Provider { id: "azure", label: "Azure OpenAI", model: "gpt-4.1", base_url: "", kind: ProviderKind::OpenAiCompat },
    Provider { id: "custom", label: "Custom OpenAI-compatible URL", model: "", base_url: "", kind: ProviderKind::Custom },
];

pub fn provider(id: &str) -> Provider {
    PROVIDERS.iter().copied().find(|p| p.id == id).unwrap_or(PROVIDERS[PROVIDERS.len() - 1])
}

fn resolved(cfg: &LlmConfig) -> (Provider, String, String) {
    let p = provider(&cfg.provider);
    let model = if cfg.model.trim().is_empty() { p.model.to_string() } else { cfg.model.trim().to_string() };
    let base = if cfg.base_url.trim().is_empty() { p.base_url.to_string() } else { cfg.base_url.trim().trim_end_matches('/').to_string() };
    (p, model, base)
}

fn openai_body(model: &str, prompt: &str) -> String {
    serde_json::json!({
        "model": model,
        "temperature": 0,
        "response_format": {"type": "json_object"},
        "messages": [
            {"role": "system", "content": "You are a proofreader. Reply with JSON only."},
            {"role": "user", "content": prompt}
        ]
    })
    .to_string()
}

fn gemini_body(prompt: &str) -> String {
    serde_json::json!({
        "contents": [{"role": "user", "parts": [{"text": prompt}]}],
        "generationConfig": {"temperature": 0, "responseMimeType": "application/json"}
    })
    .to_string()
}

fn anthropic_body(model: &str, prompt: &str) -> String {
    serde_json::json!({
        "model": model,
        "max_tokens": 2048,
        "temperature": 0,
        "messages": [{"role": "user", "content": prompt}]
    })
    .to_string()
}

fn openai_text(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.pointer("/choices/0/message/content").and_then(|c| c.as_str()).map(str::to_string))
        .unwrap_or_else(|| body.to_string())
}

fn gemini_text(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.pointer("/candidates/0/content/parts/0/text").and_then(|c| c.as_str()).map(str::to_string))
        .unwrap_or_else(|| body.to_string())
}

fn anthropic_text(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.pointer("/content/0/text").and_then(|c| c.as_str()).map(str::to_string))
        .unwrap_or_else(|| body.to_string())
}

/// Checks one paragraph with the configured provider. Native only.
#[cfg(not(target_arch = "wasm32"))]
pub fn check_blocking(text: &str, cfg: &LlmConfig) -> Result<(Vec<Issue>, Option<DetectedLang>), String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok((Vec::new(), None));
    }
    if cfg.api_key.trim().is_empty() {
        return Err("missing API key".into());
    }
    let prompt = prompt_for(trimmed);
    let (provider, model, base) = resolved(cfg);
    let (url, body, headers) = request_parts(provider, &model, &base, &cfg.api_key, &prompt)?;
    let mut req = ureq::post(&url).header("Content-Type", "application/json").header("Accept", "application/json");
    for (k, v) in headers {
        req = req.header(k, v);
    }
    let response = req.send(&body).map_err(|e| e.to_string())?;
    let text_body = response.into_body().read_to_string().map_err(|e| e.to_string())?;
    let reply = match provider.kind {
        ProviderKind::Gemini => gemini_text(&text_body),
        ProviderKind::Anthropic => anthropic_text(&text_body),
        _ => openai_text(&text_body),
    };
    let (mut issues, lang) = parse_response(trimmed, &reply);
    let lead = text.len() - text.trim_start().len();
    if lead > 0 {
        for issue in &mut issues {
            issue.start += lead;
            issue.end += lead;
        }
    }
    Ok((issues, lang))
}

/// Checks one paragraph with the configured provider in the browser.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub async fn check_async(text: &str, cfg: &LlmConfig) -> Result<(Vec<Issue>, Option<DetectedLang>), String> {
    use wasm_bindgen::JsCast as _;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request, RequestInit, RequestMode, Response};

    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok((Vec::new(), None));
    }
    if cfg.api_key.trim().is_empty() {
        return Err("missing API key".into());
    }
    let prompt = prompt_for(trimmed);
    let (provider, model, base) = resolved(cfg);
    let (url, body, headers) = request_parts(provider, &model, &base, &cfg.api_key, &prompt)?;
    let opts = RequestInit::new();
    opts.set_method("POST");
    opts.set_mode(RequestMode::Cors);
    opts.set_body(&wasm_bindgen::JsValue::from_str(&body));
    let request = Request::new_with_str_and_init(&url, &opts).map_err(|e| format!("{e:?}"))?;
    request.headers().set("Content-Type", "application/json").map_err(|e| format!("{e:?}"))?;
    request.headers().set("Accept", "application/json").map_err(|e| format!("{e:?}"))?;
    for (k, v) in headers {
        request.headers().set(k, &v).map_err(|e| format!("{e:?}"))?;
    }
    let window = web_sys::window().ok_or_else(|| "no window".to_string())?;
    let resp = JsFuture::from(window.fetch_with_request(&request)).await.map_err(|e| format!("{e:?}"))?;
    let resp: Response = resp.dyn_into().map_err(|e| format!("{e:?}"))?;
    if !resp.ok() {
        return Err(format!("AI API {}", resp.status()));
    }
    let text_body = JsFuture::from(resp.text().map_err(|e| format!("{e:?}"))?).await.map_err(|e| format!("{e:?}"))?;
    let body = text_body.as_string().unwrap_or_default();
    let reply = match provider.kind {
        ProviderKind::Gemini => gemini_text(&body),
        ProviderKind::Anthropic => anthropic_text(&body),
        _ => openai_text(&body),
    };
    let (mut issues, lang) = parse_response(trimmed, &reply);
    let lead = text.len() - text.trim_start().len();
    if lead > 0 {
        for issue in &mut issues {
            issue.start += lead;
            issue.end += lead;
        }
    }
    Ok((issues, lang))
}

fn request_parts(
    provider: Provider,
    model: &str,
    base: &str,
    api_key: &str,
    prompt: &str,
) -> Result<(String, String, Vec<(&'static str, String)>), String> {
    match provider.kind {
        ProviderKind::Gemini => {
            if base.is_empty() {
                return Err("missing Gemini URL".into());
            }
            let url = format!("{base}/models/{model}:generateContent");
            Ok((url, gemini_body(prompt), vec![("x-goog-api-key", api_key.to_string())]))
        }
        ProviderKind::Anthropic => {
            let url = format!("{}/messages", if base.is_empty() { "https://api.anthropic.com/v1" } else { base });
            Ok((
                url,
                anthropic_body(model, prompt),
                vec![
                    ("x-api-key", api_key.to_string()),
                    ("anthropic-version", "2023-06-01".into()),
                    ("anthropic-dangerous-direct-browser-access", "true".into()),
                ],
            ))
        }
        ProviderKind::OpenAiCompat | ProviderKind::Custom => {
            if base.is_empty() {
                return Err("enter the OpenAI-compatible URL".into());
            }
            if model.is_empty() {
                return Err("enter the model name".into());
            }
            let url = format!("{base}/chat/completions");
            Ok((url, openai_body(model, prompt), vec![("Authorization", format!("Bearer {api_key}"))]))
        }
    }
}
