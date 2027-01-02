//! Status-bar language window: built-in tools, a pasted AI key, or no spelling/grammar check.

use craft::behavior::{Selection, SelectionChange, keyed};
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{
    Bind, BodyCx, CollectionEvent, Entry, FieldLayout, LabelKind, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _,
    SideLabel,
};
use craft::ui::display::{Icon, Text};
use craft::ui::form::FieldGroup;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::{List, ListRow};
use craft::ui::patterns::form_dialogs::FormCx;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use craft::ui::dialog::DialogId;

use super::host::{Asks, WordForm, captioned, labelled, open_form};
use crate::WordApp;

/// Opens the proofing-tools dialog.
pub(crate) fn open(app: &mut WordApp, _name: &str, _params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    Some(open_form(app, parent, ProofToolsForm::read(app)))
}

/// The proofing-tools dialog fields.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProofToolsForm {
    pub mode: String,
    pub checker: String,
    pub lang: String,
    pub detect: bool,
    pub provider: String,
    pub model: String,
    pub base_url: String,
    pub api_key: String,
    pub api_key_set: bool,
    #[serde(skip)]
    pub vabamorf_note: String,
}

impl ProofToolsForm {
    pub fn read(app: &WordApp) -> ProofToolsForm {
        let s = &app.session;
        let style = s.doc.para_at(&s.sel.focus).and_then(|p| p.props.style.as_deref());
        let here = s.doc.styles.resolve_char(style, &s.typing_props());
        let checker = if s.prefs.builtin_checker.is_empty() {
            if s.prefs.ai_grammar { "tartu" } else { "dictionary" }
        } else {
            s.prefs.builtin_checker.as_str()
        };
        let mut form = ProofToolsForm {
            mode: if s.prefs.proof_mode.is_empty() { "builtin".into() } else { s.prefs.proof_mode.clone() },
            checker: checker.into(),
            lang: here.lang.unwrap_or_else(|| "en-US".into()),
            detect: s.prefs.detect_language,
            provider: if s.prefs.llm_provider.is_empty() { "openai".into() } else { s.prefs.llm_provider.clone() },
            model: s.prefs.llm_model.clone(),
            base_url: s.prefs.llm_base_url.clone(),
            api_key: s.prefs.llm_api_key.clone(),
            api_key_set: !s.prefs.llm_api_key.trim().is_empty(),
            vabamorf_note: String::new(),
        };
        form.refresh_notes();
        form
    }

    fn refresh_notes(&mut self) {
        self.vabamorf_note = vabamorf_note();
    }
}

/// Detected language of the paragraph at the caret, for BYOK.
pub(crate) fn detected_paragraph_language(app: &WordApp) -> String {
    let Some(p) = app.session.doc.para_at(&app.session.sel.focus) else {
        return String::new();
    };
    if let Some(lang) = wordcraft_eesti_proof::llm_detected(&p.text) {
        return shown_detected_language(&lang.tag, &lang.name);
    }
    let fallback_et = crate::ribbon::caret_lang_tag(app).as_deref().is_some_and(|t| t.to_ascii_lowercase().starts_with("et"));
    let tag = wordcraft_eesti_proof::paragraph_lang(&p.text, fallback_et);
    crate::ribbon::display_name(Some(tag))
}

/// Language name in the current UI language: a known tag is translated, otherwise the model's name.
fn shown_detected_language(tag: &str, name: &str) -> String {
    if !tag.is_empty() {
        let shown = crate::ribbon::display_name(Some(tag));
        if shown != tag {
            return shown;
        }
    }
    if !name.is_empty() {
        return name.to_string();
    }
    tag.to_string()
}

/// Icon for the current proofing choice, for the dialog and the status bar.
pub(crate) fn proof_icon(app: &WordApp) -> &'static str {
    match app.session.prefs.proof_mode.as_str() {
        "off" => "proofOff",
        "byok" => provider_icon(if app.session.prefs.llm_provider.is_empty() { "openai" } else { &app.session.prefs.llm_provider }),
        _ => {
            let checker = if app.session.prefs.builtin_checker.is_empty() {
                if app.session.prefs.ai_grammar { "tartu" } else { "dictionary" }
            } else {
                app.session.prefs.builtin_checker.as_str()
            };
            match checker {
                "tartu" => "proofTartu",
                "vabamorf" => "proofVabamorf",
                _ => "proofBuiltin",
            }
        }
    }
}

