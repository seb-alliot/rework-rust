//! `server_template_refs`: what Kotbo already made on the server or was shown there, by
//! its key in the plan. It is what keeps a channel from being made twice.
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use entities_servers::guild::{ActiveModel, Column, Entity};
use guild_core::{hold_server, save};

pub type KnownIds = HashMap<String, String>;

pub fn read(kept: Option<&Value>) -> KnownIds {
    let kept = kept.and_then(Value::as_object).into_iter().flatten();
    kept.filter_map(|(key, id)| Some((key.clone(), id.as_str()?.to_string())))
        .collect()
}

/// Adds the `id` of the item `key` to what is kept. The channel or the role is already
/// there: a failure only costs the next setup its trace, so it is logged.
pub async fn remember(db: &ADb, guild_id: &str, key: &str, id: &str) {
    let added = KnownIds::from([(key.to_string(), id.to_string())]);
    if let Err(error) = remember_all(db, guild_id, &added).await {
        tracing::warn!(%error, guild_id, key, "trace de la mise en place non écrite");
    }
}

/// Adds these to what is kept, the others staying.
pub async fn remember_all(db: &ADb, guild_id: &str, added: &KnownIds) -> Result<(), DbErr> {
    if added.is_empty() {
        return Ok(());
    }
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let kept = Entity::find_by_id(guild_id)
        .select_only()
        .column(Column::ServerTemplateRefs)
        .into_tuple::<Option<Value>>()
        .one(&transaction)
        .await?;
    let mut known = read(kept.flatten().as_ref());
    known.extend(added.clone());
    let changes = ActiveModel {
        server_template_refs: Set(Some(written(&known))),
        ..Default::default()
    };
    save(&transaction, guild_id, changes).await?;
    transaction.commit().await
}

fn written(known: &KnownIds) -> Value {
    let kept = known
        .iter()
        .map(|(key, id)| (key.clone(), Value::from(id.as_str())));
    Value::Object(kept.collect())
}
