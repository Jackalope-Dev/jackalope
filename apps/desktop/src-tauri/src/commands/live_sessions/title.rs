//! Renaming a conversation, from the terminal's `/rename`.

use super::*;

impl LiveSessions {
    /// Gives conversation `id` a new title, under the same bounds a new
    /// conversation's title has.
    pub(in crate::commands) fn rename(&self, id: &str, title: &str) -> Result<(), String> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 160 || title.chars().any(char::is_control) {
            return Err("Use a conversation title up to 160 characters.".into());
        }
        self.update(|ledger| {
            let session = Self::session(ledger, id)?;
            session.title = title.to_string();
            session.updated_at = Utc::now().to_rfc3339();
            Ok(())
        })
    }
}
