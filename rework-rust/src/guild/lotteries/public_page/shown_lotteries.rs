//! The lotteries as their page shows them.
use std::borrow::Cow;

use runique::prelude::Serialize;
use runique::sea_orm::Condition;
use runique::{prelude::*, translation::tf};

use crate::{
    LOTTERY,
    listing::message_url,
    look,
    stored::{self, Prize, Terms},
};
use base_discord::server_content::server;
use base_discord_people::identities::{self, Identity};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_games::{
    economy_config, lottery, lottery_entry as entry, lottery_winner as winner, rpg_item as item,
};
use guild_core::{features, network::data_server_of};

const AVATAR_SIZE: u16 = 128;

const USUAL_SERVER_NAME: &str = "Kotbo Server";

const USUAL_CURRENCY: &str = "KotboCoins";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedServer {
    pub guild_name: String,
    pub guild_icon: Option<String>,
}

/// The name and the icon of the server, as Discord tells them.
pub(super) async fn named(guild_id: &str) -> NamedServer {
    let (name, icon) = identities::of_server(guild_id, AVATAR_SIZE)
        .await
        .unwrap_or_default();
    NamedServer {
        guild_name: if name.is_empty() {
            USUAL_SERVER_NAME.to_string()
        } else {
            name
        },
        guild_icon: icon,
    }
}

/// Whether the lotteries run on the server.
pub(super) async fn runs(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let known = features::of_server_named(db, guild_id).await?;
    Ok(known.is_some_and(|(.., running)| running.get(LOTTERY) == Some(&true)))
}

/// What names the coins, the items and the roles of the lotteries.
#[derive(Serialize)]
pub struct Labels<'a> {
    pub currency: &'a str,
    pub items: &'a [NamedItem],
    pub roles: &'a [NamedRole],
}

#[derive(Serialize)]
pub struct NamedItem {
    pub id: String,
    pub name: String,
    pub emoji: String,
}

#[derive(Serialize)]
pub struct NamedRole {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicLottery<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub status: &'a str,
    pub ends_at: String,
    pub drawn_at: Option<String>,
    pub ticket_count: i32,
    pub max_tickets: Option<i32>,
    pub max_tickets_per_member: i32,
    pub participants: i64,
    pub required_role_ids: &'a [String],
    pub offers: Vec<Terms<'a>>,
    pub prizes: Vec<Prize<'a>>,
    pub image_url: Option<&'a str>,
    pub message_url: Option<String>,
    pub winners: Vec<PublicWinner<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicWinner<'a> {
    pub rank: i32,
    pub user_id: &'a str,
    pub prize: Option<Prize<'a>>,
    pub display_name: Cow<'a, str>,
    pub avatar_url: Option<&'a str>,
}

/// The items and the roles the lotteries name, each once.
fn items_and_roles(rows: &[lottery::Model]) -> (HashSet<&str>, Vec<&str>) {
    let mut item_ids: HashSet<&str> = HashSet::new();
    let mut role_ids: Vec<&str> = Vec::new();
    let mut note_role = |id| {
        if !role_ids.contains(&id) {
            role_ids.push(id);
        }
    };
    for row in rows {
        for offer in stored::offers(&row.offers) {
            if let Terms::Item { item_id, .. } = offer.terms {
                item_ids.insert(item_id);
            }
        }
        for role_id in row.required_role_ids.iter().flatten() {
            note_role(role_id.as_str());
        }
        for prize in stored::prizes(&row.prizes) {
            match prize {
                Prize::Item { item_id, .. } => {
                    item_ids.insert(item_id);
                }
                Prize::Role { role_id } => note_role(role_id),
                _ => {}
            }
        }
    }
    (item_ids, role_ids)
}

/// The names of the items. One deleted since, or unreadable items, only leave
/// names out.
async fn named_items(db: &ADb, data_id: &str, item_ids: HashSet<&str>) -> Vec<NamedItem> {
    if item_ids.is_empty() {
        return Vec::new();
    }
    let whose = Condition::any()
        .add(item::Column::GuildId.is_null())
        .add(item::Column::GuildId.eq(data_id));
    let items = item::Entity::find()
        .select_only()
        .columns([item::Column::Id, item::Column::Name, item::Column::Emoji])
        .filter(item::Column::Id.is_in(item_ids))
        .filter(whose)
        .into_tuple::<(String, String, String)>()
        .all(db)
        .await
        .unwrap_or_default();
    let named = |(id, name, emoji)| NamedItem { id, name, emoji };
    items.into_iter().map(named).collect()
}

/// The names of the roles. One Discord doesn't name keeps its identifier.
async fn named_roles(guild_id: &str, role_ids: Vec<&str>) -> Vec<NamedRole> {
    if role_ids.is_empty() {
        return Vec::new();
    }
    let known = server::server(guild_id).await.ok();
    let known = known.as_deref().and_then(Option::as_ref);
    let known = known.map(|server| server.roles.as_slice());
    let known = known.unwrap_or_default();
    let named = |id: &str| {
        let role = known.iter().find(|role| role.id == id);
        NamedRole {
            id: id.to_string(),
            name: role.map_or(id, |role| role.name.as_str()).to_string(),
        }
    };
    role_ids.into_iter().map(named).collect()
}

