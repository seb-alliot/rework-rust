//! The one way to have a model write, for every module: `Access::open` checks the plan, the
//! key the module uses and its limits, then `text` or `json` asks. What fails is said in
//! the language of the page that asks.
mod access;
mod hourly_limit;
mod models;

use runique::{
    prelude::{serde_json::Value, *},
    serde::de::DeserializeOwned,
    translation::Lang,
};

pub use access::Access;
use base_web::response::Failure;
use models::Unanswered;

/// What a model is asked.
pub struct Question {
    /// What it has to do.
    pub system: String,
    /// What it works on.
    pub text: String,
    /// How long Anthropic may answer. The other providers get no limit: its name changes
    /// from one model to the next.
    pub most_tokens: u32,
}

/// The language a page asks in: `en`, or French for anything else.
pub fn language_asked(sent: &Value) -> Lang {
    let is_english = sent.get("locale").and_then(Value::as_str) == Some("en");
    Lang::from(if is_english { "en" } else { "fr" })
}

/// `text` without the marks `<name>` and `</name>`, in any case: they hold what the model
/// is given to read, and what is read may not close them. Each is taken out as soon as it
/// closes, so that one written inside another (`<rap<rapport>port>`) can't come back.
pub fn without_marks(text: &str, name: &str) -> String {
    let marks = [format!("<{name}>"), format!("</{name}>")];
    let mut kept = String::with_capacity(text.len());
    for letter in text.chars() {
        kept.push(letter);
        if letter != '>' {
            continue;
        }
        let closed = marks.iter().find(|mark| {
            let start = kept.len().checked_sub(mark.len());
            start
                .is_some_and(|start| kept.as_bytes()[start..].eq_ignore_ascii_case(mark.as_bytes()))
        });
        if let Some(mark) = closed {
            kept.truncate(kept.len() - mark.len());
        }
    }
    kept
}

/// What the model answers.
pub async fn text(access: &Access, question: &Question, lang: Lang) -> Result<String, Failure> {
    let answer = models::text(access, question).await;
    answer.map_err(|why| said(why, lang))
}

/// The same, as a `T` whose JSON schema is `schema`.
pub async fn json<T: DeserializeOwned>(
    access: &Access,
    question: &Question,
    schema: &Value,
    lang: Lang,
) -> Result<T, Failure> {
    let answer = models::json(access, question, schema).await;
    answer.map_err(|why| said(why, lang))
}

fn refused(lang: Lang, why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &lang.get(why))
}

fn said(why: Unanswered, lang: Lang) -> Failure {
    let key = match why {
        Unanswered::KeyRefused => "bot.tkai_err_key_invalid",
        Unanswered::Busy => "bot.tkai_err_busy",
        Unanswered::Declined => "bot.ai_err_refused",
        Unanswered::Cut => "bot.ai_err_truncated",
        Unanswered::NotAccepted(why) => {
            tracing::warn!(%why, "demande d'IA refusée par le fournisseur");
            "bot.ai_err_model"
        }
        Unanswered::Failed(why) => {
            tracing::warn!(%why, "demande d'IA en échec");
            "bot.ai_err_failed"
        }
    };
    refused(lang, key)
}
