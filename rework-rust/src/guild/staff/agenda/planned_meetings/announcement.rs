//! The message that announces a meeting: when, where, who comes, and a button for each
//! answer.
// Bot: staffLeadershipService.ts, `buildMeetingAnnouncementEmbed` and
// `updateMeetingAnnouncement`.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::channels_of;
use base_discord::{
    DiscordError,
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        edit, post,
    },
    server_content::channels::to_write_in,
};
use base_web::response::Failure;
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use entities_team::{
    staff_meeting as meeting, staff_meeting_presence as presence,
    staff_meeting_presence::PresenceStatus,
};
use guild_core::{language, staff_rows::staff_by_id};

/// Discord takes no longer text in a field.
const LONGEST_FIELD: usize = 1024;
/// How much of a reason is shown.
const LONGEST_REASON: usize = 150;

/// Announces a meeting just written, and keeps which message says it.
pub(super) async fn announce(
    db: &ADb,
    channel_id: &str,
    planned: &meeting::Model,
    lang: Lang,
) -> Result<meeting::Model, Failure> {
    let mut embed = embed(planned, lang);
    embed.title = lang
        .get("bot.y6_staff_meeting_new_title")
        .replace("{title}", &planned.title);
    // Names everyone and notifies nobody, as the bot does.
    let content = format!("{} @everyone", lang.get("bot.y6_staff_meeting_announce"));
    let message = Message {
        content: Some(content),
        embeds: vec![embed],
        components: Some(vec![buttons(&planned.id, lang)]),
        ..Default::default()
    };
    let message_id = post(channel_id, &message).await?;
    let kept = meeting::ActiveModel {
        id: Set(planned.id.clone()),
        discord_message_id: Set(Some(message_id)),
        ..Default::default()
    };
    Ok(kept.update(db).await?)
}

/// Writes the announcement again as the meeting is now; what fails is only logged.
pub(super) async fn show_again(db: &ADb, guild_id: &str, planned: &meeting::Model) {
    if let Err(failure) = try_show_again(db, guild_id, planned).await {
        let why = failure.said().unwrap_or_default();
        tracing::warn!(
            why,
            meeting_id = planned.id,
            "annonce d'une réunion non mise à jour"
        );
    }
}

async fn try_show_again(db: &ADb, guild_id: &str, planned: &meeting::Model) -> Result<(), Failure> {
    let Some(message_id) = &planned.discord_message_id else {
        return Ok(());
    };
    let (Some(channel_id), _) = channels_of(db, guild_id).await? else {
        return Ok(());
    };
    if to_write_in(guild_id, &channel_id).await?.is_none() {
        return Ok(());
    }

    let lang = language::spoken_on(db, guild_id).await;
    let mut embed = embed(planned, lang);
    embed.fields.extend(attendance(db, planned, lang).await?);
    let message = Message::embed(embed).with_components(vec![buttons(&planned.id, lang)]);
    match edit(&channel_id, message_id, &message).await {
        // The message was removed, or the channel changed since.
        Ok(()) | Err(DiscordError::Refused(404)) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn embed(planned: &meeting::Model, lang: Lang) -> Embed {
    let said = |key: &str| {
        lang.get(&format!("bot.y6_staff_meeting_{key}"))
            .into_owned()
    };
    let seconds = planned.scheduled_at.and_utc().timestamp();
    let place = planned.voice_channel_id.as_deref();
    let description = planned.description.clone();
    Embed {
        title: said("title").replace("{title}", &planned.title),
        description: description
            .filter(|said| !said.is_empty())
            .or_else(|| Some(said("no_desc"))),
        color: 0x5865F2,
        fields: vec![
            (
                said("date"),
                format!("<t:{seconds}:F> (<t:{seconds}:R>)"),
                false,
            ),
            (
                said("place"),
                place.map_or_else(|| said("no_place"), |id| format!("<#{id}>")),
                true,
            ),
            (
                said("organizer"),
                format!("<@{}>", planned.created_by_user_id),
                true,
            ),
        ],
        timestamp: iso_date(&planned.scheduled_at),
        ..Default::default()
    }
}

/// How many come, and why the others don't.
async fn attendance(
    db: &ADb,
    planned: &meeting::Model,
    lang: Lang,
) -> Result<Vec<(String, String, bool)>, DbErr> {
    let answers = search!(presence::Entity => MeetingId eq planned.id.as_str(), asc CreatedAt)
        .all(db)
        .await?;
    let count = |status: PresenceStatus| {
        let given = answers.iter().filter(|answer| answer.status == status);
        given.count().to_string()
    };
    let counts = lang
        .get("bot.y6_staff_meeting_counts")
        .replace("{present}", &count(PresenceStatus::Present))
        .replace("{excused}", &count(PresenceStatus::Excused))
        .replace("{absent}", &count(PresenceStatus::Absent));
    let title = lang.get("bot.y6_staff_meeting_attendance").into_owned();
    let mut fields = vec![(title, counts, false)];

    let excused: Vec<(&str, &str)> = answers
        .iter()
        .filter(|answer| answer.status == PresenceStatus::Excused)
        .filter_map(|answer| Some((answer.staff_user_id.as_str(), answer.note.as_deref()?)))
        .filter(|(_, note)| !note.is_empty())
        .collect();
    if !excused.is_empty() {
        let staff = staff_by_id(db, excused.iter().map(|(id, _)| *id)).await?;
        let reasons: Vec<String> = excused
            .iter()
            .filter_map(|(id, note)| Some((staff.get(*id)?, *note)))
            .map(|(member, note)| format!("- <@{}> : *{}*", member.user_id, shortened(note)))
            .collect();
        let title = lang.get("bot.y6_staff_meeting_excuses").into_owned();
        fields.push((title, that_fit(&reasons, lang), false));
    }
    Ok(fields)
}

fn shortened(note: &str) -> String {
    if length(note) <= LONGEST_REASON {
        note.to_string()
    } else {
        format!("{}…", cut_text(note, LONGEST_REASON - 1))
    }
}

/// The lines a field holds, then how many are left out.
fn that_fit(lines: &[String], lang: Lang) -> String {
    let all = lines.join("\n");
    if length(&all) <= LONGEST_FIELD {
        return all;
    }
    let more = |count: usize| {
        let key = if count > 1 {
            "bot.y6_staff_more_many"
        } else {
            "bot.y6_staff_more_one"
        };
        lang.get(key).replace("{count}", &count.to_string())
    };
    let mut kept = String::new();
    for (index, line) in lines.iter().enumerate() {
        let left = more(lines.len() - index - 1);
        if length(&kept) + length(line) + 2 + length(&left) > LONGEST_FIELD {
            return kept + &more(lines.len() - index);
        }
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

/// Read by the bot: `meeting_rsvp:{meeting}:{answer}`.
fn buttons(meeting_id: &str, lang: Lang) -> Component {
    let button = |status: &str, label: &str, style, emoji: &str| {
        let label = lang.get(&format!("bot.y6_staff_rsvp_{label}")).into_owned();
        Button::new(style, format!("meeting_rsvp:{meeting_id}:{status}"), label).with_emoji(emoji)
    };
    Component::buttons(vec![
        button("PRESENT", "present", Style::Success, "✅"),
        button("EXCUSED", "excused", Style::Primary, "⏳"),
        button("ABSENT", "absent", Style::Danger, "❌"),
    ])
}
