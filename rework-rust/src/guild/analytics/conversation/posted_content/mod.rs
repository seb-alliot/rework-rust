//! `GET /analytics/content`: what the members post. The kinds of message, the
//! emojis and the stickers with the server they come from, the GIFs, the
//! sites linked.
mod old_messages;
mod origins;
mod site_families;

use runique::sea_orm::{ColumnType, Condition, ExprTrait, IdenStatic, Iterable};
use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    utils::aliases::ADb,
};

use crate::{
    Asked, discord_server, enter_to_read, kept_if, kept_or_read,
    reading::{
        periods::{Range, ShownRange},
        scope::Scope,
    },
    remembered_channels::channel_names,
};
use base_web::response::Failure;
use entities_measures::{content_item_daily_stat as item, message_content_daily_stat as content};
use guild_core::access::InGuild;
use old_messages::{ShownBackfill, backfill_of};
use origins::{Assets, ShownEmoji, ShownOrigin, ShownSticker};
use site_families::family_of;

const KEPT_SECONDS: u64 = 300;
const EMOJIS_SHOWN: u64 = 16;
const STICKERS_SHOWN: u64 = 10;
const SITES_SHOWN: u64 = 15;
const GIF_CHANNELS_SHOWN: u64 = 5;
/// The emojis and stickers from elsewhere gathered by server.
const FROM_ELSEWHERE_READ: u64 = 500;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownContent<'a> {
    pub range: ShownRange,
    /// What the rankings follow: `server`, `channel` or `member`.
    pub item_basis: &'static str,
    pub totals: Map<String, Value>,
    pub previous: Map<String, Value>,
    pub emojis: Vec<ShownEmoji<'a>>,
    pub reactions: Vec<ShownEmoji<'a>>,
    pub emoji_servers: Vec<ShownOrigin<'a>>,
    pub reaction_servers: Vec<ShownOrigin<'a>>,
    pub stickers: Vec<ShownSticker<'a>>,
    pub sticker_servers: Vec<ShownOrigin<'a>>,
    pub domains: Vec<ShownSite<'a>>,
    pub gif_channels: Vec<GifChannel<'a>>,
    pub backfill: Option<ShownBackfill>,
}

#[derive(Serialize)]
pub struct ShownSite<'a> {
    pub domain: &'a str,
    pub family: &'static str,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GifChannel<'a> {
    pub channel_id: &'a str,
    pub name: Option<&'a str>,
    pub count: i64,
}

/// An emoji, a sticker or a site, and how many times it was posted.
struct Posted {
    kind: String,
    key: String,
    count: i64,
}

/// `GET /analytics/content`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    let cache_key = format!(
        "guild:{guild_id}:analytics:content:{}",
        scope.cache_key(&range)
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let of = Reading {
            db,
            guild_id,
            range: &range,
            scope: &scope,
        };
        let (totals, previous, gif_rows, backfill) = tokio::try_join!(
            of.totals(range.keys()),
            of.totals(range.previous_keys()),
            of.gif_channels(),
            backfill_of(db, guild_id),
        )?;
        let (emojis, reactions, emojis_elsewhere, reactions_elsewhere) = tokio::try_join!(
            of.most_posted(
                &["emoji_unicode", "emoji_guild", "emoji_external"],
                EMOJIS_SHOWN
            ),
            of.most_posted(
                &["reaction_unicode", "reaction_guild", "reaction_external"],
                EMOJIS_SHOWN
            ),
            of.most_posted(&["emoji_external"], FROM_ELSEWHERE_READ),
            of.most_posted(&["reaction_external"], FROM_ELSEWHERE_READ),
        )?;
        let (stickers, stickers_elsewhere, sites) = tokio::try_join!(
            of.most_posted(
                &["sticker_guild", "sticker_external", "sticker_standard"],
                STICKERS_SHOWN
            ),
            of.most_posted(&["sticker_external"], FROM_ELSEWHERE_READ),
            of.most_posted(&["domain"], SITES_SHOWN),
        )?;

        let (server, answered) = discord_server(guild_id).await;
        let server = (*server).as_ref();
        let server_name = server.map(|server| server.name.as_str());
        let lists = [
            &emojis,
            &reactions,
            &emojis_elsewhere,
            &reactions_elsewhere,
            &stickers,
            &stickers_elsewhere,
        ];
        let assets = Assets::of(db, guild_id, &lists).await?;
        let gif_ids = gif_rows.iter().map(|(id, _)| id.as_str());
        let names = channel_names(db, guild_id, server, gif_ids).await?;

        let shown = ShownContent {
            range: range.shown(),
            item_basis: of.basis(),
            totals,
            previous,
            emojis: assets.emojis(&emojis, server_name),
            reactions: assets.emojis(&reactions, server_name),
            emoji_servers: assets.servers(&emojis_elsewhere),
            reaction_servers: assets.servers(&reactions_elsewhere),
            stickers: assets.stickers(&stickers, server_name),
            sticker_servers: assets.servers(&stickers_elsewhere),
            domains: sites
                .iter()
                .map(|site| ShownSite {
                    domain: &site.key,
                    family: family_of(&site.key),
                    count: site.count,
                })
                .collect(),
            gif_channels: gif_rows
                .iter()
                .map(|(channel_id, count)| GifChannel {
                    channel_id,
                    name: names.get(channel_id).map(String::as_str),
                    count: *count,
                })
                .collect(),
            backfill,
        };
        kept_if(&shown, answered && scope.is_certain && assets.is_whole)
    })
    .await
}

