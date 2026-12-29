//! The emojis and the stickers of a server, and how much they are used here.
use runique::{prelude::*, utils::aliases::ADb};

use crate::reading::periods::{each_day, key, moved, today};
use entities_measures::{content_item_daily_stat as item, discord_asset_source as asset};

/// Discord allows 250 emojis and 60 stickers.
const MOST_ASSETS: u64 = 320;
const DAYS: i64 = 30;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assets {
    pub emojis: Vec<UsedAsset>,
    pub stickers: Vec<UsedAsset>,
    pub total_uses: i64,
    pub usage_by_day: Vec<UsesOfDay>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsedAsset {
    pub id: String,
    /// `emoji` or `sticker`.
    pub kind: &'static str,
    pub name: Option<String>,
    pub animated: bool,
    pub image_url: String,
    pub uses: i64,
}

#[derive(Serialize)]
pub struct UsesOfDay {
    pub date: String,
    pub count: i64,
}

/// The emojis and the stickers of the server used here lately, the most used
/// first.
pub(super) async fn assets_used(
    db: &ADb,
    guild_id: &str,
    server_id: &str,
) -> Result<Assets, DbErr> {
    let days = each_day(moved(today(), 1 - DAYS), today());
    let owned = search!(asset::Entity => SourceGuildId eq server_id)
        .into_select()
        .select_only()
        .columns([
            asset::Column::Id,
            asset::Column::Kind,
            asset::Column::Name,
            asset::Column::Animated,
        ])
        .limit(MOST_ASSETS)
        .into_tuple::<(String, String, Option<String>, bool)>()
        .all(db)
        .await?;
    let mut uses: HashMap<String, i64> = HashMap::new();
    let mut by_day: HashMap<String, i64> = HashMap::new();
    if !owned.is_empty() {
        let ids = owned.iter().map(|(id, ..)| id.as_str());
        let used = item::Entity::find()
            .select_only()
            .columns([item::Column::Key, item::Column::DateKey])
            .column_as(item::Column::Count.sum(), "used")
            .filter(item::Column::GuildId.eq(guild_id))
            .filter(item::Column::DateKey.gte(key(moved(today(), 1 - DAYS))))
            .filter(item::Column::Key.is_in(ids))
            // Each use is written twice, by channel and by member.
            .filter(item::Column::UserId.eq(""))
            .group_by(item::Column::Key)
            .group_by(item::Column::DateKey)
            .into_tuple::<(String, String, i64)>()
            .all(db)
            .await?;
        for (id, day, count) in used {
            *uses.entry(id).or_default() += count;
            *by_day.entry(day).or_default() += count;
        }
    }
    let mut assets = Assets {
        total_uses: uses.values().sum(),
        usage_by_day: days
            .into_iter()
            .map(|day| {
                let date = key(day);
                let count = by_day.get(&date).copied().unwrap_or(0);
                UsesOfDay { date, count }
            })
            .collect(),
        ..Default::default()
    };
    for (id, kind, name, animated) in owned {
        let uses = uses.get(&id).copied().unwrap_or(0);
        let is_sticker = kind == "sticker";
        let image_url = if is_sticker {
            format!("https://media.discordapp.net/stickers/{id}.png?size=128")
        } else {
            let kind = if animated { "gif" } else { "png" };
            format!("https://cdn.discordapp.com/emojis/{id}.{kind}?size=64")
        };
        let (kind, list) = if is_sticker {
            ("sticker", &mut assets.stickers)
        } else {
            ("emoji", &mut assets.emojis)
        };
        list.push(UsedAsset {
            id,
            kind,
            name,
            animated,
            image_url,
            uses,
        });
    }
    for list in [&mut assets.emojis, &mut assets.stickers] {
        list.sort_by_key(|asset| std::cmp::Reverse(asset.uses));
    }
    Ok(assets)
}
