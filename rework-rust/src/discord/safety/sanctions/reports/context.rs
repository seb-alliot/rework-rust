//! What the thread of an incident says: who the member is, who reports them and why, and
//! the last messages around.
// Bot: reportService.ts, `reportHeader`, `contextLines`, `buildMemberCard`.
use runique::{prelude::*, translation::Lang};

use base_discord::{
    requests::messages::{Embed, Page, history},
    server_content::server::{self, User},
};
use base_discord_people::identities::{account_avatar, usual_avatar};
use base_writing::{format::created_at_of_id, sent_values::date_in};
use discord_shared::{
    messages::deleted_messages::{Kind, of_channel},
    screens::panels::PRIMARY,
};
use entities_measures::message_log as log;
use entities_protection::{member_report as report, report_incident as incident};
use entities_sanctions::sanction;
use guild_core::network::data_server_of;
use guild_moderation::bot_texts::said;
use guild_raid_protection::incidents::{category_name, shortened};

const MOST_MESSAGES: u8 = 8;
/// The longest message Discord takes.
const LONGEST: usize = 2000;
const PICTURE: u16 = 128;

/// A message said before the report.
struct Said {
    author: String,
    content: String,
    at: NaiveDateTime,
    is_deleted: bool,
}

pub fn header(report: &report::Model, is_anonymous: bool, lang: Lang) -> String {
    let who = if is_anonymous {
        said(lang, "rpi_someone", &[])
    } else {
        format!("<@{}>", report.reporter_id)
    };
    let category = category_name(&report.category, lang);
    let values = [("who", who.as_str()), ("category", category.as_str())];
    let title = said(lang, "rpi_header", &values);
    let urgent = if report.urgent { " 🚨" } else { "" };
    let reason = shortened(&report.reason, 900);
    shortened(&format!("### {title}{urgent}\n> {reason}"), LONGEST)
}

/// The last messages of the channel of the message reported, else those of the member;
/// `None` when nothing is known of them.
pub async fn said_around(
    db: &ADb,
    guild_id: &str,
    report: &report::Model,
    lang: Lang,
) -> Option<String> {
    let mut messages = logged(db, guild_id, report).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "journal des messages illisible");
        Vec::new()
    });
    let title = match report.channel_id.as_deref() {
        Some(channel_id) => {
            if messages.is_empty() {
                messages = still_known(channel_id).await;
            }
            "rpi_context_channel"
        }
        None => "rpi_context_member",
    };
    if messages.is_empty() {
        return None;
    }
    let lines: Vec<String> = messages.iter().map(written).collect();
    let title = said(lang, title, &[]);
    let text = format!("**{title}**\n{}", lines.join("\n"));
    Some(shortened(&text, LONGEST))
}

/// Those the journal of the messages has, deleted ones included; the oldest first.
async fn logged(db: &ADb, guild_id: &str, report: &report::Model) -> Result<Vec<Said>, DbErr> {
    let wanted = search!(log::Entity => GuildId eq guild_id, desc CreatedAt);
    let wanted = match report.channel_id.as_deref() {
        Some(channel_id) => wanted
            .filter(log::Column::ChannelId.eq(channel_id))
            .filter(log::Column::CreatedAt.lte(report.created_at)),
        None => wanted.filter(log::Column::AuthorId.eq(report.target_id.as_str())),
    };
    let rows = wanted
        .into_select()
        .select_only()
        .columns([
            log::Column::AuthorName,
            log::Column::Content,
            log::Column::CreatedAt,
            log::Column::DeletedAt,
        ])
        .limit(u64::from(MOST_MESSAGES))
        .into_tuple::<(String, String, NaiveDateTime, Option<NaiveDateTime>)>()
        .all(db)
        .await?;
    let messages = rows.into_iter().rev();
    let messages = messages.map(|(author, content, at, deleted_at)| Said {
        author,
        content,
        at,
        is_deleted: deleted_at.is_some(),
    });
    Ok(messages.collect())
}

/// Without a journal: those still in the channel, and those just deleted that the memory of
/// `/snipe` has.
async fn still_known(channel_id: &str) -> Vec<Said> {
    let posted = history(channel_id, MOST_MESSAGES, Page::Latest).await;
    let posted = posted.unwrap_or_else(|error| {
        tracing::warn!(%error, channel_id, "salon d'un signalement illisible");
        Vec::new()
    });
    let posted = posted.into_iter().map(|message| Said {
        at: date_in(&message.timestamp).unwrap_or_default(),
        author: message.author.username,
        content: message.content,
        is_deleted: false,
    });
    let deleted = channel_id.parse().map(|id| of_channel(id, Kind::Deleted));
    let deleted = deleted.unwrap_or_default().into_iter();
    let deleted = deleted.map(|message| Said {
        author: message.author_tag,
        content: message.content,
        at: message.at,
        is_deleted: true,
    });
    let mut messages: Vec<Said> = posted.chain(deleted).collect();
    messages.sort_by_key(|message| message.at);
    let extra = messages.len().saturating_sub(MOST_MESSAGES.into());
    messages.split_off(extra)
}

fn written(message: &Said) -> String {
    let deleted = if message.is_deleted { "🗑️ " } else { "" };
    let at = message.at.and_utc().timestamp();
    let author = shortened(&message.author, 32);
    let words: Vec<&str> = message.content.split_whitespace().collect();
    let content = if words.is_empty() {
        "*…*".to_string()
    } else {
        shortened(&words.join(" "), 160)
    };
    format!("{deleted}<t:{at}:t> **{author}** : {content}")
}

/// Who the member is: since when, and what they already did here.
pub async fn card(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    account: Option<&User>,
    lang: Lang,
) -> Result<Embed, DbErr> {
    let sanctions_id = data_server_of(db, guild_id, sanction::Entity).await;
    let incidents_id = data_server_of(db, guild_id, incident::Entity).await;
    let (sanctions, incidents, member) = tokio::join!(
        search!(sanction::Entity =>
            GuildId eq sanctions_id, TargetUserId eq user_id, ArchivedAt isnull)
        .count(db),
        search!(incident::Entity =>
            GuildId eq incidents_id, TargetId eq user_id, Status in ["ACCEPTED", "CLOSED"])
        .count(db),
        server::ask_member(guild_id, user_id),
    );
    let member = member.ok().flatten();

    let since = |date: Option<NaiveDateTime>| {
        date.map_or_else(
            || "-".to_string(),
            |date| format!("<t:{}:R>", date.and_utc().timestamp()),
        )
    };
    let created = account.and_then(|account| created_at_of_id(&account.id));
    let joined = match &member {
        Some(member) => since(member.joined_at.as_deref().and_then(date_in)),
        None => said(lang, "rpi_card_left", &[]),
    };
    let name = account.map_or_else(
        || user_id.to_string(),
        |account| format!("@{}", account.username),
    );
    let field = |key: &str, value: String| (said(lang, key, &[]), value, true);
    let picture =
        |user: &User| account_avatar(user, PICTURE).unwrap_or_else(|| usual_avatar(&user.id));
    Ok(Embed {
        title: said(lang, "rpi_card_title", &[]),
        description: Some(format!("<@{user_id}> · {name}")),
        color: PRIMARY,
        fields: vec![
            field("rpi_card_created", since(created)),
            field("rpi_card_joined", joined),
            field("rpi_card_sanctions", sanctions?.to_string()),
            field("rpi_card_past", incidents?.to_string()),
        ],
        thumbnail: account.map(picture),
        ..Embed::default()
    })
}