struct Reading<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    range: &'a Range,
    scope: &'a Scope,
}

impl Reading<'_> {
    /// Every counter of the messages, added up under its own name.
    async fn totals(&self, (first, last): (String, String)) -> Result<Map<String, Value>, DbErr> {
        let mut sums = content::Entity::find().select_only();
        let counters = content::Column::iter()
            .filter(|column| matches!(column.def().get_column_type(), ColumnType::Integer));
        for counter in counters {
            sums = sums.column_as(counter.sum(), counter.as_str());
        }
        let sums = sums
            .filter(self.messages_between(&first, &last))
            .into_json()
            .one(self.db)
            .await?;
        let Some(Value::Object(mut sums)) = sums else {
            return Ok(Map::new());
        };
        // Nothing to add up gives nothing, not zero.
        for sum in sums.values_mut().filter(|sum| Value::is_null(sum)) {
            *sum = Value::from(0);
        }
        Ok(sums)
    }

    fn messages_between(&self, first: &str, last: &str) -> Condition {
        Condition::all()
            .add(content::Column::GuildId.eq(self.guild_id))
            .add(content::Column::DateKey.gte(first))
            .add(content::Column::DateKey.lte(last))
            .add(
                self.scope
                    .of_channels(Expr::col(content::Column::ChannelId)),
            )
            .add(self.scope.of_members(Expr::col(content::Column::UserId)))
    }

    async fn gif_channels(&self) -> Result<Vec<(String, i64)>, DbErr> {
        let (first, last) = self.range.keys();
        let gifs = || content::Column::TypeGif.sum();
        content::Entity::find()
            .select_only()
            .column(content::Column::ChannelId)
            .column_as(gifs(), "gifs")
            .filter(self.messages_between(&first, &last))
            .group_by(content::Column::ChannelId)
            .having(content::Column::TypeGif.sum().gt(0))
            .order_by_desc(gifs())
            .limit(GIF_CHANNELS_SHOWN)
            .into_tuple()
            .all(self.db)
            .await
    }

    /// The rankings are kept by channel or by member, never by both: with
    /// both filters, the channel wins, and the answer says so.
    fn basis(&self) -> &'static str {
        if self.scope.is_by_channel() {
            "channel"
        } else if self.scope.is_by_member() {
            "member"
        } else {
            "server"
        }
    }

    async fn most_posted(&self, kinds: &[&str], most: u64) -> Result<Vec<Posted>, DbErr> {
        let (first, last) = self.range.keys();
        // Each one is counted twice, by channel without a member and by member
        // without a channel.
        let followed = if self.basis() == "member" {
            Condition::all()
                .add(item::Column::ChannelId.eq(""))
                .add(self.scope.of_members(Expr::col(item::Column::UserId)))
        } else {
            Condition::all()
                .add(item::Column::UserId.eq(""))
                .add(self.scope.of_channels(Expr::col(item::Column::ChannelId)))
        };
        let posted = item::Entity::find()
            .select_only()
            .columns([item::Column::Kind, item::Column::Key])
            .column_as(item::Column::Count.sum(), "posted")
            .filter(item::Column::GuildId.eq(self.guild_id))
            .filter(item::Column::DateKey.gte(first))
            .filter(item::Column::DateKey.lte(last))
            .filter(item::Column::Kind.is_in(kinds.iter().copied()))
            .filter(followed)
            .group_by(item::Column::Kind)
            .group_by(item::Column::Key)
            .order_by_desc(item::Column::Count.sum())
            .limit(most)
            .into_tuple::<(String, String, i64)>()
            .all(self.db)
            .await?;
        Ok(posted
            .into_iter()
            .map(|(kind, key, count)| Posted { kind, key, count })
            .collect())
    }
}
