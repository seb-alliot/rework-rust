//! The time the member suggests.
// Bot: convocationService.ts, `handleConvocationModal`.
use runique::translation::Lang;

use super::{CLOSED, find, mark_answered, shown::answer_to_weigh, text};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    screens::forms::{Form, TextField},
    sending::calls::FormCall,
};

/// The identifier of the convocation follows.
pub const SENT: &str = "modal:convoc:propose:";
const TIME: &str = "slot";
const LONGEST_TIME: u16 = 200;

pub fn blank(id: &str, lang: Lang) -> Form {
    let title = text(lang, "button_propose", &[]);
    let label = text(lang, "modal_slot_label", &[]);
    let field = TextField::line(TIME)
        .hint(text(lang, "modal_slot_placeholder", &[]))
        .at_most(LONGEST_TIME);
    Form::new(format!("{SENT}{id}"), title).with(label, field)
}

pub async fn receive(call: &FormCall) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let id = call.custom_id.strip_prefix(SENT).unwrap_or_default();
    let summoned = find(db, call.guild_id.as_deref(), id).await?;
    let summoned =
        summoned.filter(|summoned| summoned.status != CLOSED && summoned.user_id == call.user_id);
    let Some(summoned) = summoned else {
        let refusal = text(lang, "not_found_or_closed", &[]);
        return call.answer_privately(&Message::text(refusal)).await;
    };
    mark_answered(db, &summoned.id).await?;
    let values = [
        ("user", summoned.user_id.as_str()),
        ("slot", call.text(TIME).unwrap_or_default().trim()),
        ("staff", summoned.staff_id.as_str()),
    ];
    let proposed = text(lang, "proposes", &values);
    call.answer(&answer_to_weigh(&summoned, proposed, lang))
        .await
}