/// Original mark for one BYOK provider. Custom OpenAI-compatible URLs use the AI letters.
pub(crate) fn provider_icon(id: &str) -> &'static str {
    match id {
        "openai" => "proofOpenai",
        "gemini" => "proofGemini",
        "anthropic" => "proofAnthropic",
        "xai" => "proofXai",
        "mistral" => "proofMistral",
        "deepseek" => "proofDeepseek",
        "groq" => "proofGroq",
        "openrouter" => "proofOpenrouter",
        "together" => "proofTogether",
        "azure" => "proofAzure",
        "custom" => "proofCustom",
        _ => "proofAi",
    }
}

fn choice_row(ui: &mut Ui, value: &str, text: &str, icon: &'static str) {
    Row::new().show(ui, |ui, _| {
        Icon::new(crate::icons::spec(icon)).show(ui);
        Radio::new(value.to_string()).label(Label::from(text.to_string())).show(ui);
    });
}

/// A main proofing choice: no icon, bold name. The hidden label still names the radio, and a press on the name picks it.
fn main_choice(ui: &mut Ui, cx: &mut BodyCx<'_>, value: &str, text: &str) {
    let side = SideLabel::new().layout(FieldLayout::After).kind(LabelKind::Hidden);
    cx.labelled_with(
        ui,
        value,
        Label::from(text.to_string()),
        side,
        Radio::new(value.to_string()),
        Text::new(text.to_string()).role(TypeRole::BodyStrong),
    );
}

fn vabamorf_note() -> String {
    match wordcraft_eesti_proof::vabamorf_status() {
        wordcraft_eesti_proof::VabamorfStatus::Idle | wordcraft_eesti_proof::VabamorfStatus::Loading => tl!("Loading Vabamorf spelling…").to_string(),
        wordcraft_eesti_proof::VabamorfStatus::Ready => tl!("Vabamorf spelling is ready.").to_string(),
        wordcraft_eesti_proof::VabamorfStatus::Failed(_) => {
            tl!("Vabamorf spelling is unavailable. Built-in dictionaries are used instead.").to_string()
        }
    }
}

impl WordForm for ProofToolsForm {
    fn key(&self) -> &'static str {
        "proofTools"
    }

    fn title(&self) -> Label {
        tl!("Language").to_string().into()
    }

    fn prepare(&mut self, _app: &WordApp) {
        self.refresh_notes();
    }

    fn body(&mut self, ui: &mut Ui, _cx: &mut FormCx<'_, '_>, _asks: &mut Vec<Asks>) -> bool {
        let chosen = captioned(ui, Label::from(tl!("Proofing tools").to_string()), |name, ui| {
            RadioGroup::new(name, Bind::given(self.mode.clone())).id_salt("proof-mode").show(ui, |ui, _| {
                Stack::new().show(ui, |ui, cx| {
                    main_choice(ui, cx, "builtin", tl!("Built-in language tools"));
                    if self.mode == "builtin" {
                        self.choice_settings(ui);
                    }
                    main_choice(ui, cx, "byok", tl!("Bring your own AI API key"));
                    if self.mode == "byok" {
                        self.choice_settings(ui);
                    }
                    main_choice(ui, cx, "off", tl!("Do not check spelling or grammar"));
                    if self.mode == "off" {
                        self.choice_settings(ui);
                    }
                });
            })
        });
        if let Some(mode) = chosen.and_then(|c| c.output.value().cloned()) {
            self.mode = mode;
        }
        true
    }

    fn check(&self, _app: &WordApp) -> Result<(), Label> {
        if self.mode == "byok" && self.api_key.trim().is_empty() {
            return Err(tl!("Enter an API key.").to_string().into());
        }
        if self.mode == "byok" && (self.provider == "custom" || self.provider == "azure") && self.base_url.trim().is_empty() {
            return Err(tl!("Enter the OpenAI-compatible URL.").to_string().into());
        }
        Ok(())
    }

    fn commands(&self) -> Vec<(String, Value)> {
        let mut settings = json!({
            "mode": self.mode,
            "checker": self.checker,
            "provider": self.provider,
            "model": self.model,
            "baseUrl": self.base_url,
        });
        if let Some(o) = settings.as_object_mut()
            && !self.api_key.is_empty()
        {
            o.insert("apiKey".into(), json!(self.api_key));
        }
        let mut cmds = vec![("proof.settings".to_string(), settings)];
        if self.mode == "builtin" {
            cmds.push(("review.language".to_string(), json!({"lang": self.lang, "detect": self.detect})));
        } else if self.mode == "byok" {
            cmds.push(("review.language".to_string(), json!({"detect": true})));
        }
        cmds
    }
}

