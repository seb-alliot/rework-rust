//! What the moderation knows of a server and of those who wear its tag.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{ActiveEnum, Condition, DerivePartialModel, ExprTrait};
use sea_query::extension::postgres::PgFunc;

use base_database::db::now;
use base_writing::format::iso_date;
use entities_protection::{
    tag_automod_event as event, tag_automod_rule as rule, tag_risk_report as report,
    tag_wave as wave,
};
use entities_sanctions::sanction::{self, SanctionType};
use guild_automod::tag_automod::fleet;

const SANCTION_DAYS: i64 = 90;
const SANCTIONS_SHOWN: u64 = 8;
const EVENTS_SHOWN: u64 = 10;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownModeration {
    pub sanctions_by_type: Vec<SanctionsOf>,
    pub recent_sanctions: Vec<RecentSanction>,
    pub fleet: Fleet,
    pub rule: Option<AimedRule>,
    pub events: Vec<TagEvent>,
    /// The waves of arrivals wearing this tag.
    pub waves: u64,
}

#[derive(Serialize)]
pub struct SanctionsOf {
    #[serde(rename = "type")]
    pub kind: String,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentSanction {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub target_user_id: String,
    pub target_tag: Option<String>,
    pub reason: String,
    pub created_at: String,
}

/// What the other servers using Kotbo made of it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fleet {
    pub blocks: usize,
    pub wave_reports: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AimedRule {
    pub id: String,
    pub name: String,
    pub effect: String,
    pub action: String,
    pub enabled: bool,
    pub expires_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagEvent {
    pub id: String,
    pub user_id: String,
    pub user_tag: Option<String>,
    pub trigger: String,
    pub action: String,
    pub status: String,
    pub created_at: String,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "sanction::Entity")]
struct SanctionRow {
    id: String,
    kind: SanctionType,
    target_user_id: String,
    target_tag: Option<String>,
    reason: String,
    created_at: NaiveDateTime,
}

/// `sanction_data_id` is the server whose sanctions this one uses, `data_id` the one
/// whose tag rules, events and waves it uses. `ever` are those who wear or wore the tag, still here or not.
pub(super) async fn known_of(
    db: &ADb,
    (data_id, sanction_data_id): (&str, &str),
    server_id: &str,
    ever: &[String],
) -> Result<ShownModeration, DbErr> {
    let of_wearers = || {
        let target = Expr::col(sanction::Column::TargetUserId);
        let targets = Condition::all().add(target.eq(PgFunc::any(Expr::val(ever.to_vec()))));
        search!(sanction::Entity => GuildId eq sanction_data_id)
            .into_select()
            .filter(targets)
    };
    let since = now() - TimeDelta::days(SANCTION_DAYS);
    let by_type = of_wearers()
        .filter(sanction::Column::CreatedAt.gte(since))
        .select_only()
        .column(sanction::Column::Kind)
        .column_as(sanction::Column::Id.count(), "given")
        .group_by(sanction::Column::Kind)
        .into_tuple::<(SanctionType, i64)>()
        .all(db);
    let recent = of_wearers()
        .order_by_desc(sanction::Column::CreatedAt)
        .limit(SANCTIONS_SHOWN)
        .into_partial_model::<SanctionRow>()
        .all(db);
    let rule = search!(rule::Entity =>
        GuildId eq data_id, TargetType eq "SERVER", TargetGuildId eq server_id, desc CreatedAt)
    .first(db);
    let events = search!(event::Entity =>
        GuildId eq data_id, TagGuildId eq server_id, desc CreatedAt)
    .limit(EVENTS_SHOWN)
    .all(db);
    let aimed_at = [server_id];
    let (mut by_type, recent, rule, events, waves, wave_reports, warnings) = tokio::try_join!(
        by_type,
        recent,
        rule,
        events,
        search!(wave::Entity => GuildId eq data_id, TagGuildId eq server_id).count(db),
        search!(report::Entity => TagGuildId eq server_id).count(db),
        fleet::warnings_about(db, &aimed_at),
    )?;
    by_type.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    Ok(ShownModeration {
        sanctions_by_type: by_type
            .into_iter()
            .map(|(kind, count)| SanctionsOf {
                kind: kind.to_value(),
                count,
            })
            .collect(),
        recent_sanctions: recent
            .into_iter()
            .map(|sanction| RecentSanction {
                id: sanction.id,
                kind: sanction.kind.to_value(),
                target_user_id: sanction.target_user_id,
                target_tag: sanction.target_tag,
                reason: sanction.reason,
                created_at: iso_date(&sanction.created_at),
            })
            .collect(),
        fleet: Fleet {
            blocks: warnings.get(server_id).copied().unwrap_or(0),
            wave_reports,
        },
        rule: rule.map(|rule| AimedRule {
            id: rule.id,
            name: rule.name,
            effect: rule.effect,
            action: rule.action,
            enabled: rule.enabled,
            expires_at: rule.expires_at.as_ref().map(iso_date),
        }),
        events: events
            .into_iter()
            .map(|event| TagEvent {
                id: event.id,
                user_id: event.user_id,
                user_tag: event.user_tag,
                trigger: event.trigger,
                action: event.action,
                status: event.status,
                created_at: iso_date(&event.created_at),
            })
            .collect(),
        waves,
    })
}
