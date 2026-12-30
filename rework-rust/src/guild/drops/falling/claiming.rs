//! A member clicks on the button of a drop.
use runique::prelude::*;
use runique::translation::Lang;

use super::{
    is_given, items,
    look::{self, said},
    payment::{Claim, Paid, pay},
    places::{self, Place},
    rules,
};
use base_database::db::now;
use entities_games::drop;

/// Who clicks, as Discord describes them.
pub struct Claimer<'a> {
    pub user_id: &'a str,
    pub role_ids: &'a [String],
    pub joined_at: Option<NaiveDateTime>,
}

/// What came of a click.
pub struct Claimed {
    /// What the member is told.
    pub told: String,
    /// The drop, when this click took its last place: it is to be closed.
    pub filled: Option<drop::Model>,
}

impl From<String> for Claimed {
    fn from(told: String) -> Self {
        Self { told, filled: None }
    }
}

/// Takes a place on the drop for the member, and pays it.
pub async fn claim(
    engine: &AEngine,
    guild_id: &str,
    lang: Lang,
    drop_id: &str,
    member: &Claimer<'_>,
) -> Result<Claimed, DbErr> {
    let db = &engine.db;
    let refused = |name: &str| -> Result<Claimed, DbErr> { Ok(said(lang, name, &[]).into()) };
    let Some(drop) = drop::Entity::find_by_id(drop_id).one(db).await? else {
        return refused("drop_claim_gone");
    };
    if drop.closed_at.is_some() || drop.expires_at <= now() {
        return refused("drop_claim_closed");
    }
    // Turned off since it fell: the member would take a place for nothing.
    if !is_given(db, guild_id, &drop.kind).await? {
        return refused("drop_claim_module_off");
    }
    if let Some(told) = rules::refusal(db, guild_id, &drop.guild_id, lang, member).await? {
        return Ok(told.into());
    }

    let user_id = member.user_id;
    let (claim_id, is_last) = match places::take(db, &drop, user_id).await {
        Ok(Place::Taken { claim_id, is_last }) => (claim_id, is_last),
        Ok(Place::AlreadyTaken) => return refused("drop_claim_already"),
        Ok(Place::NoneLeft) => return refused("drop_claim_full"),
        Err(error) => {
            tracing::error!(%error, drop_id, user_id, "place d'un drop non réservée");
            return refused("drop_claim_failed");
        }
    };
    let place = Claim {
        id: &claim_id,
        user_id,
    };
    let told = match pay(engine, guild_id, &drop, place).await {
        Ok(Paid::Now | Paid::Before) => success(db, lang, &drop).await,
        Ok(Paid::Nothing) => {
            places::give_back(db, drop_id, &claim_id).await;
            return refused(match drop.kind.as_str() {
                "CLAN_POINTS" => "drop_claim_no_clan",
                "RPG_ITEM" => "drop_claim_item_gone",
                _ => "drop_claim_failed",
            });
        }
        // The place stays taken: the cycle pays it later.
        Err(failure) => {
            tracing::error!(
                ?failure,
                drop_id,
                user_id,
                "drop non versé, repris plus tard"
            );
            said(lang, "drop_claim_pending", &[])
        }
    };
    Ok(Claimed {
        told,
        filled: is_last.then_some(drop),
    })
}

async fn success(db: &ADb, lang: Lang, drop: &drop::Model) -> String {
    // Paid already: a name that can't be read must not say otherwise.
    let item = items::label_of(db, drop).await.unwrap_or_else(|error| {
        tracing::warn!(%error, drop_id = drop.id, "nom de l'objet ramassé illisible");
        None
    });
    let amount = look::amount(lang, drop.amount.into());
    let resource = look::resource(lang, &drop.kind, item.as_deref());
    let values = [("amount", amount.as_str()), ("resource", resource.as_str())];
    said(lang, "drop_claim_success", &values)
}