impl ProofToolsForm {
    /// Settings for the selected main choice, shown under that choice.
    fn choice_settings(&mut self, ui: &mut Ui) {
        Stack::new().indent(3).fill_width().show(ui, |ui, _| match self.mode.as_str() {
            "byok" => self.byok_body(ui),
            "off" => {
                Text::new(tl!("Spelling and grammar stay unmarked.").to_string()).show(ui);
            }
            _ => self.builtin_body(ui),
        });
    }

    fn builtin_body(&mut self, ui: &mut Ui) {
        let heading = tl!("Mark selected text as:");
        let list = crate::ribbon::language_list(&self.lang);
        let at = list.iter().position(|(tag, _)| crate::ribbon::same_language(&self.lang, tag));
        let which: Vec<usize> = (0..list.len()).collect();
        let source = keyed(which.as_slice(), |i: &usize| *i);
        let selection = at.map_or_else(|| Selection::new(Vec::new(), None, None), Selection::single);
        Text::new(Label::from(heading.to_string())).show(ui);
        let shown = List::<usize>::new(Label::from(heading.to_string()))
            .select(SelectMode::Single)
            .selection(Bind::given(selection))
            .max_rows(8)
            .show_items(ui, &source, &mut |i, _| ListRow::new(Label::from(list.get(*i).map(|(_, n)| n.clone()).unwrap_or_default())));
        let picked = shown.events.into_iter().find_map(|event| match event {
            CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => keys.last().copied(),
            CollectionEvent::Selection { change: SelectionChange::Toggle(key), .. } => Some(key),
            _ => None,
        });
        if let Some((tag, _)) = picked.and_then(|i| list.get(i)) {
            self.lang = tag.clone();
        }
        Checkbox::new(Bind::bound(&mut self.detect)).label(tl!("Detect language automatically").to_string()).show(ui);
        let chosen = captioned(ui, Label::from(tl!("Spelling and grammar").to_string()), |name, ui| {
            RadioGroup::new(name, Bind::given(self.checker.clone())).id_salt("proof-checker").show(ui, |ui, _| {
                Stack::new().show(ui, |ui, _| {
                    choice_row(ui, "dictionary", tl!("Built-in spell checker"), "proofBuiltin");
                    choice_row(ui, "tartu", tl!("Tartu NLP"), "proofTartu");
                    choice_row(ui, "vabamorf", tl!("Filosoft Vabamorf"), "proofVabamorf");
                });
            })
        });
        if let Some(checker) = chosen.and_then(|c| c.output.value().cloned()) {
            self.checker = checker;
        }
        if self.checker == "vabamorf" && !self.vabamorf_note.is_empty() {
            Text::new(self.vabamorf_note.clone()).show(ui);
        }
    }

    fn byok_body(&mut self, ui: &mut Ui) {
        FieldGroup::new(Label::from(tl!("Bring your own AI API key").to_string())).show(ui, |ui, _| {
            let providers = wordcraft_eesti_proof::providers();
            let entries: Vec<Entry<String>> = providers
                .iter()
                .map(|p| Entry::new(p.id.to_string(), Label::from(crate::i18n::t(p.label).to_string())).icon(crate::icons::spec(provider_icon(p.id))))
                .collect();
            let current = self.provider.clone();
            if let Some(id) =
                labelled(ui, tl!("Provider"), |name, ui| Select::new(name, Bind::given(current.clone()), &entries).show(ui).value().cloned())
                    .flatten()
                && id != self.provider
            {
                self.provider = id;
                if let Some(p) = providers.iter().find(|p| p.id == self.provider) {
                    if self.model.is_empty() {
                        self.model = p.model.to_string();
                    }
                    if self.base_url.is_empty() {
                        self.base_url = p.base_url.to_string();
                    }
                }
            }
            labelled(ui, tl!("Model"), |name, ui| TextField::new(name, Bind::bound(&mut self.model)).limit(None).show(ui));
            if self.provider == "custom" || self.provider == "azure" || !self.base_url.is_empty() {
                labelled(ui, tl!("API URL"), |name, ui| TextField::new(name, Bind::bound(&mut self.base_url)).limit(None).show(ui));
            }
            labelled(ui, tl!("API key"), |name, ui| TextField::new(name, Bind::bound(&mut self.api_key)).masked().limit(None).show(ui));
        });
    }
}
