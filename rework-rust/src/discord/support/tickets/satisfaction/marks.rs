//! The mark a member gives, then the question that follows it.
// Bot: ticketSatisfactionService.ts, `recordSatisfaction`, `buildCommentPrompt`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::SqlErr, translation::Lang};

use super::{Survey, comments, done, expiry, published, rated};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::{db::now, server_part::ServerPart};
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_support::{ticket, ticket_satisfaction::ActiveModel};
use guild_tickets::{cycle, records::journal, setup::settings::TicketSettings};

pub const PREFIX: &str = "satisfaction:";

/// How long the question stays when nothing is set, and the bounds it is kept within.
const USUAL_SECONDS: i32 = 120;
const LEAST_SECONDS: i32 = 30;
const MOST_SECONDS: i32 = 900;

pub async fn give(call: &ComponentCall) -> Result<(), Failed> {
    let mark = call.custom_id.split(':').nth(3);
    let mark = mark.and_then(|mark| mark.parse::<i32>().ok());
    let Some(rating) = mark.filter(|mark| (1..=5).contains(mark)) else {
        return Ok(());
    };
    let db = &call.engine.db;
    let Some((survey, ticket)) = Survey::of(db, &call.custom_id, &call.user_id).await? else {
        return Ok(());
    };
    if let Err(error) = keep(db, &survey, ticket.as_ref(), rating).await {
        tracing::error!(%error, ticket_id = survey.ticket_id, "note de satisfaction non enregistrée");
        let told = said(call.lang, "y6_tsat_err_not_saved");
        return call.answer_privately(&Message::text(told)).await;
    }
    // The mark is kept: a comment that comes later is added to what is published.
    published::publish_soon(&call.engine, &survey);

    let question = Question::of(db, &survey.home, call.lang).await?;
    if !question.is_asked {
        return call.update(done(rating, None, call.lang)).await;
    }
    call.update(question.after(&survey, rating, call.lang))
        .await?;
    let Some(message) = &call.message else {
        return Ok(());
    };
    let (channel_id, message_id) = (message.channel_id.to_string(), message.id.to_string());
    let seconds = i64::from(question.seconds);
    // The timer takes the question away on time; what is kept does it after a restart.
    let open = ActiveModel {
        comment_prompt_channel_id: Set(Some(channel_id.clone())),
        comment_prompt_message_id: Set(Some(message_id.clone())),
        comment_prompt_expires_at: Set(Some(now() + TimeDelta::seconds(seconds))),
        ..<ActiveModel as Default>::default()
    };
    if let Err(error) = survey.write(db, open).await {
        let ticket_id = survey.ticket_id.as_str();
        tracing::error!(%error, ticket_id, "question de satisfaction non retenue");
    }
    expiry::Timer {
        survey,
        channel_id,
        message_id,
        rating,
        lang: call.lang,
    }
    .start(&call.engine, Duration::from_secs(seconds.unsigned_abs()));
    Ok(())
}

/// Keeps the mark, over the one given before. Only the first is told to the other modules:
/// pressing twice sets nothing off again.
async fn keep(
    db: &ADb,
    survey: &Survey,
    ticket: Option<&ticket::Model>,
    rating: i32,
) -> Result<(), DbErr> {
    // Read on the ticket: the name of a button has no room for it.
    let staff_id = ticket.and_then(|ticket| ticket.claimed_by_id.clone());
    let given = ActiveModel {
        guild_id: Set(survey.guild_id.clone()),
        ticket_id: Set(survey.ticket_id.clone()),
        user_id: Set(survey.user_id.clone()),
        staff_id: Set(staff_id.clone()),
        rating: Set(rating),
        ..<ActiveModel as Default>::default()
    };
    if let Err(error) = given.insert(db).await {
        if !matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) {
            return Err(error);
        }
        let mut changed = ActiveModel {
            rating: Set(rating),
            ..<ActiveModel as Default>::default()
        };
        if staff_id.is_some() {
            changed.staff_id = Set(staff_id);
        }
        survey.write(db, changed).await?;
        return Ok(());
    }
    if let Some(ticket) = ticket {
        let user_id = survey.user_id.clone();
        let user_tag = if ticket.user_id == user_id {
            ticket.username.clone()
        } else {
            user_id.clone()
        };
        let event = BusinessEvent::TicketRated {
            anonymous: Some(ticket.is_anonymous),
            ticket_id: ticket.id.clone(),
            user_id,
            user_tag,
            staff_id,
            rating: i64::from(rating),
            channel_id: cycle::own_channel(ticket).map(str::to_string),
            ticket_type_label: ticket.ticket_type_label.clone(),
            subject: ticket.reason.clone(),
        };
        announce(&survey.guild_id, &event);
    }
    Ok(())
}

/// What the server asks after the mark.
pub(super) struct Question {
    is_asked: bool,
    pub(super) text: String,
    seconds: i32,
}

impl Question {
    pub(super) async fn of(db: &ADb, home: &str, lang: Lang) -> Result<Self, DbErr> {
        let settings = TicketSettings::of_server(db, home).await?;
        let (is_asked, text, seconds) = match settings {
            Some(settings) => (
                settings.ticket_satisfaction_comment_enabled,
                settings.ticket_satisfaction_comment_question,
                settings.ticket_satisfaction_comment_timeout,
            ),
            None => (true, String::new(), USUAL_SECONDS),
        };
        let text = match text.trim() {
            "" => said(lang, "y6_tsat_default_question"),
            chosen => chosen.to_string(),
        };
        Ok(Self {
            is_asked,
            text,
            seconds: seconds.clamp(LEAST_SECONDS, MOST_SECONDS),
        })
    }

    /// The survey once the mark is given, with the question under it.
    fn after(&self, survey: &Survey, rating: i32, lang: Lang) -> Message {
        let seconds = self.seconds.to_string();
        let how_long = [("seconds", seconds.as_str())];
        let description = format!(
            "{}\n\n**{}**\n{}",
            rated(rating, lang),
            self.text,
            said_with(lang, "y6_tsat_prompt_optional", &how_long),
        );
        let embed = cycle::embed(
            said(lang, "y6_tsat_thanks_title"),
            description,
            journal::SUCCESS,
        );
        let named = |prefix: &str| format!("{prefix}{}:{}", survey.guild_id, survey.ticket_id);
        let comment = Button::new(
            Style::Primary,
            named(comments::OPEN),
            said(lang, "y6_tsat_add_comment"),
        );
        let skip = Button::new(
            Style::Secondary,
            named(comments::SKIP),
            said(lang, "y6_tsat_skip"),
        );
        let buttons = Component::buttons(vec![comment.with_emoji("💬"), skip]);
        Message::embed(embed).with_components(vec![buttons])
    }
}
