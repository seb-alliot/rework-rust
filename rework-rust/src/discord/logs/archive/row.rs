//! A message as the archive keeps it.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use twilight_model::{channel::Message, user::User};

use base_database::db::now;
use base_discord_people::identities::{IMAGES, image_format, usual_avatar};
use base_writing::format::created_at_of_id;
use discord_shared::calls::shown_name;
use entities_measures::message_log::ActiveModel;

pub(super) fn of(message: &Message, guild: u64, channel_name: String) -> ActiveModel {
    let author = &message.author;
    let member = message.member.as_ref();
    let nick = member.and_then(|member| member.nick.as_deref());
    let answered = message.referenced_message.as_ref();
    let mentioned = message.mentions.iter().map(|user| user.id.to_string());
    let id = message.id.to_string();
    ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild.to_string()),
        channel_id: Set(message.channel_id.to_string()),
        channel_name: Set(channel_name),
        created_at: Set(created_at_of_id(&id).unwrap_or_else(now)),
        message_id: Set(id),
        author_id: Set(author.id.to_string()),
        author_name: Set(shown_name(nick, author).to_string()),
        author_avatar: Set(Some(picture_of(author))),
        is_bot: Set(author.bot),
        content: Set(message.content.clone()),
        attachments: Set(files_of(message)),
        embed_count: Set(many(message.embeds.len())),
        has_attachment: Set(!message.attachments.is_empty()),
        mentioned_user_ids: Set(Some(mentioned.collect())),
        replied_to_author_id: Set(answered.map(|message| message.author.id.to_string())),
        edited_at: Set(None),
        deleted_at: Set(None),
        logged_at: Set(now()),
    }
}

pub(super) fn many(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

fn files_of(message: &Message) -> Option<Value> {
    let files = message.attachments.iter().map(|file| {
        json!({
            "name": file.filename,
            "url": file.url,
            "contentType": file.content_type,
        })
    });
    let files: Vec<Value> = files.collect();
    (!files.is_empty()).then_some(Value::Array(files))
}

/// The small picture of the account.
fn picture_of(user: &User) -> String {
    let id = user.id.to_string();
    match user.avatar.map(|hash| hash.to_string()) {
        Some(hash) => {
            let kind = image_format(&hash);
            format!("{IMAGES}/avatars/{id}/{hash}.{kind}?size=64")
        }
        None => usual_avatar(&id),
    }
}
