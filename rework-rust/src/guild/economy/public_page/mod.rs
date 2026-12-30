//! `GET /api/public/guilds/{guild_id}/rpg`: the game of a server as its public
//! page shows it to anyone: the raid, the quests of the clans, and who went the
//! furthest alone.
mod answers;
mod clan_quests;
mod people;
mod raids;
mod solo;

use runique::prelude::*;

use self::{
    answers::{Closed, Game, ShownClan},
    clan_quests::ClanQuests,
    people::Clans,
    raids::Raids,
    solo::Solo,
};
use base_database::db::read_column;
use base_redis::shared_with_bot::{keep_text, kept_text};
use base_web::{
    limits::rate_limiter,
    request::{GuildInPath, VisitorIp},
    response::{Failure, json_text, written},
};
use entities_games::economy_config::{Column as Setting, Entity as Settings};
use entities_servers::guild;
use guild_core::{
    network::{data_server, data_server_of},
    public_page::{admit, key_in_language, known_id, shown_server},
};

/// A visitor reads the page 60 times a minute at most.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

/// The bars move while a raid is open: thirty seconds late is hardly seen.
const SECONDS_KEPT: u64 = 30;
const KEPT: [(&str, &str); 1] = [("cache-control", "public, max-age=30")];

pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let guild_id = known_id(guild_id)?;
    admit(&READS, &visitor, "api.too_many_requests_later")?;
    let answer = Box::pin(game(&engine, &guild_id)).await?;
    Ok((KEPT, json_text(answer)).into_response())
}

/// What a part of the page shows. One that can't be read is left empty: the
/// raid is still worth showing without the quests, and the other way round.
fn or_left_out<T: Default>(part: Result<T, DbErr>, guild_id: &str, name: &str) -> T {
    part.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, part = name, "partie de la page publique du RPG illisible");
        T::default()
    })
}

/// Whether the game and its raids are on; `None` without settings.
async fn switches(db: &ADb, data_id: &str) -> Result<Option<(bool, bool)>, DbErr> {
    Settings::find_by_id(data_id)
        .select_only()
        .columns([Setting::Enabled, Setting::RaidEnabled])
        .into_tuple()
        .one(db)
        .await
}

/// The page as JSON, the same for every visitor: kept for a moment, under the
/// key any gain of points of a clan empties.
pub async fn game(engine: &AEngine, guild_id: &str) -> Result<String, Failure> {
    let key = key_in_language(format!("guild:{guild_id}:public-rpg"));
    if let Some(kept) = kept_text(engine, &key).await {
        return Ok(kept);
    }
    let db = &engine.db;
    // Read first: `data_server` keeps every id it is asked, and anyone may send any.
    let owner = (guild::Column::Id, guild_id);
    let clans_enabled =
        read_column::<guild::Entity, bool>(db, guild::Column::ClansEnabled, owner).await?;
    let Some(clans_enabled) = clans_enabled else {
        return written(&Closed::of(shown_server(guild_id).await));
    };
    let data_id = data_server_of(db, guild_id, Settings).await;
    let data_id = data_id.as_str();
    let Some((true, raid_enabled)) = switches(db, data_id).await? else {
        return written(&Closed::of(shown_server(guild_id).await));
    };

    let clans = async {
        if clans_enabled {
            let clan_data_id = data_server(db, guild_id).await;
            Clans::read(engine, guild_id, &clan_data_id).await
        } else {
            Ok(Clans::default())
        }
    };
    let quests = async {
        if clans_enabled {
            or_left_out(ClanQuests::read(db, data_id).await, guild_id, "quêtes")
        } else {
            ClanQuests::default()
        }
    };
    let raids = async {
        if raid_enabled {
            let raids = Raids::read(db, guild_id, data_id).await;
            or_left_out(raids, guild_id, "raid")
        } else {
            Raids::default()
        }
    };
    let solo = async { or_left_out(Solo::read(db, guild_id, data_id).await, guild_id, "solo") };
    let (server, clans, quests, raids, solo) =
        tokio::join!(shown_server(guild_id), clans, quests, raids, solo);
    let clans = clans?;

    let shown = clans.all.iter().map(|clan| ShownClan {
        id: &clan.id,
        name: &clan.name,
        role_color: clans.color_of(clan),
        member_count: clans.size_of(clan),
        raid: raids.of_clan(&clan.id),
        quests: quests.of_clan(&clan.id),
    });
    let page = written(&Game {
        server,
        enabled: true,
        clans_enabled,
        solo,
        raid: raids.shown(),
        clans: shown.collect(),
        quests: quests.shown(),
        raid_recap: raids.recap,
    })?;
    keep_text(engine, &key, &page, SECONDS_KEPT).await;
    Ok(page)
}
