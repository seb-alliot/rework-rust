//! A picture nobody can be sure of, shown to the staff in the channel they chose: without
//! one, nothing is done on a doubt nobody would settle.
// Bot: visionService.ts, `handleUncertain`.
use runique::{prelude::*, translation::Lang};

use super::decisions::{CONFIRM, DISMISS};
use base_database::{
    data_server::data_server,
    db::{now, read_column},
};
use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{
            Embed, Message,
            components::{Button, Component, Style},
            post,
        },
    },
    server_content::channels,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use discord_automod::message_filters::posted::Posted;
use entities_protection::{
    raid_protection_config::Model as Settings, scam_image_hash as image,
    vision_list::Model as List, vision_review as review,
};
use guild_moderation::bot_texts::said;
use guild_raid_protection::content::vision::handling::pictures::{Picture, content_of_thumbnail};

const WARNING: u32 = 0xfe_e75c;

pub(super) struct Doubt<'a> {
    pub picture: &'a Picture,
    pub list: Option<&'a List>,
    /// The entry of the catalogue it looks like, and how much.
    pub close_to: Option<&'a str>,
    pub score: f64,
    pub summary: String,
    pub title: String,
}

/// `true` when the message is removed: the server may ask for it until the staff decides.
pub(super) async fn ask(
    posted: &Posted<'_>,
    settings: &Settings,
    doubt: Doubt<'_>,
    lang: Lang,
) -> bool {
    let of_list = doubt
        .list
        .and_then(|list| list.review_channel_id.as_deref());
    let chosen = of_list.or(settings.vision_review_channel_id.as_deref());
    let Some(channel_id) = chosen.filter(|id| !id.is_empty()) else {
        return false;
    };
    let guild_id = posted.guild_id;
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return false,
        Err(error) => {
            tracing::warn!(%error, channel_id, "salon de vérification hors d'atteinte");
            return false;
        }
    }
    let is_removed = settings.vision_uncertain_delete;
    if is_removed {
        posted.remove().await;
    }
    if let Err(failure) = show(posted, channel_id, doubt, is_removed, lang).await {
        tracing::error!(?failure, guild_id, "image douteuse non montrée au staff");
    }
    is_removed
}

async fn show(
    posted: &Posted<'_>,
    channel_id: &str,
    doubt: Doubt<'_>,
    is_removed: bool,
    lang: Lang,
) -> Result<(), Failure> {
    let db = &posted.engine.db;
    let data_id = data_server(db, posted.guild_id).await;
    let sha256 = doubt.picture.sha256.as_str();
    // The staff is asked once about the same picture.
    let waiting = search!(review::Entity =>
        GuildId eq data_id.as_str(), Sha256 eq sha256, Status eq "PENDING")
    .count(db)
    .await?;
    if waiting > 0 {
        return Ok(());
    }
    let message_id = posted.message.id.to_string();
    let opened = review::ActiveModel {
        guild_id: Set(data_id),
        list_id: Set(doubt.list.map(|list| list.id.clone())),
        match_id: Set(doubt.close_to.map(str::to_string)),
        score: Set(doubt.score),
        author_id: Set(posted.author.id().to_string()),
        channel_id: Set(posted.channel_id.to_string()),
        message_id: Set((!is_removed).then_some(message_id)),
        sha256: Set(sha256.to_string()),
        fingerprint: Set(doubt.picture.fingerprint.written()),
        thumb: Set(doubt.picture.thumbnail().await),
        ..<review::ActiveModel as Default>::default()
    };
    let opened = opened.insert(db).await?;

    let reference = match doubt.close_to {
        Some(entry_id) => {
            let entry = (image::Column::Id, entry_id);
            read_column::<image::Entity, Option<String>>(db, image::Column::Thumb, entry).await?
        }
        None => None,
    };
    let reference = reference.flatten();
    let reference = reference.and_then(|address| content_of_thumbnail(&address));
    let message = drawn(posted, doubt, &opened, reference, lang);
    let posted_id = post(channel_id, &message).await?;
    let mut opened: review::ActiveModel = opened.into();
    opened.review_message_id = Set(Some(posted_id));
    opened.update(db).await?;
    Ok(())
}

/// What the staff sees: the picture, the one it looks like, and the two buttons.
fn drawn(
    posted: &Posted<'_>,
    doubt: Doubt<'_>,
    opened: &review::Model,
    reference: Option<Vec<u8>>,
    lang: Lang,
) -> Message {
    let named =
        |name: &str, values: &[(&str, &str)]| said(lang, &format!("x9_vision_{name}"), values);
    let (guild_id, channel_id) = (posted.guild_id, posted.channel_id);
    let (state, step) = match opened.message_id.as_deref() {
        Some(message_id) => {
            let url = format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}");
            let step = named("review_confirm_delete_step", &[]);
            (named("review_kept", &[("url", &url)]), step)
        }
        None => (named("review_deleted", &[]), String::new()),
    };
    let where_it_was = [
        ("author", posted.author.id()),
        ("channel", channel_id),
        ("summary", doubt.summary.as_str()),
    ];
    let lines = [
        named("review_posted", &where_it_was),
        state,
        String::new(),
        named("review_confirm", &[("deleteStep", &step)]),
        named("review_dismiss", &[]),
    ];
    let has_reference = reference.is_some();
    let embed = Embed {
        title: named("review_title", &[("title", &doubt.title)]),
        description: Some(lines.join("\n")),
        color: WARNING,
        footer: Some(named("review_footer", &[("id", &opened.id)])),
        thumbnail: has_reference.then(|| "attachment://reference.jpg".to_string()),
        image: Some("attachment://suspect.png".to_string()),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let mut files = vec![AttachedFile {
        name: "suspect.png".to_string(),
        content: doubt.picture.content.clone(),
    }];
    files.extend(reference.map(|content| AttachedFile {
        name: "reference.jpg".to_string(),
        content: content.into(),
    }));
    let button = |style, prefix: &str, name: &str| {
        Button::new(style, format!("{prefix}{}", opened.id), named(name, &[]))
    };
    let buttons = vec![
        button(Style::Danger, CONFIRM, "button_confirm"),
        button(Style::Secondary, DISMISS, "button_dismiss"),
    ];
    Message {
        files,
        ..Message::embed(embed).with_components(vec![Component::buttons(buttons)])
    }
}
