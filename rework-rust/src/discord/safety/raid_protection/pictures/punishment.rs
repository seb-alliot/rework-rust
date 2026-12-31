//! What follows a refused picture, once its message is gone: the sanction, a word to its
//! author, the history of the dashboard and the journal of the staff.
// Bot: visionService.ts, `notifyAuthor`, `recordVisionBlock`, `logBlocked`, `logDeepBlocked`.
use runique::{prelude::*, translation::Lang};

use base_database::{data_server::data_server, db::now};
use base_discord::requests::{
    attached_files::AttachedFile,
    messages::{Embed, Message, tell},
};
use base_writing::{format::iso_date, sent_values::cut_text};
use discord_automod::{
    auto_sanction::{self, DELETE},
    message_filters::posted::Posted,
};
use discord_shared::screens::panels::DANGER;
use entities_protection::{
    raid_protection_config::Model as Settings, vision_block as block, vision_list::Model as List,
};
use guild_discord_logs::event_channel::publish;
use guild_moderation::{
    applied_sanctions::{Source, by_filter::label},
    bot_texts::said,
};
use guild_raid_protection::content::vision::handling::{pictures::Picture, sanction::chosen};

/// The event of the journals.
const EVENT: &str = "vision_blocked";
const LONGEST_REASON: usize = 500;

pub(super) struct Refused<'a> {
    pub picture: &'a Picture,
    pub list: Option<&'a List>,
    /// `CATALOG` for a known picture, `OCR` for one whose words gave it away.
    pub kind: &'static str,
    /// What it was known by, and how close it is.
    pub match_id: Option<&'a str>,
    pub similarity: Option<f64>,
    pub reason: String,
    /// The title of the journal, and what it says besides.
    pub title: String,
    pub details: [(String, String); 2],
}

/// What fails is only logged: the message is gone already.
pub(super) async fn punish(
    posted: &Posted<'_>,
    settings: &Settings,
    refused: Refused<'_>,
    lang: Lang,
) {
    let (engine, guild_id) = (posted.engine, posted.guild_id);
    let (action, duration_min) = chosen(settings, refused.list);
    let why = (Source::Vision, refused.reason.as_str());
    let chosen = (action, duration_min);
    let given = auto_sanction::apply_from(engine, guild_id, posted.author, chosen, why).await;
    let sanction = if given.is_done {
        label(given.action, duration_min)
    } else {
        said(lang, "x9_vision_deleted_only", &[])
    };
    if settings.vision_notify_member && given.is_done && given.action != DELETE {
        tell_author(posted, &refused.reason, &sanction, lang).await;
    }
    if let Err(error) = write_down(posted, &refused, &sanction).await {
        tracing::warn!(%error, guild_id, "historique d'une image refusée non tenu");
    }
    let of_module = settings.scam_filter_alert_channel_id.as_deref();
    let told = journal_of(posted, refused, sanction, lang);
    publish(&engine.db, guild_id, EVENT, of_module, told).await;
}

async fn tell_author(posted: &Posted<'_>, reason: &str, sanction: &str, lang: Lang) {
    let server = posted.server.name.as_str();
    let named = |name: &str, values: &[(&str, &str)]| {
        said(lang, &format!("x9_vision_notify_{name}"), values)
    };
    let lines = [
        named("body", &[("guild", server)]),
        named("reason", &[("reason", reason)]),
        named("sanction", &[("sanction", sanction)]),
        String::new(),
        named("hacked", &[]),
    ];
    let message = Message::embed(Embed {
        title: named("title", &[]),
        description: Some(lines.join("\n")),
        color: DANGER,
        ..Embed::default()
    });
    let user_id = posted.author.id();
    if let Err(refusal) = tell(user_id, message, server).await {
        let why = refusal.in_full();
        tracing::debug!(why, user_id, "auteur d'une image refusée non prévenu");
    }
}

async fn write_down(
    posted: &Posted<'_>,
    refused: &Refused<'_>,
    sanction: &str,
) -> Result<(), DbErr> {
    let db = &posted.engine.db;
    let written = block::ActiveModel {
        guild_id: Set(data_server(db, posted.guild_id).await),
        author_id: Set(posted.author.id().to_string()),
        channel_id: Set(posted.channel_id.to_string()),
        list_id: Set(refused.list.map(|list| list.id.clone())),
        match_id: Set(refused.match_id.map(str::to_string)),
        kind: Set(refused.kind.to_string()),
        similarity: Set(refused.similarity),
        sanction: Set(sanction.to_string()),
        reason: Set(cut_text(&refused.reason, LONGEST_REASON).to_string()),
        ..<block::ActiveModel as Default>::default()
    };
    written.insert(db).await?;
    Ok(())
}

fn journal_of(posted: &Posted<'_>, refused: Refused<'_>, sanction: String, lang: Lang) -> Message {
    let named = |name: &str| said(lang, &format!("x9_vision_field_{name}"), &[]);
    let user_id = posted.author.id();
    let mut fields = vec![
        (named("member"), format!("<@{user_id}> (`{user_id}`)"), true),
        (named("channel"), format!("<#{}>", posted.channel_id), true),
        (named("sanction"), sanction, true),
    ];
    let details = refused.details.into_iter();
    fields.extend(details.map(|(name, value)| (name, value, true)));
    fields.push((named("reason"), refused.reason, false));
    let embed = Embed {
        title: refused.title,
        color: DANGER,
        fields,
        image: Some("attachment://image.png".to_string()),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    Message {
        files: vec![AttachedFile {
            name: "image.png".to_string(),
            content: refused.picture.content.clone(),
        }],
        ..Message::embed(embed)
    }
}
