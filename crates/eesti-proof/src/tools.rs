//! Proofing tools chosen in the status-bar language window.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// Built-in dictionaries, a pasted AI key, or no spelling/grammar check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProofMode {
    #[default]
    Builtin,
    Byok,
    Off,
}

impl ProofMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "builtin" => Some(Self::Builtin),
            "byok" => Some(Self::Byok),
            "off" => Some(Self::Off),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::Byok => "byok",
            Self::Off => "off",
        }
    }
}

/// Which built-in checker runs when [`ProofMode::Builtin`] is selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BuiltinChecker {
    #[default]
    Dictionary,
    Tartu,
    Vabamorf,
}

impl BuiltinChecker {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "dictionary" => Some(Self::Dictionary),
            "tartu" => Some(Self::Tartu),
            "vabamorf" => Some(Self::Vabamorf),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dictionary => "dictionary",
            Self::Tartu => "tartu",
            Self::Vabamorf => "vabamorf",
        }
    }
}

/// Settings for a user-supplied AI key. The key stays in this process and in saved preferences.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LlmConfig {
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub api_key: String,
}

#[derive(Clone, Debug, Default)]
struct Tools {
    mode: ProofMode,
    checker: BuiltinChecker,
    llm: LlmConfig,
}

static TOOLS: OnceLock<Mutex<Tools>> = OnceLock::new();
static GENERATION: AtomicU64 = AtomicU64::new(1);

fn tools() -> &'static Mutex<Tools> {
    TOOLS.get_or_init(|| Mutex::new(Tools::default()))
}

fn bump() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// Layout cache key: changes when the proofing tools change or async results arrive.
pub fn generation() -> u64 {
    GENERATION
        .load(Ordering::Relaxed)
        .wrapping_add(crate::grammar::generation())
        .wrapping_add(crate::llm::generation())
        .wrapping_add(crate::vabamorf::generation())
}

/// Applies saved preference strings. An empty checker with TartuNLP on keeps the old Options switch.
pub fn apply_prefs(mode: &str, checker: &str, ai_grammar: bool, provider: &str, model: &str, base_url: &str, api_key: &str) {
    let mode = ProofMode::parse(mode).unwrap_or_default();
    let checker = BuiltinChecker::parse(checker).unwrap_or(if ai_grammar { BuiltinChecker::Tartu } else { BuiltinChecker::Dictionary });
    apply(
        mode,
        checker,
        LlmConfig { provider: provider.to_string(), model: model.to_string(), base_url: base_url.to_string(), api_key: api_key.to_string() },
    );
}

pub fn mode() -> ProofMode {
    tools().lock().map(|t| t.mode).unwrap_or_default()
}

pub fn checker() -> BuiltinChecker {
    tools().lock().map(|t| t.checker).unwrap_or_default()
}

pub fn llm() -> LlmConfig {
    tools().lock().map(|t| t.llm.clone()).unwrap_or_default()
}

/// Applies the saved proofing tools. Hyphenation is unchanged: it stays on the built-in lists.
pub fn apply(mode: ProofMode, checker: BuiltinChecker, llm: LlmConfig) {
    let tartu = mode == ProofMode::Builtin && checker == BuiltinChecker::Tartu;
    crate::grammar::set_enabled(tartu);
    crate::llm::set_enabled(mode == ProofMode::Byok && !llm.api_key.trim().is_empty());
    crate::vabamorf::set_wanted(mode == ProofMode::Builtin && checker == BuiltinChecker::Vabamorf);
    if let Ok(mut t) = tools().lock() {
        let next = Tools { mode, checker, llm };
        if t.mode != next.mode || t.checker != next.checker || t.llm != next.llm {
            *t = next;
            bump();
        }
    }
}
