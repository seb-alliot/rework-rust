//! `POST /economy/reset`: `{ component }`, puts a part of the game of a server
//! back as it was the first day, or all of it.
use runique::{
    prelude::*,
    sea_orm::{QueryTrait, TransactionTrait},
};

use super::difficulty_scale::USUAL;
use crate::{
    enter,
    formulaires::Reset,
    many_rows::unequipped,
    marketplace::{
        MARKET_BLOCK,
        closing::{close_all, close_unsellable},
        notices::{self, News, Notice},
    },
    objects::item_references::{Change, follow_in_recipes, follow_in_rewards},
    people::title_changes::forget_in_journeys,
    record_write,
};
use base_bot::told::after_write::tell_site;
use base_database::db::now;
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use entities_games::{
    economy_config as config, rpg_fish as fish, rpg_fish_book_reward as book, rpg_guild as team,
    rpg_inventory_item as owned, rpg_item as item, rpg_monster as monster, rpg_profile as player,
    rpg_quest as quest, rpg_raid as raid, rpg_raid_boss as raid_boss, rpg_title as title,
};
use entities_progression::member_level;
use entities_settings::marketplace_listing as listing;
use guild_core::{access::InGuild, network::data_server_of};

/// A database takes so many values in a statement and no more.
const ROWS_AT_ONCE: usize = 1_000;

/// Removes the rows of the server from a table naming it in `guild_id`.
async fn clear<E: EntityTrait>(
    db: &impl ConnectionTrait,
    guild_id: E::Column,
    data_id: &str,
) -> Result<(), DbErr> {
    E::delete_many()
        .filter(guild_id.eq(data_id))
        .exec(db)
        .await?;
    Ok(())
}

/// The settings, written again with their defaults. Alone, the difficulties
/// stay: they tell how the monsters and the prices were rewritten, and
/// choosing one again would multiply them twice.
async fn reset_settings(
    db: &impl ConnectionTrait,
    data_id: &str,
    is_whole: bool,
) -> Result<(), DbErr> {
    let before = if is_whole {
        None
    } else {
        config::Entity::find_by_id(data_id)
            .select_only()
            .columns([
                config::Column::BossDifficulty,
                config::Column::MonsterDifficulty,
                config::Column::ShopDifficulty,
            ])
            .into_tuple::<(String, String, String)>()
            .one(db)
            .await?
    };
    clear::<config::Entity>(db, config::Column::GuildId, data_id).await?;
    let mut row = config::ActiveModel {
        guild_id: Set(data_id.to_string()),
        ..Default::default()
    };
    if let Some((of_bosses, of_monsters, of_shop)) = before {
        row.boss_difficulty = Set(of_bosses);
        row.monster_difficulty = Set(of_monsters);
        row.shop_difficulty = Set(of_shop);
    }
    row.insert(db).await?;
    Ok(())
}

