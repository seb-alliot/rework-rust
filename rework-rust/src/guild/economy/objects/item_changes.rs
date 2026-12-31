//! `POST /economy/items` and `DELETE /economy/items/{item_id}`: the items a
//! server adds to its shop. The shipped ones are shared by every server:
//! nobody changes them here.
use runique::{
    prelude::*,
    sea_orm::{ActiveValue::Unchanged, DatabaseTransaction, TransactionTrait},
    translation::tf,
};

use super::{
    item_references::{Change, follow_in_recipes, follow_in_rewards},
    items::item_as_json,
};
use crate::{
    enter,
    formulaires::Item,
    many_rows::unequipped,
    marketplace::{
        closing::close_unsellable,
        notices::{self, News, Notice},
    },
    record_write,
};
use base_database::db::short_id;
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use base_writing::sent_values::text;
use entities_games::rpg_item::{ActiveModel, Column, Entity};
use entities_settings::marketplace_listing as listing;
use guild_core::{access::InGuild, network::data_server_of};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
#[derive(Deserialize)]
pub struct ItemInPath {
    item_id: String,
}

/// Follows `change` wherever the item is named; how many monsters it touched.
async fn follow(
    transaction: &DatabaseTransaction,
    data_id: &str,
    change: &Change<'_>,
) -> Result<usize, DbErr> {
    let monsters = follow_in_rewards(transaction, data_id, change).await?;
    follow_in_recipes(transaction, data_id, change).await?;
    Ok(monsters)
}

/// The name of the item, refused with `elsewhere` when it isn't the server's own.
async fn find(db: &ADb, data_id: &str, item_id: &str, elsewhere: &str) -> Result<String, Failure> {
    let (owner, name) = Entity::find_by_id(item_id)
        .select_only()
        .columns([Column::GuildId, Column::Name])
        .into_tuple::<(Option<String>, String)>()
        .one(db)
        .await?
        .ok_or_else(|| Failure::unknown("api.item_not_found"))?;
    if owner.as_deref() != Some(data_id) {
        return Err(Failure::because(StatusCode::FORBIDDEN, elsewhere));
    }
    Ok(name)
}

/// `POST /economy/items`: adds an item, or writes the one whose `id` is sent.
pub async fn save_item(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(Failure::because(WRONG, "api.body_missing"));
    }
    let (columns, price) = Item::read(&body)?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    let before = async {
        match id {
            Some(id) => find(db, &data_id, id, "api.item_not_yours").await.map(Some),
            None => Ok(None),
        }
    };
    // The database takes a name once a server.
    let name = text(body.get("name"));
    let mut twin = search!(Entity => GuildId eq data_id.as_str(), Name eq name);
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    let (before, twins) = tokio::join!(before, twin.count(db));
    let before = before?;
    if twins? > 0 {
        let why = tf("api.item_name_taken", &[name]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let (item, action) = if let Some((id, before)) = id.zip(before) {
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        let transaction = db.begin().await?;
        let item = row.update(&transaction).await?;
        if before != item.name {
            let change = Change {
                from: HashSet::from([before.as_str()]),
                to: Some(&item.name),
            };
            follow(&transaction, &data_id, &change).await?;
        }
        transaction.commit().await?;
        (item, "Modification objet boutique")
    } else {
        let row = ActiveModel {
            id: Set(short_id()),
            guild_id: Set(Some(data_id)),
            ..columns
        };
        (row.insert(db).await?, "Création objet boutique")
    };
    let details = format!("Objet: {} ({}) - Prix: {price}", item.name, item.kind);
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(answer_of("item", item_as_json(&item)))
}

/// `DELETE /economy/items/{item_id}`: the players lose it, and nothing gives
/// it any more.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ItemInPath { item_id }): Path<ItemInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let elsewhere = "api.item_not_yours_to_remove";
    let name = find(db, &data_id, &item_id, elsewhere).await?;
    let transaction = db.begin().await?;
    let wearers = unequipped(|slot| slot.eq(item_id.as_str()))
        .exec(&transaction)
        .await?
        .rows_affected;
    Entity::delete_by_id(item_id.as_str())
        .exec(&transaction)
        .await?;
    let about = listing::Column::ItemId.eq(item_id.as_str());
    let refunded = close_unsellable(&transaction, about).await?;
    let change = Change {
        from: HashSet::from([name.as_str()]),
        to: None,
    };
    let monsters = follow(&transaction, &data_id, &change).await?;
    transaction.commit().await?;
    let lost = refunded.into_iter().map(|listing| Notice {
        listing,
        item_name: Some(name.clone()),
        news: News::BidLost,
    });
    notices::tell(db, &member.guild_id, &data_id, lost.collect());

    let mut details = format!("Objet {name} supprimé.");
    if wearers > 0 {
        details += &format!(" Déséquipé de {wearers} profil(s).");
    }
    if monsters > 0 {
        details += &format!(" Retiré du butin de {monsters} créature(s).");
    }
    let action = "Suppression objet boutique";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(answer_of("success", true))
}
