//! What a write sends of a pole, and what it may not say.
use runique::sea_orm::ActiveValue;
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use super::super::grade_changes::sent_grade::Sent;
use crate::refused;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_team::staff_hierarchy::{ActiveModel, Column, Entity};

/// The separators the bot draws (`staffSeparator.ts`).
const SEPARATOR_STYLES: [&str; 7] = [
    "line", "heavy", "double", "brackets", "stars", "arrows", "rule",
];

pub(super) fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// The changes of the pole as sent, without its parent, which is checked apart.
pub(super) fn changes_in(sent: &Value) -> Result<ActiveModel, Failure> {
    if sent.get("isStaff").is_some_and(|sent| !sent.is_boolean()) {
        return Err(bad_request("api.staff_pole_kind_invalid"));
    }
    let sent = Sent(sent);
    let style = sent.text("separatorStyle")?;
    if let Set(Some(style)) = &style
        && !SEPARATOR_STYLES.contains(&style.as_str())
    {
        return Err(bad_request("api.staff_pole_separator_unknown"));
    }
    Ok(ActiveModel {
        name: sent.name()?,
        description: sent.text("description")?,
        color: sent.text("color")?,
        icon: sent.text("icon")?,
        discord_role_id: sent.text("discordRoleId")?,
        responsable_user_id: sent.text("responsableUserId")?,
        separator_style: style,
        separator_role_id: role_in(&sent, "separatorRoleId", "api.staff_pole_separator_invalid")?,
        pole_role_id: role_in(&sent, "poleRoleId", "api.staff_pole_role_invalid")?,
        is_staff: sent.switch("isStaff")?,
        enabled: sent.switch("enabled")?,
        sort_order: sent.number("sortOrder")?,
        ..Default::default()
    })
}

fn role_in(sent: &Sent<'_>, name: &str, why: &str) -> Result<ActiveValue<Option<String>>, Failure> {
    let role = sent.text(name)?;
    match &role {
        Set(Some(id)) if !is_discord_id(id) => Err(bad_request(why)),
        _ => Ok(role),
    }
}

/// The pole above the one written, one of the server. `pole_id`, for a pole already
/// there, can't be under itself nor under one of those it leads to.
pub(super) async fn parent_in(
    db: &ADb,
    data_id: &str,
    sent: &Value,
    pole_id: Option<&str>,
) -> Result<ActiveValue<Option<String>>, Failure> {
    let parent = Sent(sent).text("parentHierarchyId")?;
    let Set(Some(parent_id)) = &parent else {
        return Ok(parent);
    };
    if pole_id == Some(parent_id.as_str()) {
        return Err(bad_request("api.staff_pole_own_parent"));
    }
    let poles: Vec<(String, Option<String>)> = search!(Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([Column::Id, Column::ParentHierarchyId])
        .into_tuple()
        .all(db)
        .await?;
    let above: HashMap<&str, Option<&str>> = poles
        .iter()
        .map(|(id, parent)| (id.as_str(), parent.as_deref()))
        .collect();
    if !above.contains_key(parent_id.as_str()) {
        return Err(bad_request("api.staff_pole_parent_not_found"));
    }
    let mut seen = HashSet::new();
    let mut ancestor = Some(parent_id.as_str());
    while let Some(id) = ancestor
        && seen.insert(id)
    {
        if pole_id == Some(id) {
            return Err(bad_request("api.staff_pole_under_its_own"));
        }
        ancestor = above.get(id).copied().flatten();
    }
    Ok(parent)
}
