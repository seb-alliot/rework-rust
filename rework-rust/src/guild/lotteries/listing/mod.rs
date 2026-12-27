//! `GET /lotteries`: the lotteries of the server, with what the form of a new
//! one offers.
mod answers;

pub use answers::{ListedLottery, ListedRequest, ListedWinner, ListingAnswer, ListingCurrency};
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{LOTTERY, PICTURE, WithIdentity, look, stored, with_identity};
use base_cache::scheduled_events;
use base_database::whole_row::whole_row;
use base_discord::rights::bot_rights;
use base_discord_people::present_members::{Known, known_members};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    economy_config as economy, lottery, lottery_entry as entry, lottery_purchase as purchase,
    lottery_winner as winner, rpg_item as item,
};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

const ECONOMY: &str = "economy";
const MOST_SHOWN: u64 = 50;
const USUAL_CURRENCY: &str = "KotboCoins";

/// The lines about members, for each lottery.
type ByLottery<'a, T> = HashMap<&'a str, Vec<WithIdentity<'a, T>>>;

#[derive(Serialize)]
pub struct ListedItem {
    pub id: String,
    pub name: String,
    pub emoji: String,
    pub rarity: String,
}

/// The items an offer or a prize may be made of: those of the server, and
/// those the game ships with.
async fn items(db: &ADb, data_id: &str) -> Result<Vec<ListedItem>, DbErr> {
    let items: Vec<(String, String, String, String)> = item::Entity::find()
        .select_only()
        .columns([
            item::Column::Id,
            item::Column::Name,
            item::Column::Emoji,
            item::Column::Rarity,
        ])
        .filter(
            Condition::any()
                .add(item::Column::GuildId.is_null())
                .add(item::Column::GuildId.eq(data_id)),
        )
        .order_by_asc(item::Column::Name)
        .into_tuple()
        .all(db)
        .await?;
    Ok(items
        .into_iter()
        .map(|(id, name, emoji, rarity)| ListedItem {
            id,
            name,
            emoji,
            rarity,
        })
        .collect())
}

/// What the lotteries shown gathered: their winners, how many play, the
/// purchases to pay back and those waiting for the staff.
struct Gathered {
    winners: Vec<winner::Model>,
    players: HashMap<String, i64>,
    unrefunded: HashMap<String, i64>,
    requests: Vec<purchase::Model>,
}

impl Gathered {
    async fn of(db: &ADb, lotteries: &[lottery::Model]) -> Result<Self, DbErr> {
        let all = lotteries.iter().map(|lottery| lottery.id.as_str());
        let those = |status: &'static str| {
            lotteries
                .iter()
                .filter(move |lottery| lottery.status == status)
                .map(|lottery| lottery.id.as_str())
        };
        let winners = winner::Entity::find()
            .filter(winner::Column::LotteryId.is_in(all.clone()))
            .order_by_asc(winner::Column::Rank)
            .all(db);
        let players = entry::Entity::find()
            .select_only()
            .column(entry::Column::LotteryId)
            .column_as(entry::Column::Id.count(), "players")
            .filter(entry::Column::LotteryId.is_in(all))
            .filter(entry::Column::Tickets.gt(0))
            .group_by(entry::Column::LotteryId)
            .into_tuple::<(String, i64)>()
            .all(db);
        let unrefunded = purchase::Entity::find()
            .select_only()
            .column(purchase::Column::LotteryId)
            .column_as(purchase::Column::Id.count(), "unrefunded")
            .filter(purchase::Column::LotteryId.is_in(those("CANCELLED")))
            .filter(purchase::Column::Status.eq("PAID"))
            .filter(purchase::Column::RefundedAt.is_null())
            .group_by(purchase::Column::LotteryId)
            .into_tuple::<(String, i64)>()
            .all(db);
        let requests = purchase::Entity::find()
            .filter(purchase::Column::LotteryId.is_in(those("OPEN")))
            .filter(purchase::Column::Status.eq("PENDING"))
            .order_by_asc(purchase::Column::CreatedAt)
            .all(db);
        let (winners, players, unrefunded, requests) =
            tokio::try_join!(winners, players, unrefunded, requests)?;
        Ok(Self {
            winners,
            players: players.into_iter().collect(),
            unrefunded: unrefunded.into_iter().collect(),
            requests,
        })
    }

    /// The winners of each lottery.
    fn winners_of<'a>(
        &'a self,
        known: &'a HashMap<String, Known>,
    ) -> ByLottery<'a, ListedWinner<'a>> {
        let mut winners_of = ByLottery::new();
        for winner in &self.winners {
            let line = ListedWinner {
                id: &winner.id,
                rank: winner.rank,
                prize: stored::prize(&winner.prize),
                paid_at: winner.paid_at.as_ref().map(iso_date),
                failure: winner.failure.as_deref(),
                attempts: winner.attempts,
            };
            let line = with_identity(line, &winner.user_id, known);
            winners_of.entry(&winner.lottery_id).or_default().push(line);
        }
        winners_of
    }

    /// The requests of each lottery.
    fn requests_of<'a>(
        &'a self,
        known: &'a HashMap<String, Known>,
    ) -> ByLottery<'a, ListedRequest<'a>> {
        let mut requests_of = ByLottery::new();
        for asked in &self.requests {
            let line = ListedRequest {
                id: &asked.id,
                tickets: asked.tickets,
                offer: stored::offer(&asked.offer),
                created_at: iso_date(&asked.created_at),
            };
            let line = with_identity(line, &asked.user_id, known);
            requests_of.entry(&asked.lottery_id).or_default().push(line);
        }
        requests_of
    }
}

