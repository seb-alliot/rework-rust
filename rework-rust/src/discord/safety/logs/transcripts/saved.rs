//! `/transcript liste`, `rechercher` and `supprimer`.
use runique::{prelude::*, sea_orm::DerivePartialModel};
use twilight_model::guild::Permissions;

use base_database::data_server::data_server_of;
use base_discord::requests::messages::Message;
use discord_shared::{
    language::{said, said_with},
    screens::embeds::{failure, success},
    sending::calls::CommandCall,
};
use entities_support::transcript;
use guild_tickets::cycle::ending::transcript_writing::address_of;

const MOST_LISTED: u64 = 15;

/// Without what was said, which may be long.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "transcript::Entity")]
struct Listed {
    id: String,
    channel_name: String,
    created_at: NaiveDateTime,
}

/// The last transcripts of the server: those of a channel, or whose channel has
/// `searched` in its name.
pub(super) async fn list(
    call: &CommandCall,
    guild_id: &str,
    channel_id: Option<String>,
    searched: Option<&str>,
) -> Message {
    let lang = call.lang;
    let searched = searched.filter(|searched| !searched.is_empty());
    let listed = match read(&call.engine.db, guild_id, channel_id, searched).await {
        Ok(listed) => listed,
        Err(error) => {
            tracing::error!(%error, guild_id, "transcriptions non listées");
            return failed(call, "b4_transcript_list_fetch_error").await;
        }
    };
    let about = [("searchQuery", searched.unwrap_or_default())];
    if listed.is_empty() {
        return Message::text(match searched {
            Some(_) => said_with(lang, "b4_transcript_none_found_query", &about),
            None => said(lang, "b4_transcript_none_saved"),
        });
    }
    let open = said(lang, "b4_transcript_open");
    let lines = listed.iter().map(|one| {
        let (id, name) = (&one.id, &one.channel_name);
        let at = one.created_at.and_utc().timestamp();
        let link = address_of(id);
        format!("• **#{name}** - <t:{at}:R> · [{open}]({link})\n`{id}`")
    });
    let lines = lines.collect::<Vec<_>>().join("\n");
    let title = match searched {
        Some(_) => said_with(lang, "b4_transcript_list_search_title", &about),
        None => said(lang, "b4_transcript_list_recent_title"),
    };
    Message::embed(success(lang, &title, lines).await)
}

async fn read(
    db: &ADb,
    guild_id: &str,
    channel_id: Option<String>,
    searched: Option<&str>,
) -> Result<Vec<Listed>, DbErr> {
    let data_id = data_server_of(db, guild_id, transcript::Entity).await;
    let mut found = search!(transcript::Entity => GuildId eq data_id, desc CreatedAt);
    if let Some(channel_id) = channel_id {
        found = found.filter(transcript::Column::ChannelId.eq(channel_id));
    }
    if let Some(searched) = searched {
        found = found.filter(search_cond!(db => transcript::Entity => or(
            "channelName" icontains searched)));
    }
    found
        .limit(MOST_LISTED)
        .into_select()
        .into_partial_model()
        .all(db)
        .await
}

pub(super) async fn delete(call: &CommandCall, guild_id: &str) -> Message {
    let (db, lang) = (&call.engine.db, call.lang);
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    if permissions.is_none_or(|may| !may.contains(Permissions::ADMINISTRATOR)) {
        return Message::text(said(lang, "b4_transcript_delete_admin_only"));
    }
    let id = call.text("id").unwrap_or_default();
    match forget(db, guild_id, id).await {
        Ok(Some(channel_name)) => {
            let values = [("channelName", channel_name.as_str()), ("id", id)];
            let told = said_with(lang, "b4_transcript_deleted_desc", &values);
            let title = said(lang, "b4_transcript_deleted_title");
            Message::embed(success(lang, &title, told).await)
        }
        Ok(None) => Message::text(said_with(lang, "b4_transcript_id_not_found", &[("id", id)])),
        Err(error) => {
            tracing::error!(%error, guild_id, id, "transcription non supprimée");
            failed(call, "b4_transcript_delete_error").await
        }
    }
}

/// Gives the name of its channel; `None` when the server has no such transcript.
async fn forget(db: &ADb, guild_id: &str, id: &str) -> Result<Option<String>, DbErr> {
    let data_id = data_server_of(db, guild_id, transcript::Entity).await;
    let kept: Option<Listed> = search!(transcript::Entity => Id eq id, GuildId eq data_id)
        .into_select()
        .into_partial_model()
        .one(db)
        .await?;
    let Some(kept) = kept else {
        return Ok(None);
    };
    transcript::Entity::delete_by_id(kept.id).exec(db).await?;
    Ok(Some(kept.channel_name))
}

async fn failed(call: &CommandCall, name: &str) -> Message {
    let title = said(call.lang, "b4_error");
    Message::embed(failure(call.lang, &title, said(call.lang, name)).await)
}
