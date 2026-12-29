//! The tags the members wear, as the bot writes them down, and what is kept of
//! their servers.
use runique::chrono::TimeDelta;
use runique::sea_orm::{Condition, DerivePartialModel, ExprTrait};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Asterisk, Func, Order};

use super::{described::KEPT_HOURS, kept_sheets::learn};
use base_database::db::now;
use entities_measures::discord_external_guild as known;
use entities_servers::member_profile as profile;

const MEMBERS_SHOWN: u64 = 250;
/// The servers looked up on Discord, those worn the most first.
const LOOKED_UP: usize = 40;

/// The members still there; the bot writes their tag down as it changes.
pub(super) struct Members {
    pub data_id: String,
    pub with_bots: bool,
}

pub(super) struct Worn {
    pub server_id: String,
    pub tag: String,
    pub badge: Option<String>,
    pub count: i64,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "profile::Entity")]
pub(super) struct Tagged {
    pub user_id: String,
    pub display_name: Option<String>,
    pub global_name: Option<String>,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub primary_guild_id: Option<String>,
    pub primary_guild_tag: Option<String>,
    pub primary_guild_badge: Option<String>,
    pub primary_guild_updated_at: Option<NaiveDateTime>,
}

impl Members {
    fn there(&self) -> Select<profile::Entity> {
        let there =
            search!(profile::Entity => GuildId eq self.data_id.as_str(), GuildLeftAt isnull)
                .into_select();
        if self.with_bots {
            there
        } else {
            there.filter(profile::Column::IsBot.eq(false))
        }
    }

    fn wearing_a_tag(&self) -> Select<profile::Entity> {
        self.there().filter(
            Condition::all()
                .add(profile::Column::PrimaryGuildId.is_not_null())
                .add(profile::Column::PrimaryGuildId.ne(""))
                .add(profile::Column::PrimaryGuildTag.is_not_null())
                .add(profile::Column::PrimaryGuildTag.ne("")),
        )
    }

    pub async fn count(&self, db: &ADb) -> Result<i64, DbErr> {
        let count = self
            .there()
            .select_only()
            .expr_as(Func::count(Expr::col(Asterisk)), "members")
            .into_tuple::<i64>()
            .one(db)
            .await?;
        Ok(count.unwrap_or(0))
    }

    /// The servers whose tag is worn, the most worn first.
    pub async fn servers_worn(&self, db: &ADb) -> Result<Vec<Worn>, DbErr> {
        type Row = (String, Option<String>, Option<String>, i64);
        let latest = |column: profile::Column| Func::max(Expr::col(column));
        let count = || Expr::from(Func::count(Expr::col(Asterisk)));
        let rows: Vec<Row> = self
            .wearing_a_tag()
            .select_only()
            .column(profile::Column::PrimaryGuildId)
            .expr_as(latest(profile::Column::PrimaryGuildTag), "worn_tag")
            .expr_as(latest(profile::Column::PrimaryGuildBadge), "worn_badge")
            .expr_as(count(), "wearers")
            .group_by(profile::Column::PrimaryGuildId)
            .order_by_desc(count())
            .into_tuple()
            .all(db)
            .await?;
        Ok(rows
            .into_iter()
            .map(|(server_id, tag, badge, count)| Worn {
                server_id,
                tag: tag.unwrap_or_default(),
                badge,
                count,
            })
            .collect())
    }

    /// Who wears a tag, that of this server first, then by name.
    pub async fn wearers(&self, db: &ADb, guild_id: &str) -> Result<Vec<Tagged>, DbErr> {
        let is_ours = Expr::col(profile::Column::PrimaryGuildId).eq(guild_id);
        let name = Func::lower(Func::coalesce([
            Expr::col(profile::Column::DisplayName),
            Expr::col(profile::Column::GlobalName),
            Expr::col(profile::Column::Username),
        ]));
        self.wearing_a_tag()
            .order_by(is_ours, Order::Desc)
            .order_by(Expr::from(name), Order::Asc)
            .limit(MEMBERS_SHOWN)
            .into_partial_model()
            .all(db)
            .await
    }
}

/// What is kept of the servers worn. The most worn ones nothing is kept of are
/// looked up first.
pub(super) async fn sheets_of(
    engine: &AEngine,
    worn: &[Worn],
) -> Result<HashMap<String, known::Model>, DbErr> {
    if worn.is_empty() {
        return Ok(HashMap::new());
    }
    let sheets = kept_of(&engine.db, worn).await?;
    let oldest = now() - TimeDelta::hours(KEPT_HOURS);
    let (mut unknown, mut old) = (Vec::new(), Vec::new());
    for worn in worn.iter().take(LOOKED_UP) {
        match sheets.get(&worn.server_id) {
            None => unknown.push(worn.server_id.clone()),
            Some(sheet) if sheet.resolved_at < oldest => old.push(worn.server_id.clone()),
            Some(_) => {}
        }
    }
    let has_unknown = !unknown.is_empty();
    learn(engine, unknown, old).await;
    if !has_unknown {
        return Ok(sheets);
    }
    kept_of(&engine.db, worn).await
}

async fn kept_of(db: &ADb, worn: &[Worn]) -> Result<HashMap<String, known::Model>, DbErr> {
    let ids: Vec<&str> = worn.iter().map(|worn| worn.server_id.as_str()).collect();
    let sheets = search!(known::Entity => GuildId in (ids)).all(db).await?;
    Ok(sheets
        .into_iter()
        .map(|sheet| (sheet.guild_id.clone(), sheet))
        .collect())
}