/// Where the announcement is on Discord, once published.
pub(super) fn message_url(guild_id: &str, lottery: &lottery::Model) -> Option<String> {
    let channel_id = lottery.channel_id.as_deref().filter(|id| !id.is_empty())?;
    let message_id = lottery.message_id.as_deref().filter(|id| !id.is_empty())?;
    Some(format!(
        "https://discord.com/channels/{guild_id}/{channel_id}/{message_id}"
    ))
}

/// `GET /lotteries`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = Sections::of(db, &member, LOTTERY).await?;
    if !member.access.can_manage_settings() && !sections.rights(LOTTERY).can_view {
        return Err(sections::closed(LOTTERY));
    }
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let lotteries = lottery::Entity::find()
        .filter(lottery::Column::GuildId.eq(data_id.as_str()))
        .order_by_desc(lottery::Column::CreatedAt)
        .limit(MOST_SHOWN)
        .all(db);
    let currency = economy::Entity::find_by_id(data_id.clone())
        .select_only()
        .columns([
            economy::Column::RpgEnabled,
            economy::Column::CurrencyName,
            economy::Column::CurrencyEmoji,
        ])
        .into_tuple::<(bool, String, String)>()
        .one(db);
    let (lotteries, items, currency) = tokio::try_join!(lotteries, items(db, &data_id), currency)?;
    let events: Vec<&str> = lotteries
        .iter()
        .filter_map(|lottery| lottery.discord_event_id.as_deref())
        .collect();
    let (gathered, interested, bot) = tokio::join!(
        Gathered::of(db, &lotteries),
        scheduled_events::interested(&engine, guild_id, &events),
        bot_rights::on_server(guild_id),
    );
    let gathered = gathered?;

    let user_ids: HashSet<&str> = gathered
        .winners
        .iter()
        .map(|winner| winner.user_id.as_str())
        .chain(gathered.requests.iter().map(|asked| asked.user_id.as_str()))
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;
    let mut winners_of = gathered.winners_of(&known);
    let mut requests_of = gathered.requests_of(&known);

    let shown = lotteries
        .iter()
        .map(|lottery| {
            let id = lottery.id.as_str();
            let event = lottery.discord_event_id.as_deref().unwrap_or_default();
            let mut row = whole_row(lottery);
            row["offers"] = json!(stored::offers(&lottery.offers));
            row["prizes"] = json!(stored::prizes(&lottery.prizes));
            row["appearance"] = json!(look::appearance(&lottery.appearance));
            ListedLottery {
                row,
                message_url: message_url(guild_id, lottery),
                participants: gathered.players.get(id).copied().unwrap_or(0),
                interested: interested.get(event).copied(),
                unrefunded_purchases: gathered.unrefunded.get(id).copied().unwrap_or(0),
                winners: winners_of.remove(id).unwrap_or_default(),
                requests: requests_of.remove(id).unwrap_or_default(),
            }
        })
        .collect();
    let has_economy = sections.runs(ECONOMY);
    let (has_game, name, emoji) =
        currency.unwrap_or_else(|| (false, USUAL_CURRENCY.to_string(), String::new()));
    Ok(Json(ListingAnswer {
        lotteries: shown,
        items,
        economy_enabled: has_economy,
        rpg_enabled: has_economy && has_game,
        currency: ListingCurrency { name, emoji },
        bot_role_access: bot.as_ref().map(|bot| bot.over_roles()),
        can_create_events: bot.as_ref().and_then(|bot| bot.can_create_events),
    })
    .into_response())
}
