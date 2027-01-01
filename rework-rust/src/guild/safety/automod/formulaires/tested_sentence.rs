//! `POST /dashboard/{guild_id}/security/aegis/test`: a sentence AegisAI scores, under the
//! thresholds the page shows. Nothing is saved.
use form_shared::{
    page_form::{Sent::Words, page_form},
    settings_parts::field_text,
};

page_form!(
    /// The sentence to score.
    TestedSentence,
    "aegis_test",
    &[
        ("text", Words),
        ("reviewThreshold", Words),
        ("autoThreshold", Words)
    ],
);

impl TestedSentence {
    pub fn text(&self) -> &str {
        field_text(&self.form, "text")
    }

    /// The thresholds of the review and of the sanction.
    pub fn thresholds(&self) -> (i64, i64) {
        let threshold = |name: &str, usual| field_text(&self.form, name).parse().unwrap_or(usual);
        (
            threshold("reviewThreshold", 80),
            threshold("autoThreshold", 95),
        )
    }
}
