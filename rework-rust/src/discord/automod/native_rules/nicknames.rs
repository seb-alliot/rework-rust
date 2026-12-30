//! The rule about nicknames: it keeps a member whose name holds a refused word from writing
//! and speaking until they change it.
use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use super::{
    filters::{allowed_words, refused_words},
    written::{Content, Named, OnDiscord},
};
use base_discord::server_content::automod_rules::{Action, Trigger, Watched};
use discord_shared::failures::Failed;
use entities_protection::banned_word::{Column, Entity};
use entities_servers::guild;
use forms_nicknames::is_reserved;
use guild_core::network::data_server;

const NICKNAMES: Named = Named {
    name: "Kotbo AutoMod - Pseudos",
    trigger: Trigger::MemberProfile,
};

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Settings {
    nick_mod_discord_auto_mod_sync: bool,
    nickname_moderation_whitelist: Option<Vec<String>>,
    nickname_moderation_bypass: Option<Vec<String>>,
    nick_mod_check_global: bool,
    nick_mod_check_custom: bool,
}

pub async fn copy(db: &ADb, guild_id: &str, discord: &OnDiscord) -> Result<(), Failed> {
    let settings = guild::Entity::find_by_id(guild_id)
        .into_partial_model::<Settings>()
        .one(db)
        .await?;
    let Some(settings) = settings else {
        return Ok(());
    };
    let words = if settings.nick_mod_discord_auto_mod_sync {
        // Unreadable, the rule stays as it is rather than lose its words.
        words_of(db, guild_id, &settings).await?
    } else {
        Vec::new()
    };
    // Discord takes no rule without a word.
    if words.is_empty() {
        discord.remove(NICKNAMES.name).await;
        return Ok(());
    }
    let content = Content {
        watched: Watched {
            words: Some(words),
            allowed: allowed_words(settings.nickname_moderation_whitelist.as_deref()),
            ..Watched::default()
        },
        actions: std::iter::once(Action::BlockMember)
            .chain(discord.alert())
            .collect(),
    };
    // The list also holds members, whom a rule can't exempt.
    let roles = discord.known_roles(settings.nickname_moderation_bypass.as_deref());
    discord.put(NICKNAMES, content, roles, Vec::new()).await;
    Ok(())
}

/// Kotbo's words, then those of the server, without the ones that would refuse the
/// nickname the bot gives.
async fn words_of(db: &ADb, guild_id: &str, settings: &Settings) -> Result<Vec<String>, DbErr> {
    let mut words = Vec::new();
    if settings.nick_mod_check_global {
        words.extend(listed(db, Column::GuildId.is_null()).await?);
    }
    if settings.nick_mod_check_custom {
        let data_id = data_server(db, guild_id).await;
        words.extend(listed(db, Column::GuildId.eq(data_id)).await?);
    }
    let mut seen = HashSet::new();
    words.retain(|word| seen.insert(word.clone()) && !is_reserved(word));
    Ok(refused_words(words.iter()))
}

async fn listed(db: &ADb, of_whom: sea_query::Expr) -> Result<Vec<String>, DbErr> {
    let words: Vec<String> = search!(Entity => Enabled eq true)
        .into_select()
        .filter(of_whom)
        .select_only()
        .column(Column::Word)
        .into_tuple()
        .all(db)
        .await?;
    Ok(words
        .iter()
        .map(|word| word.trim().to_lowercase())
        .collect())
}
