//! The comment a member adds to their mark, or doesn't.
// Bot: ticketSatisfactionService.ts, `buildCommentModal`, `recordSatisfactionComment`.
use runique::prelude::*;

use super::{Survey, cleaned::cleaned, done_or_thanked, marks::Question, published};
use base_discord::requests::messages::Message;
use base_writing::sent_values::{cut_text, length};
use discord_shared::{
    checks::failures::Failed,
    language::said,
    screens::forms::{Form, TextField},
    sending::calls::{ComponentCall, FormCall},
};
use entities_support::ticket_satisfaction::ActiveModel;

pub const OPEN: &str = "satcomment:";
pub const SKIP: &str = "satskip:";
pub const FORM: &str = "satcomment_modal:";

const FIELD: &str = "comment";
const LONGEST_COMMENT: u16 = 500;
/// What Discord takes above a field, and inside it while it is empty.
const LONGEST_LABEL: usize = 45;
const LONGEST_HINT: usize = 100;

pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    let db = &call.engine.db;
    let Some((survey, _)) = Survey::of(db, &call.custom_id, &call.user_id).await? else {
        return Ok(());
    };
    let question = Question::of(db, &survey.home, call.lang).await?.text;
    let title = said(call.lang, "y6_tsat_your_comment");
    let hint = cut_text(&question, LONGEST_HINT).to_string();
    let label = if length(&question) <= LONGEST_LABEL {
        question
    } else {
        title.clone()
    };
    let name = format!("{FORM}{}:{}", survey.guild_id, survey.ticket_id);
    let field = TextField::paragraph(FIELD)
        .optional()
        .hint(hint)
        .at_most(LONGEST_COMMENT);
    call.open_form(&Form::new(name, title).with(label, field))
        .await
}

/// « No thanks ».
pub async fn skip(call: &ComponentCall) -> Result<(), Failed> {
    let db = &call.engine.db;
    let Some((survey, _)) = Survey::of(db, &call.custom_id, &call.user_id).await? else {
        return Ok(());
    };
    let stored = survey.stored(db).await?;
    survey.forget_question(db).await;
    call.update(done_or_thanked(stored.as_ref(), call.lang))
        .await
}

pub async fn receive(call: &FormCall) -> Result<(), Failed> {
    let db = &call.engine.db;
    let Some((survey, _)) = Survey::of(db, &call.custom_id, &call.user_id).await? else {
        return Ok(());
    };
    let written = call.text(FIELD).unwrap_or_default();
    let comment = cleaned(written, usize::from(LONGEST_COMMENT));
    let is_kept = if comment.is_empty() {
        false
    } else {
        let commented = ActiveModel {
            comment: Set(Some(comment)),
            ..<ActiveModel as Default>::default()
        };
        survey.write(db, commented).await?
    };
    survey.forget_question(db).await;
    if is_kept {
        published::publish_soon(&call.engine, &survey);
    }
    if call.message.is_some() {
        let stored = survey.stored(db).await?;
        return call
            .update(done_or_thanked(stored.as_ref(), call.lang))
            .await;
    }
    let told = if is_kept {
        "x2_ih_sat_comment_saved"
    } else {
        "x2_ih_sat_thanks"
    };
    let told = Message::text(said(call.lang, told));
    call.answer_privately(&told).await
}
