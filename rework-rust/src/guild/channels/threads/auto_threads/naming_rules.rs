//! The rules that name the threads of a configuration, changed while its row is
//! held: two members saving at once come one after the other, and neither loses
//! what the other did.
//!
//! The rules of a draft are kept with it: their patterns are checked once all of it is
//! saved.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};
use tokio::sync::OwnedMutexGuard;

use super::{
    ActiveModel, Entity, Model, changed,
    sent_configuration::{MOST_RULES, naming_rule, refused, unread_naming_rule},
};
use crate::threads::{
    thread_drafts::{self, HeldDraft, Making, is_draft},
    thread_rows,
};
use base_web::response::Failure;
use guild_core::access::InGuild;

/// A configuration nobody else changes until it is saved. Dropped, it is let go as
/// it was.
pub enum HeldConfig {
    Saved {
        transaction: DatabaseTransaction,
        config: Box<Model>,
        /// Nobody saves it whole meanwhile.
        turn: OwnedMutexGuard<()>,
    },
    Draft(HeldDraft),
}

/// Holds the configuration `id` of the member's server, or their draft of one.
pub async fn hold_configuration(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
) -> Result<HeldConfig, Failure> {
    if is_draft(id) {
        let held = thread_drafts::hold_draft(engine, member, Making::Rules, id).await?;
        return Ok(HeldConfig::Draft(held));
    }
    let turn = thread_rows::wait_for_turn(&member.guild_id, id).await;
    let transaction = engine.db.begin().await?;
    let config = search!(Entity => Id eq id, GuildId eq member.guild_id.as_str())
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?
        .ok_or_else(|| {
            let why = t("api.auto_thread_config_not_found");
            Failure::refused(StatusCode::NOT_FOUND, &why)
        })?;
    Ok(HeldConfig::Saved {
        transaction,
        config: Box::new(config),
        turn,
    })
}

impl HeldConfig {
    pub fn rules(&self) -> Vec<Value> {
        match self {
            Self::Saved { config, .. } => rules_of(config),
            Self::Draft(held) => held.draft.rows.clone(),
        }
    }

    /// Gives the rules as they are then kept. The journal waits for the configuration
    /// to be saved.
    pub async fn save(
        self,
        engine: &AEngine,
        member: &InGuild,
        rules: Vec<Value>,
    ) -> Result<Vec<Value>, Failure> {
        if rules.len() > MOST_RULES {
            return Err(refused("naming_rules_too_many"));
        }
        let (transaction, config, _turn) = match self {
            Self::Saved {
                transaction,
                config,
                turn,
            } => (transaction, config, turn),
            Self::Draft(mut held) => {
                held.draft.rows = rules.iter().map(drafted).collect::<Result<_, _>>()?;
                return held.save().await.map(|draft| draft.rows);
            }
        };
        let rules = rules.iter().map(naming_rule);
        let rules = rules.collect::<Result<Vec<_>, _>>().map_err(refused)?;
        let before = rules_of(&config);
        if rules == before {
            return Ok(rules);
        }
        thread_rows::keep_saved(engine, &member.guild_id, &config.id, &before).await?;
        let changes = ActiveModel {
            id: Set(config.id),
            naming_rules: Set(Some(Value::Array(rules.clone()))),
            ..Default::default()
        };
        changes.update(&transaction).await?;
        transaction.commit().await?;

        changed(engine, &member.guild_id).await;
        Ok(rules)
    }
}

fn rules_of(config: &Model) -> Vec<Value> {
    let rules = config.naming_rules.as_ref().and_then(Value::as_array);
    rules.cloned().unwrap_or_default()
}

/// A rule of a draft has an id until it is saved: two that hold the same are told
/// apart once one of them changes.
fn drafted(rule: &Value) -> Result<Value, Failure> {
    let id = rule["id"].as_str().map(str::to_string);
    let mut rule = unread_naming_rule(rule).map_err(refused)?;
    rule["id"] = id.unwrap_or_else(thread_drafts::new_id).into();
    Ok(rule)
}
