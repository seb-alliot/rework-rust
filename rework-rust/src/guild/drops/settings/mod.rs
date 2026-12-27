//! `GET /drops`: the settings of the drops, what each kind gives, how the
//! last week went and the latest drops.
mod kinds;
mod server_settings;

use std::{borrow::Cow, collections::BTreeMap};

use chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::{
    prelude::*,
    translation::{Lang, t},
    utils::aliases::ADb,
};
use sea_orm::Condition;
use sea_query::{Asterisk, Func};

use super::history::{self, DROPS, KINDS, ShownHistory};
use base_database::db::now;
use base_web::response::Failure;
use entities_games::{drop, drop_claim};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    language,
    network::data_server,
};

pub use kinds::{Activity, Amounts, Race, ShownKind, WeighedItem, Window};
pub(super) use kinds::{highest_amount, items_of, of_each_kind, shown_kind, usual_row};
pub(super) use server_settings::of_server;
pub use server_settings::{ClaimRules, ShownServerSettings};

/// The days the advice of the page looks back on.
const DAYS_JUDGED: i64 = 7;

/// For each kind, how many drops closed since `since`, and how many of them nobody
/// picked up.
async fn closed_by_kind(
    db: &ADb,
    data_id: &str,
    since: NaiveDateTime,
) -> Result<Vec<(String, i64, i64)>, DbErr> {
    let unclaimed = Condition::all().add(drop::Column::ClaimCount.eq(0));
    drop::Entity::find()
        .select_only()
        .column(drop::Column::Kind)
        .column_as(drop::Column::Id.count(), "closed")
        .expr_as(
            Func::count(Expr::col(Asterisk)).filter(unclaimed),
            "unclaimed",
        )
        .filter(drop::Column::GuildId.eq(data_id))
        .filter(drop::Column::CreatedAt.gte(since))
        .filter(drop::Column::ClosedAt.is_not_null())
        .group_by(drop::Column::Kind)
        .into_tuple()
        .all(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DropsAnswer<'a> {
    #[serde(flatten)]
    pub server: ShownServerSettings<'a>,
    pub configs: Vec<ShownKind<'a>>,
    pub weekly_outcomes: BTreeMap<&'static str, Outcome>,
    pub abandoned_claims: u64,
    pub announcement: Announcement,
    pub recent_drops: Vec<ShownHistory>,
    pub recent_drops_has_more: bool,
}

#[derive(Serialize)]
pub struct Outcome {
    pub closed: i64,
    pub unclaimed: i64,
}

/// The texts of an announcement, with their placeholders left for the preview.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub locale: &'static str,
    pub title: Cow<'static, str>,
    pub jackpot_title: Cow<'static, str>,
    pub claim_button: Cow<'static, str>,
    pub first: Cow<'static, str>,
    pub race: Cow<'static, str>,
    pub window: Cow<'static, str>,
    pub resources: BTreeMap<&'static str, Cow<'static, str>>,
}

fn announcement(lang: Lang) -> Announcement {
    let resources = KINDS.into_iter().map(|kind| {
        let name = format!("bot.drop_resource_{}", kind.to_lowercase());
        (kind, lang.get(&name))
    });
    Announcement {
        locale: lang.code(),
        title: lang.get("bot.drop_announce_title"),
        jackpot_title: lang.get("bot.drop_jackpot_title"),
        claim_button: lang.get("bot.drop_claim_button"),
        first: lang.get("bot.drop_announce_desc_first"),
        race: lang.get("bot.drop_announce_desc_race"),
        window: lang.get("bot.drop_announce_desc_window"),
        resources: resources.collect(),
    }
}

/// `GET /drops`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, DROPS).await?.rights(DROPS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(DROPS));
    }
    let guild_id = member.guild_id.as_str();

    let Some(settings) = of_server(db, guild_id).await? else {
        let why = t("api.server_not_in_database");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let data_id = data_server(db, guild_id).await;
    let since = now() - TimeDelta::days(DAYS_JUDGED);
    let abandoned = drop_claim::Entity::find()
        .filter(drop_claim::Column::GuildId.eq(data_id.as_str()))
        .filter(drop_claim::Column::AbandonedAt.gte(since))
        .count(db);
    let (kinds, closed, lang, abandoned, latest) = tokio::join!(
        of_each_kind(db, guild_id),
        closed_by_kind(db, &data_id, since),
        language::chosen(db, guild_id),
        abandoned,
        history::page(db, data_id.clone(), None, None),
    );
    let (kinds, closed, abandoned) = (kinds?, closed?, abandoned?);
    let (has_more, latest) = latest?;

    let outcomes = KINDS.into_iter().map(|kind| {
        let counted = closed.iter().find(|(counted, ..)| counted == kind);
        let (closed, unclaimed) =
            counted.map_or((0, 0), |(_, closed, unclaimed)| (*closed, *unclaimed));
        (kind, Outcome { closed, unclaimed })
    });
    Ok(Json(DropsAnswer {
        server: settings.shown(),
        configs: kinds.iter().map(shown_kind).collect(),
        weekly_outcomes: outcomes.collect(),
        abandoned_claims: abandoned,
        announcement: announcement(lang),
        recent_drops: latest,
        recent_drops_has_more: has_more,
    })
    .into_response())
}
