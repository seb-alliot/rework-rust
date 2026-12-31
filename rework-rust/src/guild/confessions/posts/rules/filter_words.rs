//! A text with a word the filters of the server refuse: it isn't published, and its
//! author is sanctioned as anywhere else (`confessionModeration.ts`).
use runique::{chrono::TimeDelta, prelude::*, sea_orm::DerivePartialModel};

use super::keywords;
use crate::posts::Place;
use base_database::db::read_column;
use base_discord::{rights::permissions::ADMINISTRATOR, server_content::server};
use base_web::response::Failure;
use base_writing::bot_texts::said;
use entities_protection::auto_mod_config::Entity;
use entities_servers::guild;
use guild_moderation::applied_sanctions::{Deed, Order, Person, Reach, apply};

const HEAVIEST_WARN: i32 = 3;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Filter {
    custom_words_enabled: bool,
    custom_words: Option<Vec<String>>,
    custom_words_allow_list: Option<Vec<String>>,
    custom_words_action: String,
    custom_words_timeout_sec: i32,
    bypass_roles: Option<Vec<String>>,
}

/// Whether the text is refused, once its author is sanctioned for it. A member the
/// filters spare is refused all the same. Whether the module of the filters is on is for
/// the caller to check.
pub(in crate::posts) async fn punished(
    place: Place<'_>,
    author_id: &str,
    text: &str,
) -> Result<bool, DbErr> {
    let filter: Option<Filter> = Entity::find_by_id(place.guild_id)
        .into_partial_model()
        .one(&place.engine.db)
        .await?;
    let Some(filter) = filter.filter(|filter| filter.custom_words_enabled) else {
        return Ok(false);
    };
    let refused = filter.custom_words.as_deref().unwrap_or_default();
    let allowed = filter.custom_words_allow_list.as_deref();
    if !keywords::is_refused(text, refused, allowed.unwrap_or_default()) {
        return Ok(false);
    }
    if let Err(failure) = sanction(place, author_id, &filter).await {
        let guild_id = place.guild_id;
        tracing::warn!(
            ?failure,
            guild_id,
            "sanction d'une confession non appliquée"
        );
    }
    Ok(true)
}

async fn sanction(place: Place<'_>, author_id: &str, filter: &Filter) -> Result<(), Failure> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let server = server::server(guild_id).await?;
    let member = server::ask_member(guild_id, author_id).await?;
    let (Some(server), Some(member)) = (&*server, member) else {
        return Ok(());
    };
    let spared = filter.bypass_roles.as_deref().unwrap_or_default();
    if server.grants(&member, ADMINISTRATOR)
        || server
            .roles_of(&member)
            .any(|role| spared.contains(&role.id))
    {
        return Ok(());
    }

    let deed = if filter.custom_words_action == "TIMEOUT" {
        Deed::TimeOut {
            lasts: TimeDelta::seconds(filter.custom_words_timeout_sec.into()),
        }
    } else {
        let weight = guild::Column::AutomodWarnWeight;
        let id = (guild::Column::Id, guild_id);
        let weight = read_column::<guild::Entity, i32>(db, weight, id).await?;
        Deed::Warn {
            weight: weight.map(|weight| weight.clamp(0, HEAVIEST_WARN)),
        }
    };
    let order = Order {
        guild_id,
        target: &Person::from(&member),
        moderator: &Person::bot().await?,
        reason: &said(place.lang, "conf_sanction_reason"),
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Everywhere,
    };
    apply(db, order, deed).await?;
    Ok(())
}
