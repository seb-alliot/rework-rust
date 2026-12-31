//! The form of the panel, sent: the ticket opens, unless articles may answer first.
use super::{
    create,
    fields::TypeForm,
    form::{DESCRIPTION, REASON},
    suggested_articles,
};
use crate::answers::tell_text;
use base_database::server_part::ServerPart;
use base_writing::sent_values::cut_text;
use discord_shared::{checks::failures::Failed, language::said, sending::calls::FormCall};
use guild_tickets::{
    cycle::{limits::panel_types::PanelType, opening::Wanted},
    setup::settings::TicketSettings,
};

const LONGEST_SUBJECT: usize = 100;

/// `modal:ticket:open`, or `modal:ticket:open:{type}`.
// Bot: `handleTicketModalSubmit`.
pub async fn sent(call: &FormCall) -> Result<(), Failed> {
    let lang = call.lang;
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let type_id = call.custom_id.strip_prefix("modal:ticket:open:");
    let settings = TicketSettings::of_server(&call.engine.db, guild_id).await?;
    let chosen = settings
        .as_ref()
        .and_then(|settings| Some((settings, PanelType::chosen(settings, type_id, &lang)?)));
    let Some((settings, kind)) = chosen else {
        return tell_text(call, "y3_ticket_no_config").await;
    };
    call.answer_later_privately().await?;

    let written = |name: &str| call.text(name).filter(|text| !text.is_empty());
    let asked = TypeForm::of(settings, &kind).in_form;
    let (subject, description) = if asked.is_empty() {
        let description = written(DESCRIPTION).map(str::to_string);
        (
            written(REASON).unwrap_or("Ticket"),
            description.unwrap_or_else(|| said(lang, "y3_ticket_no_desc")),
        )
    } else {
        let subject = asked.iter().find_map(|question| written(&question.id));
        let subject = subject.map(|answer| cut_text(answer, LONGEST_SUBJECT));
        // One the form didn't have, the settings having changed since, isn't told.
        let answers = asked.iter().filter_map(|question| {
            let answer = match call.text(&question.id)? {
                "" => said(lang, "y3_ticket_not_provided"),
                answer => answer.to_string(),
            };
            Some(format!("**{}** :\n{answer}", question.label))
        });
        let answers: Vec<String> = answers.collect();
        (subject.unwrap_or(&kind.label), answers.join("\n\n"))
    };

    let wanted = Wanted {
        type_id: Some(&kind.id),
        subject,
        description: &description,
    };
    if settings.ticket_kb_suggest_enabled
        && suggested_articles::suggest(call, guild_id, &kind.id, &wanted).await?
    {
        return Ok(());
    }
    create(call, guild_id, settings, wanted).await
}
