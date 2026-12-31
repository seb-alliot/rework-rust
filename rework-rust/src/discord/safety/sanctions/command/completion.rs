//! What completes `/sanction tableau`: the tables of the server, and the levels of one.
use runique::{chrono::TimeDelta, prelude::tracing};

use discord_shared::{
    checks::failures::Failed,
    sending::calls::{CommandCall, SuggestedNumber, Suggestion},
};
use entities_sanctions::sanction_table;
use guild_core::network::data_server_of;
use guild_moderation::{
    applied_sanctions::duration,
    repeat_offences::{
        next_tier::named,
        tables::{ShownTable, ShownTier, all_tables},
    },
};

use crate::wording;

pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let Some((option, typed)) = call.typed() else {
        return Ok(());
    };
    let typed = typed.to_lowercase();
    let tables = tables_of(call).await;
    if option == "bypass" {
        let table = call.text("nom").and_then(|name| named(tables, name));
        let tiers = table.map(|table| table.tiers).unwrap_or_default();
        let levels: Vec<SuggestedNumber> = tiers
            .iter()
            .map(|tier| level(call, tier))
            .filter(|level| level.name.to_lowercase().contains(&typed))
            .collect();
        return call.suggest_numbers(&levels).await;
    }
    let names: Vec<Suggestion> = tables
        .into_iter()
        .filter(|table| table.name.to_lowercase().contains(&typed))
        .map(|table| Suggestion {
            name: table.name.clone(),
            value: table.name,
        })
        .collect();
    call.suggest(&names).await
}

/// None when they can't be read: the member can still type the name.
async fn tables_of(call: &CommandCall) -> Vec<ShownTable> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Vec::new();
    };
    let db = &call.engine.db;
    let data_id = data_server_of(db, guild_id, sanction_table::Entity).await;
    all_tables(db, &data_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "tableaux de sanctions non lus");
        Vec::new()
    })
}

/// `T2 - Timeout (1 heure)`.
fn level(call: &CommandCall, tier: &ShownTier) -> SuggestedNumber {
    let action = wording::tier(tier.action.db_value(), tier.weight, call.lang);
    let lasts = tier.duration_seconds.filter(|seconds| *seconds != 0);
    let lasts = lasts.map_or_else(String::new, |seconds| {
        let lasts = TimeDelta::seconds(i64::from(seconds));
        format!(" ({})", duration::in_full(lasts, call.lang))
    });
    SuggestedNumber {
        name: format!("T{} - {action}{lasts}", tier.level),
        value: i64::from(tier.level),
    }
}
