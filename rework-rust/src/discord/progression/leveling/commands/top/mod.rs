//! `/top`: the ten first by what the economy and the RPG count.
mod players;

use runique::prelude::*;

use super::reason_of;
use base_database::{data_server::data_server_of, db::read_column};
use base_discord::{
    requests::messages::{Embed, Message},
    server_content::server,
};
use base_writing::format::grouped_number;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{embeds, panels::PRIMARY},
    sending::calls::CommandCall,
};
use entities_games::economy_config;
use guild_progression::{characters, coins};
use players::Player;

const USUAL_COIN: &str = "🪙";

/// What the players are ranked by.
#[derive(Clone, Copy)]
enum Kind {
    Coins,
    Rpg,
    Items,
    Monsters,
    Fish,
}

impl Kind {
    fn asked(call: &CommandCall) -> Option<Self> {
        Some(match call.text("type")? {
            "argent" => Self::Coins,
            "rpg" => Self::Rpg,
            "items" => Self::Items,
            "monstres" => Self::Monsters,
            "peche" => Self::Fish,
            _ => return None,
        })
    }

    /// How its texts are named.
    fn name(self) -> &'static str {
        match self {
            Self::Coins => "coins",
            Self::Rpg => "rpg",
            Self::Items => "items",
            Self::Monsters => "monsters",
            Self::Fish => "fish",
        }
    }
}

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        let refusal = Message::text(said(call.lang, "x1_top_guild_only"));
        return call.answer_privately(&refusal).await;
    };
    call.answer_later().await?;

    let lang = call.lang;
    let shown = match ranking(call, guild_id).await {
        Ok(shown) => shown,
        Err(failure) => {
            tracing::error!(%failure, guild_id, "classement /top en échec");
            let reason = reason_of(lang, &failure, "x1_top_load_error");
            embeds::failure(lang, &said(lang, "x1_top_error_title"), reason).await
        }
    };
    call.edit_answer(&Message::embed(shown)).await
}

async fn ranking(call: &CommandCall, guild_id: &str) -> Result<Embed, Failed> {
    let Some(kind) = Kind::asked(call) else {
        return Err(Failed::Undelivered("classement /top inconnu"));
    };
    let (db, lang) = (&call.engine.db, call.lang);
    let data_id = coins::server_of(db, guild_id).await;
    let players = players::ten_first(db, &data_id, kind).await?;
    if players.is_empty() {
        let title = said(lang, "x1_top_empty_title");
        let nobody = said(lang, &format!("x1_top_empty_{}", kind.name()));
        return Ok(embeds::failure(lang, &title, nobody).await);
    }

    let coin = match kind {
        Kind::Coins => coin_of(db, guild_id).await?,
        _ => String::new(),
    };
    let floors = match kind {
        Kind::Rpg | Kind::Monsters => players::tower_floors(db, guild_id, &players).await?,
        _ => None,
    };
    let lines = players.iter().enumerate().map(|(place, player)| {
        let tower = floors.as_ref().map_or_else(String::new, |floors| {
            let floor = floors.get(&player.user_id).copied().unwrap_or(0);
            said_with(
                lang,
                "x1_top_tower_suffix",
                &[("floor", &floor.to_string())],
            )
        });
        line_of(call, kind, place, player, &coin, &tower)
    });
    let lines: Vec<String> = lines.collect();

    let server_name = match server::server(guild_id).await {
        Ok(found) => (*found).as_ref().map(|server| server.name.clone()),
        Err(_) => None,
    };
    let named = server_name.as_deref().unwrap_or_default();
    let title = format!("x1_top_title_{}", kind.name());
    Ok(Embed {
        title: said_with(lang, &title, &[("guild", named)]),
        description: Some(lines.join("\n")),
        color: PRIMARY,
        footer: Some(server_name.unwrap_or_else(|| said(lang, "x1_top_server"))),
        ..Embed::default()
    })
}

async fn coin_of(db: &ADb, guild_id: &str) -> Result<String, DbErr> {
    let settings_id = data_server_of(db, guild_id, economy_config::Entity).await;
    let owner = (economy_config::Column::GuildId, settings_id.as_str());
    let emoji = economy_config::Column::CurrencyEmoji;
    let coin = read_column::<economy_config::Entity, String>(db, emoji, owner).await?;
    Ok(coin.unwrap_or_else(|| USUAL_COIN.to_string()))
}

fn line_of(
    call: &CommandCall,
    kind: Kind,
    place: usize,
    player: &Player,
    coin: &str,
    tower: &str,
) -> String {
    let medal = match place {
        0 => "🥇".to_string(),
        1 => "🥈".to_string(),
        2 => "🥉".to_string(),
        _ => format!("`#{}`", place + 1),
    };
    let count = player.count.to_string();
    let balance = grouped_number(player.count, call.lang.code());
    let needed = characters::xp_to_leave(player.level).to_string();
    let values: [(&str, &str); 13] = [
        ("medal", &medal),
        ("id", &player.user_id),
        ("level", &player.level.to_string()),
        ("balance", &balance),
        ("emoji", coin),
        ("xp", &player.xp.to_string()),
        ("needed", &needed),
        ("attack", &player.attack.to_string()),
        ("defense", &player.defense.to_string()),
        ("count", &count),
        ("kills", &count),
        ("bosses", &player.bosses.to_string()),
        ("tower", tower),
    ];
    said_with(call.lang, &format!("x1_top_line_{}", kind.name()), &values)
}
