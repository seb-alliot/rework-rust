//! What `/admin/content` changes.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, banned_words};
use administration_frame::{
    visit::Visit,
    writes::{Written, answer_of_route, done_by, drawn_again, same_in_address},
};
use administration_moderation::banned_words as words;
use base_web::request::JsonBody;
use dashboard_frame::economy::page_writes::sent_form_values;
use form_shared::settings_parts::field_text;
use forms_administration::{GlobalWord, ImportedWords};
use tools::{
    forms::htmx_forms::{accepted, refused, with_failure_message},
    writing::translated_texts::{text, text_with},
};

/// `POST /admin/content/words/{word_id}`: sent a moment after the last change. The list
/// stays as it is: another word may be under edit.
pub async fn edit(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<GlobalWord>(&request, GlobalWord::NAME).await?;
        let body = json!({
            "word": field_text(form.forms(), "word"),
            "category": field_text(form.forms(), "category"),
            "enabled": form.cleaned::<bool>("enabled"),
        });
        let word = same_in_address(&request, "word_id")?;
        let route = words::edit(visit.engine(), visit.admin(), word, JsonBody(body));
        answer_of_route(route).await?;
        Ok(text("acnt_global_word_updated"))
    }
    .await;
    match written {
        Ok(said) => with_failure_message(StatusCode::NO_CONTENT.into_response(), &said),
        Err(failure) => refused(&request, failure, PATH).await,
    }
}

/// `POST /admin/content/words/{word_id}/remove`
pub async fn remove(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let word = same_in_address(&request, "word_id")?;
        let route = words::remove(visit.engine(), visit.admin(), word);
        done_by(&request, route).await?;
        Ok(String::new())
    }
    .await;
    again(visit, &request, written).await
}

/// `POST /admin/content/cleanup`
pub async fn clean_up(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let route = words::clean_up(visit.engine(), visit.admin());
        let answer = done_by(&request, route).await?;
        let counts = [
            ("kept", count_in(&answer, "cleanedCount")),
            ("removed", count_in(&answer, "duplicateCount")),
        ];
        Ok(counted("acnt_cleanup_done", &counts))
    }
    .await;
    again(visit, &request, written).await
}

/// `POST /admin/content/words`
pub async fn import(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let body = sent_form_values::<ImportedWords>(&request).await?;
        let route = words::save(visit.engine(), visit.admin(), JsonBody(body));
        let answer = answer_of_route(route).await?;
        let counts = [
            ("created", count_in(&answer, "createdCount")),
            ("updated", count_in(&answer, "updatedCount")),
        ];
        Ok(counted("acnt_global_words_updated", &counts))
    }
    .await;
    again(visit, &request, written).await
}

async fn again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| banned_words(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}

fn count_in(answer: &Value, name: &str) -> String {
    let count = answer.get(name).and_then(Value::as_i64);
    count.unwrap_or_default().to_string()
}

fn counted(name: &str, counts: &[(&str, String)]) -> String {
    let counts: Vec<(&str, &str)> = counts
        .iter()
        .map(|(name, count)| (*name, count.as_str()))
        .collect();
    text_with(name, &counts)
}
