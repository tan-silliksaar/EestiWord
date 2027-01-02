//! Status-bar proofing tools: built-in checkers, a pasted AI key, or no spelling/grammar check.

use serde_json::{Value, json};

use crate::{CmdError, CmdResult, CommandSpec, Session, p};

/// Register the proofing-tools command.
pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("proof.settings", "Proofing Tools", "Status Bar › Language", proof_settings)
            .params(
                r#"{"mode"?: "builtin"|"byok"|"off", "checker"?: "dictionary"|"tartu"|"vabamorf", "provider"?: string, "model"?: string, "baseUrl"?: string, "apiKey"?: string} — with any setting it changes the saved proofing tools; without, it returns them. The API key is never returned (`apiKeySet` says whether one is saved)."#,
            )
            .pure(),
    ]
}

fn proof_settings(s: &mut Session, v: &Value) -> CmdResult {
    let setting = ["mode", "checker", "provider", "model", "baseUrl", "apiKey"].iter().any(|k| v.get(*k).is_some_and(|x| !x.is_null()));
    if setting {
        if let Some(mode) = p::str(v, "mode") {
            if wordcraft_eesti_proof::ProofMode::parse(mode).is_none() {
                return Err(CmdError::Params("`mode` is builtin, byok, or off".into()));
            }
            s.prefs.proof_mode = mode.to_string();
        }
        if let Some(checker) = p::str(v, "checker") {
            if wordcraft_eesti_proof::BuiltinChecker::parse(checker).is_none() {
                return Err(CmdError::Params("`checker` is dictionary, tartu, or vabamorf".into()));
            }
            s.prefs.builtin_checker = checker.to_string();
            s.prefs.ai_grammar = checker == "tartu";
        }
        if let Some(provider) = p::str(v, "provider") {
            s.prefs.llm_provider = provider.to_string();
        }
        if let Some(model) = p::str(v, "model") {
            s.prefs.llm_model = model.to_string();
        }
        if let Some(url) = p::str(v, "baseUrl") {
            s.prefs.llm_base_url = url.to_string();
        }
        if let Some(key) = p::str(v, "apiKey") {
            s.prefs.llm_api_key = key.to_string();
        }
        if s.prefs.proof_mode == "builtin" {
            let checker = if s.prefs.builtin_checker.is_empty() {
                if s.prefs.ai_grammar { "tartu" } else { "dictionary" }
            } else {
                s.prefs.builtin_checker.as_str()
            };
            s.prefs.ai_grammar = checker == "tartu";
        } else {
            s.prefs.ai_grammar = false;
        }
        s.relayout();
    }
    Ok(current(s))
}

/// Saved proofing tools, without the API key.
pub fn current(s: &Session) -> Value {
    let checker =
        if s.prefs.builtin_checker.is_empty() { if s.prefs.ai_grammar { "tartu" } else { "dictionary" } } else { s.prefs.builtin_checker.as_str() };
    let vabamorf = match wordcraft_eesti_proof::vabamorf_status() {
        wordcraft_eesti_proof::VabamorfStatus::Idle => json!({"status": "idle"}),
        wordcraft_eesti_proof::VabamorfStatus::Loading => json!({"status": "loading"}),
        wordcraft_eesti_proof::VabamorfStatus::Ready => json!({"status": "ready"}),
        wordcraft_eesti_proof::VabamorfStatus::Failed(reason) => json!({"status": "failed", "reason": reason}),
    };
    json!({
        "mode": s.prefs.proof_mode,
        "checker": checker,
        "provider": s.prefs.llm_provider,
        "model": s.prefs.llm_model,
        "baseUrl": s.prefs.llm_base_url,
        "apiKeySet": !s.prefs.llm_api_key.trim().is_empty(),
        "vabamorf": vabamorf,
        "hyphenation": "builtin",
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::Document;

    use crate::Session;

    #[test]
    fn proof_settings_hides_the_api_key() {
        let mut s = Session::new(Document::new());
        let out = s.run("proof.settings", &json!({"mode": "byok", "provider": "openai", "apiKey": "secret-key"})).unwrap();
        assert_eq!(out["mode"], "byok");
        assert_eq!(out["apiKeySet"], true);
        assert!(out.get("apiKey").is_none());
        assert_eq!(s.prefs.llm_api_key, "secret-key");
        let read = s.run("proof.settings", &json!({})).unwrap();
        assert!(read.get("apiKey").is_none());
        assert_eq!(read["apiKeySet"], true);
    }

    #[test]
    fn proof_settings_off_is_saved() {
        let mut s = Session::new(Document::new());
        let out = s.run("proof.settings", &json!({"mode": "off"})).unwrap();
        assert_eq!(out["mode"], "off");
        assert_eq!(s.prefs.proof_mode, "off");
    }
}
