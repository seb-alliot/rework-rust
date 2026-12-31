//! A message its author changed, or that shows something else beside its words.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use twilight_model::channel::Message;

use super::{
    Compared, Target,
    differences::{of_fields, of_list, only_in},
    settings::{Family, keeps},
    write,
};
use crate::{
    journal::Who,
    known_names,
    messages::{kept_hours, memory::Remembered},
};
use discord_shared::sending::calls::tag_of;
use entities_measures::message_log::{Column, Entity};

const CONTENT: (&str, &str) = ("content", "Contenu");
const FIELDS: [(&str, &str); 3] = [
    CONTENT,
    ("pinned", "Épinglé"),
    ("embedCount", "Nombre d'intégrations"),
];

/// `before` is `None` for a message that isn't remembered. To call before the archive
/// writes the new words over the old ones.
pub async fn keep(
    db: &ADb,
    guild: u64,
    message: &Message,
    before: Option<&Remembered>,
) -> Result<(), DbErr> {
    let (channel, author) = (message.channel_id.get(), &message.author);
    let author_id = author.id.get();
    if !keeps(db, guild, Family::Messages, Some(channel), Some(author_id)).await {
        return Ok(());
    }
    let hours = kept_hours(db, guild).await?;
    let after = Remembered::of(message);
    let new = described(&after);
    let (old, changes) = match before.filter(|before| before.is_kept(hours)) {
        Some(before) => {
            let old = described(before);
            let mut changes = of_fields(&old, &new, &FIELDS);
            let (had, has) = (file_names(before), file_names(&after));
            let (added, removed) = (only_in(&has, &had), only_in(&had, &has));
            changes.extend(of_list("attachments", "Pièces jointes", added, removed));
            (old, changes)
        }
        None => {
            let Some(content) = archived(db, guild, message.id.get()).await? else {
                return Ok(());
            };
            // The archive only tells its words: the rest is taken as it is now.
            let mut old = new.clone();
            old[CONTENT.0] = Value::String(content);
            let changes = of_fields(&old, &new, &[CONTENT]);
            (old, changes)
        }
    };
    if changes.is_empty() {
        return Ok(());
    }
    let tag = tag_of(author);
    let name = known_names::of_channel(guild, channel).await;
    let target = Target {
        kind: "MESSAGE",
        id: message.id.get(),
        name: Some(tag.clone()),
        channel: Some((channel, name.map(|known| known.name))),
    };
    let compared = Compared {
        before: old,
        after: new,
        changes,
    };
    let by = Who {
        id: author_id.to_string(),
        tag,
        reason: None,
    };
    write(db, guild, "MESSAGE_UPDATE", target, compared, Some(by));
    Ok(())
}

/// The last words the archive of the server has of it.
async fn archived(db: &ADb, guild: u64, message: u64) -> Result<Option<String>, DbErr> {
    let (guild_id, message_id) = (guild.to_string(), message.to_string());
    let (guild_id, message_id) = (guild_id.as_str(), message_id.as_str());
    search!(Entity => MessageId eq message_id, GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(Column::Content)
        .into_tuple()
        .one(db)
        .await
}

fn file_names(message: &Remembered) -> Vec<String> {
    message.files.iter().map(|file| file.name.clone()).collect()
}

fn described(message: &Remembered) -> Value {
    json!({
        "content": message.content,
        "pinned": message.is_pinned,
        "embedCount": message.embeds,
        "attachments": file_names(message),
    })
}
