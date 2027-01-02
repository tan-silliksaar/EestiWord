//! Browser autosave and crash restore decisions.
//!
//! Autosave writes the open document to IndexedDB. Turning it off lasts for this
//! session only. Restore is asked when the app opens with no file, or when the
//! opened file is the one that was being edited. An installed app that opens a
//! different file skips the question.

/// Whether a stored draft should be offered after a crash or reload.
pub fn should_ask_restore(opened_path: Option<&str>, stored_path: Option<&str>, stored_name: Option<&str>, installed: bool) -> bool {
    let Some(stored) = stored_path.filter(|p| !p.is_empty()).or(stored_name.filter(|n| !n.is_empty())) else {
        return false;
    };
    match opened_path.filter(|p| !p.is_empty()) {
        None => true,
        Some(opened) if opened == stored || stored_name.is_some_and(|n| n == opened) => true,
        Some(_) if installed => false,
        Some(_) => true,
    }
}

/// Whether IndexedDB data should be cleared after the user saved or chose not to save.
pub fn should_clear_draft(saved: bool, discarded: bool) -> bool {
    saved || discarded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_when_the_app_opens_with_no_file() {
        assert!(should_ask_restore(None, Some("report.docx"), Some("report.docx"), false));
        assert!(should_ask_restore(None, Some("report.docx"), Some("report.docx"), true));
    }

    #[test]
    fn asks_when_the_opened_file_is_the_one_from_last_time() {
        assert!(should_ask_restore(Some("report.docx"), Some("report.docx"), Some("report.docx"), true));
    }

    #[test]
    fn installed_app_opening_a_different_file_does_not_ask() {
        assert!(!should_ask_restore(Some("other.docx"), Some("report.docx"), Some("report.docx"), true));
    }

    #[test]
    fn browser_tab_still_asks_because_there_is_one_document() {
        assert!(should_ask_restore(Some("other.docx"), Some("report.docx"), Some("report.docx"), false));
    }

    #[test]
    fn save_or_discard_clears_the_draft() {
        assert!(should_clear_draft(true, false));
        assert!(should_clear_draft(false, true));
        assert!(!should_clear_draft(false, false));
    }
}
