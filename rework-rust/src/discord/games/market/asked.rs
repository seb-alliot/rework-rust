//! What the TypeScript bot asks: a purchase on the site, and the items or the players it
//! deleted.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
};

use discord_shared::{checks::failures::Failed, language::said_with, module::Request};
use entities_games::economy_config;
use guild_adventures::auction_house::{buy, close_after_reset, close_of_deleted};
use guild_core::network::data_server_of;
use guild_progression::{game_settings, players::Member, refusals::Stopped};

fn read<'a, T: Deserialize<'a>>(request: &'a Request) -> Result<T, Failed> {
    T::deserialize(&request.body).map_err(|_| Failed::Undelivered("demande au marché illisible"))
}

async fn data_id_of(request: &Request) -> String {
    let db = &request.engine.db;
    data_server_of(db, &request.guild_id, economy_config::Entity).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Purchase<'a> {
    user_id: &'a str,
    listing_id: &'a str,
    locale: &'a str,
}

/// Answers `refused`, why it couldn't be bought, when it couldn't.
pub async fn buy_from_site(request: &Request) -> Result<Value, Failed> {
    let asked: Purchase<'_> = read(request)?;
    let settings = game_settings::of_server(&request.engine.db, &data_id_of(request).await).await?;
    let buyer = Member {
        engine: &request.engine,
        guild_id: &request.guild_id,
        user_id: asked.user_id,
        settings: &settings,
    };
    match buy(&buyer, asked.listing_id).await {
        Ok(_) => Ok(Value::Null),
        Err(Stopped::Refused(why)) => {
            let lang = Lang::from(asked.locale);
            Ok(json!({ "refused": said_with(lang, why.text, &why.values()) }))
        }
        Err(Stopped::Database(error)) => Err(error.into()),
    }
}

#[derive(Deserialize)]
struct Deleted {
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    name: String,
}

pub async fn close_deleted(request: &Request) -> Result<Value, Failed> {
    let Deleted { items } = read(request)?;
    let names = items.into_iter().map(|item| (item.id, item.name)).collect();
    let (db, data_id) = (&request.engine.db, data_id_of(request).await);
    close_of_deleted(db, &request.guild_id, &data_id, names).await?;
    Ok(Value::Null)
}

pub async fn close_all(request: &Request) -> Result<Value, Failed> {
    let (db, data_id) = (&request.engine.db, data_id_of(request).await);
    close_after_reset(db, &request.guild_id, &data_id).await?;
    Ok(Value::Null)
}
