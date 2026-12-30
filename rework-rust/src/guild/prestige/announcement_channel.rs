//! `POST /ranked/announce-channel`: the channel the tiers are announced in, made and
//! picked in one click.
use runique::prelude::serde_json::json;
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t};

use super::{Doing, change_settings, enter};
use base_database::ranked_settings;
use base_discord::server_content::server;
use base_web::response::Failure;
use entities_progression::ranked_config;
use guild_core::{
    access::Own,
    announcement_channel::{self, Wanted},
    journal,
    network::data_server_of,
    provisioning::{UnderWay, check_not_in_a_row},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelAnswer {
    pub channel_id: String,
    pub name: String,
    pub created: bool,
}

pub async fn make(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member, Doing::Writing).await?;
    check_not_in_a_row(&member)?;
    if server::server(guild_id).await?.is_none() {
        let why = t("api.ticket_setup_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let key = format!("{guild_id}:rankedAnnounceChannel");
    let Some(_under_way) = UnderWay::start(&key) else {
        let why = t("api.channel_being_made");
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why));
    };

    let data_id = data_server_of(db, guild_id, ranked_config::Entity).await;
    let settings = ranked_settings::settings(db, &data_id).await?;
    let known = settings.and_then(|settings| settings.announce_channel_id);
    let wanted = Wanted {
        name: "bot.setup_channel_ranked",
        reason: "bot.setup_reason_ranked",
    };
    let channel =
        announcement_channel::keep_or_make(&engine, &member, &key, known.as_deref(), wanted)
            .await?;
    if channel.created {
        // Saved at once: a channel nothing names would stay there for good.
        let picked = json!({ "announceChannelId": channel.id });
        let transaction = db.begin().await?;
        change_settings::write(&transaction, guild_id, &data_id, &picked).await?;
        transaction.commit().await?;
        change_settings::forget_ranking(&engine, guild_id, &data_id).await;
        announcement_channel::pause(&engine, &member, &key).await;
        let entry = journal::Entry {
            module: "Prestige",
            action: "Création du salon d'annonce du prestige",
            details: &format!("Salon créé : #{}", channel.name),
            kind: "Manuel",
            channel_id: Some(&channel.id),
        };
        journal::note(db, &member, entry).await;
    }
    Ok(Json(ChannelAnswer {
        channel_id: channel.id,
        name: channel.name,
        created: channel.created,
    })
    .into_response())
}