/// The lotteries of the public page, with what names their items, their roles
/// and their winners.
pub(super) struct ShownLotteries {
    rows: Vec<lottery::Model>,
    /// How many play in each.
    entrants: HashMap<String, i64>,
    winners: Vec<winner::Model>,
    currency: String,
    items: Vec<NamedItem>,
    roles: Vec<NamedRole>,
    known: HashMap<String, Identity>,
}

impl ShownLotteries {
    /// Drafts and cancelled lotteries are left out.
    pub(super) async fn of(
        db: &ADb,
        guild_id: &str,
        mut rows: Vec<lottery::Model>,
    ) -> Result<Self, Failure> {
        rows.retain(|row| row.status == "OPEN" || row.status == "DRAWN");
        let ids = || rows.iter().map(|row| row.id.as_str());
        let entrants = entry::Entity::find()
            .select_only()
            .column(entry::Column::LotteryId)
            .column_as(entry::Column::Id.count(), "entrants")
            .filter(entry::Column::LotteryId.is_in(ids()))
            .filter(entry::Column::Tickets.gt(0))
            .group_by(entry::Column::LotteryId)
            .into_tuple::<(String, i64)>()
            .all(db);
        let lottery_ids: Vec<&str> = ids().collect();
        let winners = search!(winner::Entity => LotteryId in (lottery_ids), asc Rank).all(db);
        let data_id = data_server_of(db, guild_id, economy_config::Entity).await;
        let currency = economy_config::Entity::find_by_id(data_id.as_str())
            .select_only()
            .columns([
                economy_config::Column::CurrencyName,
                economy_config::Column::CurrencyEmoji,
            ])
            .into_tuple::<(String, String)>()
            .one(db);
        let (entrants, winners, currency) = tokio::try_join!(entrants, winners, currency)?;

        let (item_ids, role_ids) = items_and_roles(&rows);
        let winner_ids: HashSet<&str> = winners.iter().map(|one| one.user_id.as_str()).collect();
        let winner_ids: Vec<&str> = winner_ids.into_iter().collect();
        let (items, roles, known) = tokio::join!(
            named_items(db, &data_id, item_ids),
            named_roles(guild_id, role_ids),
            identities::of_members(db, guild_id, &winner_ids, AVATAR_SIZE),
        );
        let (name, emoji) = currency.unwrap_or_else(|| (USUAL_CURRENCY.to_string(), String::new()));
        Ok(Self {
            rows,
            entrants: entrants.into_iter().collect(),
            winners,
            currency: format!("{emoji} {name}"),
            items,
            roles,
            known: known?,
        })
    }

    pub(super) fn labels(&self) -> Labels<'_> {
        Labels {
            currency: self.currency.trim(),
            items: &self.items,
            roles: &self.roles,
        }
    }

    pub(super) fn lotteries(&self, guild_id: &str) -> Vec<PublicLottery<'_>> {
        let rows = self.rows.iter();
        rows.map(|row| self.lottery(guild_id, row)).collect()
    }

    fn lottery<'a>(&'a self, guild_id: &str, row: &'a lottery::Model) -> PublicLottery<'a> {
        let offers = stored::offers(&row.offers).into_iter();
        let winners = self.winners.iter().filter(|one| one.lottery_id == row.id);
        PublicLottery {
            id: &row.id,
            title: &row.title,
            description: &row.description,
            status: &row.status,
            ends_at: iso_date(&row.ends_at),
            drawn_at: row.drawn_at.as_ref().map(iso_date),
            ticket_count: row.ticket_count,
            max_tickets: row.max_tickets,
            max_tickets_per_member: row.max_tickets_per_member,
            participants: self.entrants.get(&row.id).copied().unwrap_or(0),
            required_role_ids: row.required_role_ids.as_deref().unwrap_or_default(),
            offers: offers.map(|offer| offer.terms).collect(),
            prizes: stored::prizes(&row.prizes),
            image_url: look::appearance(&row.appearance).image_url,
            message_url: message_url(guild_id, row),
            winners: winners.map(|winner| self.winner(winner)).collect(),
        }
    }

    fn winner<'a>(&'a self, winner: &'a winner::Model) -> PublicWinner<'a> {
        let who = self.known.get(&winner.user_id);
        PublicWinner {
            rank: winner.rank,
            user_id: &winner.user_id,
            prize: stored::prize(&winner.prize),
            display_name: who.map_or_else(
                || tf("api.unnamed_user", &[&winner.user_id]).into(),
                |who| who.name.as_str().into(),
            ),
            avatar_url: who.and_then(|who| who.avatar_url.as_deref()),
        }
    }
}
