//! The young accounts, looked for every hour on the servers that ask for it.
// Bot: crons.ts, `dc-scan`.
use runique::prelude::{serde_json::Value, *};

use discord_shared::{
    checks::failures::Failed,
    server::servers::{is_still_served, runs},
};
use entities_settings::dashboard_feature_config::{Column, Entity};
use guild_members::double_accounts::young_accounts::{USUAL_DAYS, scan_server};

const MODULE: &str = "double_accounts";

pub async fn scan(engine: &AEngine) -> Result<(), Failed> {
    let settings: Vec<(String, Option<Value>)> =
        search!(Entity => FeatureKey eq MODULE, Enabled eq true)
            .into_select()
            .select_only()
            .columns([Column::GuildId, Column::Metadata])
            .into_tuple()
            .all(&engine.db)
            .await?;
    let asking = settings
        .into_iter()
        .filter(|(_, settings)| settings.as_ref().is_some_and(is_asked_for));
    for (guild_id, _) in asking {
        if !is_still_served(&guild_id).await || !runs(engine, &guild_id, MODULE).await? {
            continue;
        }
        match scan_server(engine, &guild_id, USUAL_DAYS).await {
            Ok(scanned) => {
                let young = scanned.young.len();
                tracing::debug!(guild_id, young, "comptes récents cherchés");
            }
            Err(error) => tracing::error!(?error, guild_id, "comptes récents non cherchés"),
        }
    }
    Ok(())
}

/// Whether the page of the double accounts asks for the search; older settings say it
/// beside the workflow.
fn is_asked_for(settings: &Value) -> bool {
    let of = |settings: &Value| settings["autoDetectionEnabled"].as_bool();
    of(&settings["workflowDraft"])
        .or_else(|| of(settings))
        .unwrap_or(false)
}
