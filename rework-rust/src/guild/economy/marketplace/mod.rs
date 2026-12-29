//! `/api/dashboard/guilds/{guild_id}/marketplace`: what the members sell to each other.
//!
//! The bot keeps the sales themselves (`/market`) and the end of the listings.
pub(crate) mod closing;
mod figures;
pub mod listings;
pub(crate) mod notices;
pub mod overview;
pub mod settings;
pub mod statistics;
mod suspicious_sales;
pub mod withdrawal;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::ECONOMY;
use base_discord_people::identities;
use base_web::response::Failure;
use entities_games::rpg_item;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};

/// The module, and its section.
const MODULE: &str = "marketplace";
const JOURNAL: &str = "Marché";
/// The block of the site to read again once a listing ends.
pub(crate) const MARKET_BLOCK: &str = "module:marketplace";
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

/// The marketplace is a page of the economy: closing that section closes it
/// too, with a refusal of its own.
async fn enter(db: &ADb, member: &InGuild) -> Result<Sections, Failure> {
    let sections = Sections::of(db, member, MODULE).await?;
    if member.access.can_manage_settings() {
        return Ok(sections);
    }
    if !sections.rights(MODULE).can_view {
        return Err(sections::closed(MODULE));
    }
    if !sections.rights(ECONOMY).can_view {
        let why = t("api.marketplace_closed");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    Ok(sections)
}

/// For who may do more than look: `is_allowed` by their rights, or managing the server.
fn check_right(member: &InGuild, is_allowed: bool) -> Result<(), Failure> {
    if member.access.can_manage_settings() || is_allowed {
        Ok(())
    } else {
        let status = StatusCode::FORBIDDEN;
        Err(refused(status, "forbidden", "mar_forbidden"))
    }
}

/// A refusal the pages know as `code`; `text`: the end of `dashboard.api_err_…`.
fn refused(status: StatusCode, text: &str, code: &str) -> Failure {
    let why = t(&format!("dashboard.api_err_{text}"));
    Failure::refused_with(status, &why, Some(code))
}

/// The item a line is about, `null` for one deleted since.
#[derive(Serialize)]
pub struct SoldItem<'a> {
    pub item: Option<&'a TradedItem>,
}

#[derive(Serialize)]
pub struct TradedItem {
    pub id: String,
    pub name: String,
    pub emoji: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trader {
    pub display_name: String,
    pub avatar_url: Option<String>,
}

type Items = HashMap<String, TradedItem>;

/// The items named by `item_ids`, by identifier.
async fn items_of_lines(db: &ADb, item_ids: HashSet<&str>) -> Result<Items, DbErr> {
    if item_ids.is_empty() {
        return Ok(Items::new());
    }
    let items = search!(rpg_item::Entity => Id in (item_ids)).into_select();
    let items = traded_items(items, db).await?.into_iter();
    Ok(items.map(|item| (item.id.clone(), item)).collect())
}

/// Only what is shown of them.
async fn traded_items(items: Select<rpg_item::Entity>, db: &ADb) -> Result<Vec<TradedItem>, DbErr> {
    let items = items
        .select_only()
        .columns([
            rpg_item::Column::Id,
            rpg_item::Column::Name,
            rpg_item::Column::Emoji,
        ])
        .into_tuple::<(String, String, String)>()
        .all(db)
        .await?;
    let items = items.into_iter();
    Ok(items
        .map(|(id, name, emoji)| TradedItem { id, name, emoji })
        .collect())
}

/// Who `user_ids` are. Without the names, the page shows the identifiers.
async fn traders(db: &ADb, guild_id: &str, user_ids: HashSet<&str>) -> HashMap<String, Trader> {
    let user_ids: Vec<&str> = user_ids.into_iter().filter(|id| !id.is_empty()).collect();
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await;
    let known = known.unwrap_or_default().into_iter();
    known
        .map(|(user_id, who)| {
            let shown = Trader {
                display_name: who.name,
                avatar_url: who.avatar_url,
            };
            (user_id, shown)
        })
        .collect()
}
