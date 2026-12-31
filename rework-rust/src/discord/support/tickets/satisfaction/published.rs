//! What a member thinks of the support, shown in the channel the server chose: once marked,
//! then again with the comment, in the same message.
// Bot: ticketSatisfactionService.ts, `publishSatisfactionReview`.
use runique::{prelude::*, translation::Lang};

use super::Survey;
use base_database::server_part::ServerPart;
use base_discord::{
    Refusal,
    requests::messages::{self, Author, Embed, Message},
    server_content::channels,
};
use base_writing::sent_values::{Filled, cut_text};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    turns::wait_for_turn,
};
use entities_support::ticket_satisfaction::{ActiveModel, Model};
use guild_core::language;
use guild_tickets::{
    cycle::{
        self,
        ending::satisfaction_survey::{emoji_of, end_of_id},
    },
    quality::satisfaction::name_of,
    records::journal,
    setup::settings::TicketSettings,
};

/// The most Discord takes above the title of an embed.
const LONGEST_NAME: usize = 256;

/// Doesn't make the member wait: they answered, whatever becomes of it.
pub(super) fn publish_soon(engine: &AEngine, survey: &Survey) {
    let (engine, survey) = (engine.clone(), survey.clone());
    tokio::spawn(async move {
        // The mark and the comment may come close together: each would post its message.
        let name = format!(
            "satisfaction:{}:{}:{}",
            survey.guild_id, survey.ticket_id, survey.user_id
        );
        let _turn = wait_for_turn(name).await;
        if let Err(failure) = publish(&engine.db, &survey).await {
            tracing::debug!(%failure, ticket_id = survey.ticket_id, "avis non publié");
        }
    });
}

async fn publish(db: &ADb, survey: &Survey) -> Result<(), Failed> {
    let Some(settings) = TicketSettings::of_server(db, &survey.home).await? else {
        return Ok(());
    };
    let chosen = settings.ticket_satisfaction_log_channel_id.as_deref();
    let Some(chosen) = chosen.filter(|id| !id.is_empty()) else {
        return Ok(());
    };
    let Some(review) = survey.stored(db).await? else {
        return Ok(());
    };
    // Never in the channel of another server.
    let channel = channels::to_write_in(&survey.home, chosen).await;
    let Some(channel) = channel.map_err(Refusal::from)? else {
        return Ok(());
    };
    let author = if settings.ticket_satisfaction_log_anonymous {
        None
    } else {
        Some(name_of(db, &survey.home, &survey.user_id).await?)
    };
    let lang = language::spoken_on(db, &survey.home).await;
    let message = Message::embed(shown(&review, author, lang));

    // The channel may have changed since the mark: only a message of this one is written
    // over.
    let already = review.review_log_message_id.as_deref();
    let already =
        already.filter(|_| review.review_log_channel_id.as_deref() == Some(channel.id.as_str()));
    let posted = messages::edit_or_post(&channel.id, already, &message)
        .await
        .map_err(Refusal::from)?;
    if already != Some(posted.as_str()) {
        let published = ActiveModel {
            review_log_channel_id: Set(Some(channel.id)),
            review_log_message_id: Set(Some(posted)),
            ..<ActiveModel as Default>::default()
        };
        survey.write(db, published).await?;
    }
    Ok(())
}

/// The review as the channel shows it, without its `author` where the server hides them.
fn shown(review: &Model, author: Option<String>, lang: Lang) -> Embed {
    let color = match review.rating {
        ..=2 => journal::DANGER,
        3 => journal::WARNING,
        _ => journal::SUCCESS,
    };
    let full = Ord::min(usize::try_from(review.rating).unwrap_or(0), 5);
    let stars = "★".repeat(full) + &"☆".repeat(5 - full);
    let description = format!(
        "{} {stars} **{}/5**",
        emoji_of(review.rating),
        review.rating
    );
    let written_by = match author {
        Some(_) => format!("<@{}>", review.user_id),
        None => said(lang, "y6_tsat_anonymous"),
    };
    let staff = match review.staff_id.filled() {
        Some(id) => format!("<@{id}>"),
        None => said(lang, "y6_tsat_unassigned"),
    };
    // Made harmless when it was kept.
    let comment = review.comment.clone().filter(|comment| !comment.is_empty());
    let comment = comment.unwrap_or_else(|| said(lang, "y6_tsat_no_comment"));
    let id = [("id", end_of_id(&review.ticket_id))];
    Embed {
        author: author.map(|name| Author {
            name: cut_text(&name, LONGEST_NAME).to_string(),
            url: None,
        }),
        fields: vec![
            (said(lang, "y6_tsat_author"), written_by, true),
            (said(lang, "y6_tsat_staff"), staff, true),
            (said(lang, "y6_tsat_comment"), comment, false),
        ],
        footer: Some(said_with(lang, "y6_tsat_review_footer", &id)),
        ..cycle::embed(said(lang, "y6_tsat_review_title"), description, color)
    }
}