/// The items of the server. What names them forgets them, unless it goes too. Gives what
/// to tell the members who had made a bid on one.
async fn reset_items(
    db: &impl ConnectionTrait,
    data_id: &str,
    is_whole: bool,
) -> Result<Vec<Notice>, DbErr> {
    let items: Vec<(String, String)> = search!(item::Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([item::Column::Id, item::Column::Name])
        .into_tuple()
        .all(db)
        .await?;
    let of_server = item::Entity::find()
        .select_only()
        .column(item::Column::Id)
        .filter(item::Column::GuildId.eq(data_id))
        .into_query();
    unequipped(|slot| slot.in_subquery(of_server.clone()))
        .filter(player::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    let refunded = close_unsellable(db, listing::Column::ItemId.in_subquery(of_server)).await?;
    let names: HashMap<&str, &String> =
        items.iter().map(|(id, name)| (id.as_str(), name)).collect();
    let lost = refunded.into_iter().map(|listing| Notice {
        item_name: names
            .get(listing.item_id.as_str())
            .map(|name| name.to_string()),
        listing,
        news: News::BidLost,
    });
    let lost = lost.collect();
    clear::<item::Entity>(db, item::Column::GuildId, data_id).await?;
    if is_whole {
        return Ok(lost);
    }
    if !items.is_empty() {
        let change = Change {
            from: items.iter().map(|(_, name)| name.as_str()).collect(),
            to: None,
        };
        follow_in_rewards(db, data_id, &change).await?;
        follow_in_recipes(db, data_id, &change).await?;
    }
    config::Entity::update_many()
        .col_expr(config::Column::ShopDifficulty, Expr::value(USUAL))
        .filter(config::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    Ok(lost)
}

/// The monsters of the server: the shipped ones come back by themselves.
async fn reset_bestiary(db: &impl ConnectionTrait, data_id: &str) -> Result<(), DbErr> {
    clear::<monster::Entity>(db, monster::Column::GuildId, data_id).await?;
    config::Entity::update_many()
        .col_expr(config::Column::BossDifficulty, Expr::value(USUAL))
        .col_expr(config::Column::MonsterDifficulty, Expr::value(USUAL))
        .filter(config::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    Ok(())
}

/// The titles of the server. The database takes them back everywhere but from
/// the journeys, which keep them in JSON.
async fn reset_titles(db: &impl ConnectionTrait, data_id: &str) -> Result<(), DbErr> {
    let titles = search!(title::Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .column(title::Column::Id)
        .into_tuple::<String>()
        .all(db)
        .await?;
    if titles.is_empty() {
        return Ok(());
    }
    let titles: HashSet<String> = titles.into_iter().collect();
    forget_in_journeys(db, data_id, |given| titles.contains(given)).await?;
    clear::<title::Entity>(db, title::Column::GuildId, data_id).await
}

/// The coins every level up to `level` gave: twenty times its number each.
// Bot: levelingService.ts, `totalLevelUpCoins`.
fn coins_of_levels(level: i32) -> i64 {
    let level = i64::from(level);
    10 * level * (level + 1)
}

/// The players. The coins earned by climbing the levels of the server come
/// from its activity, not from the game: they are given back. How many
/// players get some, and the coins.
async fn reset_players(
    db: &impl ConnectionTrait,
    data_id: &str,
    level_data_id: &str,
) -> Result<(u64, i64), DbErr> {
    let of_server = player::Entity::find()
        .select_only()
        .column(player::Column::Id)
        .filter(player::Column::GuildId.eq(data_id))
        .into_query();
    owned::Entity::delete_many()
        .filter(owned::Column::RpgProfileId.in_subquery(of_server))
        .exec(db)
        .await?;
    clear::<player::Entity>(db, player::Column::GuildId, data_id).await?;

    let climbed: Vec<(String, i32)> = search!(member_level::Entity =>
        GuildId eq level_data_id, Level gt 0)
    .into_select()
    .select_only()
    .columns([member_level::Column::UserId, member_level::Column::Level])
    .into_tuple()
    .all(db)
    .await?;
    let (mut players, mut coins) = (0, 0);
    for some in climbed.chunks(ROWS_AT_ONCE) {
        let rows = some.iter().map(|(user_id, level)| {
            let earned = coins_of_levels(*level);
            coins += earned;
            player::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(data_id.to_string()),
                user_id: Set(user_id.clone()),
                balance: Set(i32::try_from(earned).unwrap_or(i32::MAX)),
                last_energy_tick: Set(Some(now())),
                created_at: Set(now()),
                updated_at: Set(now()),
                ..Default::default()
            }
        });
        let rows: Vec<player::ActiveModel> = rows.collect();
        let added = player::Entity::insert_many(rows)
            .on_conflict_do_nothing_on([player::Column::GuildId, player::Column::UserId])
            .exec_without_returning(db)
            .await?;
        if let runique::sea_orm::TryInsertResult::Inserted(added) = added {
            players += added;
        }
    }
    Ok((players, coins))
}

/// What the players keep of what they had: the coins of their levels.
pub struct Restored {
    pub players: u64,
    pub coins: i64,
}

/// Starting the game over, from the dashboard or from Discord.
pub trait StartsOver {
    /// Puts `part`, one of those [`Reset`] knows, back as it was the first day. All of it
    /// or nothing: what fails leaves the game as it was.
    fn start_over(
        &self,
        guild_id: &str,
        part: &str,
    ) -> impl Future<Output = Result<Restored, DbErr>> + Send;
}

impl StartsOver for AEngine {
    async fn start_over(&self, guild_id: &str, part: &str) -> Result<Restored, DbErr> {
        let db = &self.db;
        let data_id = data_server_of(db, guild_id, player::Entity).await;
        let data_id = data_id.as_str();
        let level_data_id = data_server_of(db, guild_id, member_level::Entity).await;
        let is_whole = part == "all";
        let includes = |other: &str| is_whole || part == other;

        let transaction = db.begin().await?;
        let lost_bids = if includes("items") {
            reset_items(&transaction, data_id, is_whole).await?
        } else {
            Vec::new()
        };
        if includes("guilds") {
            clear::<team::Entity>(&transaction, team::Column::GuildId, data_id).await?;
        }
        if is_whole {
            clear::<raid::Entity>(&transaction, raid::Column::GuildId, data_id).await?;
            clear::<raid_boss::Entity>(&transaction, raid_boss::Column::GuildId, data_id).await?;
            clear::<quest::Entity>(&transaction, quest::Column::GuildId, data_id).await?;
            clear::<fish::Entity>(&transaction, fish::Column::GuildId, data_id).await?;
            clear::<book::Entity>(&transaction, book::Column::GuildId, data_id).await?;
        }
        if includes("bestiary") {
            reset_bestiary(&transaction, data_id).await?;
        }
        if includes("titles") {
            reset_titles(&transaction, data_id).await?;
        }
        let (players, coins) = if includes("profiles") {
            close_all(&transaction, data_id).await?;
            reset_players(&transaction, data_id, &level_data_id).await?
        } else {
            (0, 0)
        };
        if includes("config") {
            reset_settings(&transaction, data_id, is_whole).await?;
        }
        transaction.commit().await?;
        if includes("profiles") {
            tell_site(guild_id, MARKET_BLOCK);
        }
        notices::tell(db, guild_id, data_id, lost_bids);
        Ok(Restored { players, coins })
    }
}

/// `POST /economy/reset`.
pub async fn reset_game(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let (part, label) = Reset::read(&body)?;
    let Restored { players, coins } = engine.start_over(&member.guild_id, part).await?;

    let mut details = format!("Composant réinitialisé : {label}");
    if players > 0 {
        details += &format!(" - {coins} pièces de niveau restituées à {players} membre(s)");
    }
    let action = "Réinitialisation Économie/RPG";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(answer_of("success", true))
}
