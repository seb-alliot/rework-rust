//! Who is told of a sanction: the heads of the hierarchies of a sanctioned staff member,
//! and the member who got a warning.
// Bot: sanctionService.ts, `resolveStaffToNotify`, `notifyStaffOfSanction`.
use std::borrow::Cow;

use runique::{prelude::*, translation::Lang};

use super::super::Order;
use entities_sanctions::sanction::{self, SanctionType};
use entities_team::{
    staff_hierarchy as hierarchy, staff_member as staff, staff_member_hierarchy_grade as grade,
};
use guild_core::{language, network::data_server_of};
use member_notifications::{
    kinds::{MEMBER_WARNED, SANCTION_APPLIED},
    sending::{Notice, Severity, Ways, send_or_log, send_to_each},
};

const PROFILE: &str = "/profile";

/// The name of a kind of sanction, as the messages of the bot write it.
pub(crate) fn kind_label(kind: &SanctionType, lang: Lang) -> Cow<'static, str> {
    lang.get(match kind {
        SanctionType::Warn => "bot.y5_sanctionService_type_warn",
        SanctionType::Kick => "bot.y5_sanctionService_type_kick",
        SanctionType::Timeout => "bot.y5_sanctionService_type_timeout",
        SanctionType::TempBan => "bot.y5_sanctionService_type_temp_ban",
        SanctionType::Ban => "bot.y5_sanctionService_type_ban",
        SanctionType::Softban => "bot.y5_sanctionService_type_softban",
        SanctionType::Jail => "bot.y5_sanctionService_type_jail",
    })
}

pub(super) async fn tell_staff(db: &ADb, order: Order<'_>, given: &sanction::Model) {
    let texts = |lang: Lang| {
        (
            lang.get("bot.y5_sanctionService_staff_title").into_owned(),
            lang.get("bot.y5_sanctionService_staff_body").into_owned(),
        )
    };
    tell_heads(db, order.guild_id, given, texts).await;
}

/// The same once for all the linked accounts, `names`, the sanction was copied to.
pub(crate) async fn tell_of_copies(
    db: &ADb,
    guild_id: &str,
    given: &sanction::Model,
    names: &[String],
) {
    if names.is_empty() {
        return;
    }
    let texts = |lang: Lang| {
        let body = lang
            .get("bot.y5_sanctionService_synced_body")
            .replace("{count}", &names.len().to_string())
            .replace("{others}", &names.join(", "));
        let title = lang.get("bot.y5_sanctionService_synced_title");
        (title.into_owned(), body)
    };
    tell_heads(db, guild_id, given, texts).await;
}

async fn tell_heads(
    db: &ADb,
    guild_id: &str,
    given: &sanction::Model,
    texts: impl Fn(Lang) -> (String, String),
) {
    let heads = match heads_of(db, guild_id, given).await {
        Ok(heads) if heads.is_empty() => return,
        Ok(heads) => heads,
        Err(error) => {
            tracing::warn!(%error, guild_id, "responsables d'un staff sanctionné non lus");
            return;
        }
    };
    let lang = language::chosen(db, guild_id).await;
    let label = kind_label(&given.kind, lang);
    let target = given.target_tag.as_deref().unwrap_or(&given.target_user_id);
    let (title, body) = texts(lang);
    let title = title.replace("{type}", &label).replace("{target}", target);
    let message = body
        .replace(
            "{moderator}",
            given.moderator_tag.as_deref().unwrap_or_default(),
        )
        .replace("{type}", &label.to_lowercase())
        .replace("{target}", target)
        .replace("{reason}", &given.reason);
    let is_ban = matches!(given.kind, SanctionType::Ban | SanctionType::TempBan);
    let link = format!("/members/{}", given.target_user_id);
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &SANCTION_APPLIED,
        title: &title,
        message: &message,
        severity: if is_ban {
            Severity::Error
        } else {
            Severity::Warning
        },
        link: Some(&link),
        actor_id: Some(&given.moderator_user_id),
        data: None,
    };
    let heads = heads.iter().map(String::as_str);
    send_to_each(db, heads, &notice, Ways::default).await;
}

/// The heads of the hierarchies the sanctioned member has a grade in, but for
/// themselves and for who gave the sanction.
async fn heads_of(db: &ADb, guild_id: &str, given: &sanction::Model) -> Result<Vec<String>, DbErr> {
    let staff_data_id = data_server_of(db, guild_id, staff::Entity).await;
    let member = staff::Entity::find()
        .select_only()
        .column(staff::Column::Id)
        .filter(staff::Column::GuildId.eq(staff_data_id))
        .filter(staff::Column::UserId.eq(given.target_user_id.as_str()))
        .into_tuple::<String>()
        .one(db)
        .await?;
    let Some(member) = member else {
        return Ok(Vec::new());
    };
    let hierarchies: Vec<String> = grade::Entity::find()
        .select_only()
        .column(grade::Column::HierarchyId)
        .filter(grade::Column::StaffMemberId.eq(member))
        .into_tuple()
        .all(db)
        .await?;
    let heads: Vec<Option<String>> = hierarchy::Entity::find()
        .select_only()
        .column(hierarchy::Column::ResponsableUserId)
        .filter(hierarchy::Column::Id.is_in(hierarchies))
        .into_tuple()
        .all(db)
        .await?;
    let is_told = |head: &String| {
        !head.is_empty() && *head != given.target_user_id && *head != given.moderator_user_id
    };
    Ok(heads.into_iter().flatten().filter(is_told).collect())
}

pub(super) async fn tell_warned(db: &ADb, order: Order<'_>) {
    let lang = language::spoken_on(db, order.guild_id).await;
    let message = lang
        .get("bot.y5_sanctionService_warn_body")
        .replace("{reason}", order.reason);
    let notice = Notice {
        guild_id: order.guild_id,
        user_id: &order.target.id,
        kind: &MEMBER_WARNED,
        title: &lang.get("bot.y5_sanctionService_warn_title"),
        message: &message,
        severity: Severity::Warning,
        link: Some(PROFILE),
        actor_id: Some(&order.moderator.id),
        data: None,
    };
    send_or_log(db, notice, Ways::default()).await;
}
