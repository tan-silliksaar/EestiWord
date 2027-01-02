//! EestiWord proofing and hyphenation results in a custom XML part.
//!
//! Word leaves unknown custom XML stores in the package. The part uses the
//! `urn:eestiword:proof` namespace so it is not mistaken for a user's data.

use std::collections::HashSet;

use craft_docx::DocxError;
use wordcraft_doc::Document;

/// The part this crate writes and reads back.
pub(crate) const PART: &str = "customxml/eestiwordproof.xml";
const ROOT: &str = "eestiwordProof";
const NS: &str = "urn:eestiword:proof";
const KIND: &str = "eestiword-proof-v1";

/// Checksums of every paragraph still in the document.
fn live_checksums(doc: &Document) -> HashSet<String> {
    let mut live = HashSet::new();
    for story in doc.counted_stories() {
        for path in doc.para_paths(story) {
            if let Some(p) = doc.para(story, &path) {
                live.insert(wordcraft_eesti_proof::paragraph_checksum(&p.text));
            }
        }
    }
    live
}

fn write_xml(json: &str) -> Vec<u8> {
    let esc = craft_xml::esc(json);
    format!(r#"<?xml version="1.0" encoding="UTF-8"?><{ROOT} xmlns="{NS}" kind="{KIND}"><cache>{esc}</cache></{ROOT}>"#).into_bytes()
}

fn read_json(bytes: &[u8]) -> Option<String> {
    let root = craft_xml::parse(bytes).ok()?;
    if root.local() != ROOT || root.attr("kind") != Some(KIND) {
        return None;
    }
    root.child_text("cache").map(|t| t.into_owned())
}

/// Loads the store from the document's custom XML part, if it is ours.
pub(crate) fn load_from_document(doc: &mut Document) {
    let key = doc.passthrough.keys().find(|k| k.eq_ignore_ascii_case(PART)).cloned();
    let Some(key) = key else { return };
    if let Some(bytes) = doc.passthrough.get(&key)
        && let Some(json) = read_json(bytes)
    {
        wordcraft_eesti_proof::load_proof_cache(&json);
    }
}

fn stored_checksums(doc: &Document) -> HashSet<String> {
    let Some(bytes) = doc.passthrough.get(PART).or_else(|| doc.passthrough.iter().find(|(k, _)| k.eq_ignore_ascii_case(PART)).map(|(_, v)| v)) else {
        return HashSet::new();
    };
    let Some(json) = read_json(bytes) else { return HashSet::new() };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&json) else { return HashSet::new() };
    value
        .get("entries")
        .and_then(|e| e.as_array())
        .map(|entries| entries.iter().filter_map(|e| e.get("checksum").and_then(|c| c.as_str()).map(str::to_string)).collect())
        .unwrap_or_default()
}

/// Drops vanished paragraphs of this document and writes the remaining store for the next save.
/// Results for other engines of a remaining paragraph stay. Other open documents keep their entries.
pub(crate) fn store_into_document(doc: &mut Document) -> Result<(), DocxError> {
    let live = live_checksums(doc);
    let mut gone = stored_checksums(doc);
    gone.retain(|sum| !live.contains(sum));
    wordcraft_eesti_proof::drop_checksums(&gone);
    let json = wordcraft_eesti_proof::proof_cache_json_for(&live);
    if json == "{\"entries\":[]}" {
        doc.passthrough.retain(|k, _| !k.eq_ignore_ascii_case(PART));
        return Ok(());
    }
    doc.passthrough.insert(PART.into(), std::sync::Arc::new(write_xml(&json)));
    Ok(())
}

/// After conversion to the shared model, attach the custom XML relationship.
pub(crate) fn attach_store(document: &mut craft_wordmodel::Document, doc: &Document) {
    if let Some(bytes) = doc.passthrough.get(PART) {
        crate::model_bridge::keep_store(document, PART, bytes.as_ref().clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_cache_round_trips_through_docx() {
        wordcraft_eesti_proof::clear_proof_cache();
        let text = "Salvestatav lõik";
        let sum = wordcraft_eesti_proof::paragraph_checksum(text);
        wordcraft_eesti_proof::load_proof_cache(&format!(
            r#"{{"entries":[{{"checksum":"{sum}","engine":"dictionary","text":"{text}","issues":[]}}]}}"#
        ));
        let doc = Document::from_text(text);
        let bytes = crate::write(&doc).expect("write");
        wordcraft_eesti_proof::clear_proof_cache();
        let back = crate::read(&bytes).expect("read");
        assert!(wordcraft_eesti_proof::has_checksum(&sum));
        assert!(back.passthrough.keys().any(|k| k.eq_ignore_ascii_case(PART)) || wordcraft_eesti_proof::has_checksum(&sum));
        wordcraft_eesti_proof::clear_proof_cache();
    }

    #[test]
    fn saving_drops_checksums_of_deleted_paragraphs_and_keeps_other_engines() {
        wordcraft_eesti_proof::clear_proof_cache();
        let kept = "Alles jääv lõik";
        let gone = "Kustutatud lõik";
        wordcraft_eesti_proof::load_proof_cache(&format!(
            r#"{{"entries":[
                {{"checksum":"{}","engine":"tartu","text":"{kept}","issues":[]}},
                {{"checksum":"{}","engine":"vabamorf","text":"{kept}","issues":[]}},
                {{"checksum":"{}","engine":"dictionary","text":"{gone}","issues":[]}}
            ]}}"#,
            wordcraft_eesti_proof::paragraph_checksum(kept),
            wordcraft_eesti_proof::paragraph_checksum(kept),
            wordcraft_eesti_proof::paragraph_checksum(gone),
        ));
        let doc = Document::from_text(kept);
        let _ = crate::write(&doc).expect("write");
        let sum = wordcraft_eesti_proof::paragraph_checksum(kept);
        let mut engines = wordcraft_eesti_proof::engines_for(&sum);
        engines.sort();
        assert_eq!(engines, vec!["tartu".to_string(), "vabamorf".to_string()]);
        assert!(!wordcraft_eesti_proof::has_checksum(&wordcraft_eesti_proof::paragraph_checksum(gone)));
        wordcraft_eesti_proof::clear_proof_cache();
    }
}
