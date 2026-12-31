//! Someone the cell follows was just punished: the moderator is asked in private to see
//! with the cell, and who follows the case is told. Nothing of the case leaves.
// Bot: events/wellbeingWatch.ts, `onSanctionApplied`.
use base_discord::server_content::server;
use discord_shared::{checks::failures::Failed, module::Request};
use entities_support::wellbeing_case as case;
use guild_wellbeing::{
    alerts::{self, Alert, SANCTION_SIGNAL},
    cases::{Author, note_alone},
};
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::config_of;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sanction {
    target_id: String,
    moderator_id: String,
    moderator_tag: String,
    #[serde(rename = "type")]
    kind: String,
}

pub async fn on_sanction(request: &Request) -> Result<Value, Failed> {
    let sanction = Sanction::deserialize(&request.body)
        .map_err(|_| Failed::Undelivered("sanction illisible"))?;
    let (db, guild_id) = (&request.engine.db, request.guild_id.as_str());
    let config = config_of(db, guild_id).await?;
    let Some(config) = config.filter(|config| config.enabled && config.sanction_signal) else {
        return Ok(json!({}));
    };
    let cases = search!(case::Entity =>
        GuildId eq guild_id,
        SubjectUserId eq sanction.target_id.as_str(),
        DeletedAt isnull,
        Status ne "CLOSED")
    .into_select()
    .select_only()
    .columns([case::Column::Id, case::Column::AssigneeId])
    .into_tuple::<(String, Option<String>)>()
    .all(db)
    .await?;
    if cases.is_empty() {
        return Ok(json!({}));
    }

    let moderator_id = sanction.moderator_id.as_str();
    let author = Author {
        id: Some(moderator_id),
        name: Some(sanction.moderator_tag.as_str())
            .filter(|tag| !tag.is_empty())
            .unwrap_or(moderator_id),
    };
    for (case_id, _) in &cases {
        note_alone(db, author, case_id, ("SANCTION", Some(&sanction.kind))).await?;
    }
    // Nobody to tell for a sanction of the bot itself.
    if !moderator_id.is_empty()
        && moderator_id != server::bot_id().await?
        && moderator_id != sanction.target_id
    {
        let text = alerts::text_of("watch_sanction_moderator", &[]);
        alerts::send_to(db, guild_id, vec![moderator_id.to_owned()], text);
    }
    let actor = alerts::mention(moderator_id);
    let alert = Alert {
        event: SANCTION_SIGNAL,
        actor_id: moderator_id,
        text: alerts::text_of("alert_sanction_signal", &[("actor", &actor)]),
        also_told: cases.into_iter().filter_map(|(_, id)| id).collect(),
    };
    alerts::send(db, &config, alert);
    Ok(json!({}))
}
