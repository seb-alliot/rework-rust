//! `POST` and `PATCH /staff/list-panels`: the message of a panel, which names the staff
//! grade by grade.
// Bot: staffListPanelService.ts.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::list_panels::{ListedPanel, PanelInPath};
use crate::enter;
use base_discord::{
    requests::messages::{self, Message, components::Component},
    server_content::channels::{is_of_server, to_write_in},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, length, text};
use entities_team::{
    staff_hierarchy as pole,
    staff_list_panel::{ActiveModel, Entity, Model},
    staff_member, staff_member_hierarchy_grade as pole_grade, staff_role as grade,
};
use guild_core::{access::InGuild, language, network::data_server_of};
use guild_staff_file::stopped;

const LONGEST_TITLE: usize = 100;
/// The text of a message made of containers, with some room for the title.
const LONGEST_LIST: usize = 3800;
const BLUE: u32 = 0x58_65F2;
const NOT_FOUND: &str = "bot.x9_stafflist_err_panel_not_found";

/// What a panel is asked to be.
struct Asked {
    channel_id: String,
    title: String,
    pole_id: Option<String>,
}

impl Asked {
    async fn checked(db: &ADb, member: &InGuild, sent: &Value) -> Result<Self, Failure> {
        let title = cut_text(text(sent.get("title")), LONGEST_TITLE);
        if title.is_empty() {
            return Err(stopped("bot.x9_stafflist_err_title"));
        }
        let channel_id = text(sent.get("channelId"));
        if !is_of_server(channel_id, &member.guild_id).await? {
            return Err(stopped("bot.x9_reminder_err_channel"));
        }
        let pole_id = sent.get("hierarchyId").and_then(Value::as_str);
        let pole_id = pole_id.filter(|id| !id.is_empty());
        if let Some(pole_id) = pole_id {
            let data_id = data_server_of(db, &member.guild_id, pole::Entity).await;
            let known = search!(pole::Entity => Id eq pole_id, GuildId eq data_id)
                .count(db)
                .await?;
            if known == 0 {
                return Err(stopped("bot.x9_stafflist_err_hierarchy"));
            }
        }
        Ok(Self {
            channel_id: channel_id.to_string(),
            title: title.to_string(),
            pole_id: pole_id.map(str::to_string),
        })
    }
}

/// `POST /staff/list-panels`: `{ channelId, title, hierarchyId? }`. For administrators.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let asked = Asked::checked(db, &member, &sent).await?;
    let panel = ActiveModel {
        guild_id: Set(member.guild_id.clone()),
        channel_id: Set(asked.channel_id),
        title: Set(asked.title),
        hierarchy_id: Set(asked.pole_id),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let panel = publish(db, panel).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    let answer = json!({ "panel": ListedPanel::from(&panel) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `PATCH /staff/list-panels/{panel_id}`, with the same body: a panel moved to another
/// channel leaves the one it was in.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PanelInPath { panel_id }): Path<PanelInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let asked = Asked::checked(db, &member, &sent).await?;
    let known = search!(Entity =>
        Id eq panel_id.as_str(), GuildId eq member.guild_id.as_str())
    .first(db)
    .await?
    .ok_or_else(|| stopped(NOT_FOUND))?;
    let has_moved = known.channel_id != asked.channel_id;
    let mut changes = ActiveModel {
        id: Set(panel_id),
        channel_id: Set(asked.channel_id),
        title: Set(asked.title),
        hierarchy_id: Set(asked.pole_id),
        ..Default::default()
    };
    if has_moved {
        changes.message_id = Set(None);
    }
    let panel = changes.update(db).await?;
    if has_moved
        && let Some(message_id) = &known.message_id
        && let Err(error) = messages::remove(&known.channel_id, message_id, "").await
    {
        tracing::warn!(%error, "ancien message d'un panneau de staff non supprimé");
    }
    let panel = publish(db, panel).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "panel": ListedPanel::from(&panel) })).into_response())
}

/// Writes the message of `panel`, or posts it. The mark the bot compares to know whether
/// the list changed is left out: it writes the message once more, then keeps its own.
async fn publish(db: &ADb, panel: Model) -> Result<Model, Failure> {
    let list = list_of(db, &panel).await?;
    let title = format!("# {}", panel.title);
    let parts = vec![
        Component::text(title),
        Component::separator(true),
        Component::text(list),
    ];
    let message = Message::components(vec![Component::container(Some(BLUE), parts)]);
    let channel = to_write_in(&panel.guild_id, &panel.channel_id).await?;
    if channel.is_none() {
        return Err(stopped("bot.x11_panelmessage_channel_unavailable"));
    }
    let message_id = panel.message_id.as_deref();
    let message_id = messages::edit_or_post(&panel.channel_id, message_id, &message).await?;
    let published = ActiveModel {
        id: Set(panel.id),
        message_id: Set(Some(message_id)),
        render_hash: Set(None),
        ..Default::default()
    };
    Ok(published.update(db).await?)
}

/// The staff under each grade, the highest first; without those suspended, nor the
/// grades nobody holds.
async fn list_of(db: &ADb, panel: &Model) -> Result<String, DbErr> {
    let data_id = data_server_of(db, &panel.guild_id, staff_member::Entity).await;
    let mut grades = search!(grade::Entity =>
        GuildId eq data_id.as_str(), Enabled eq true, desc Level, asc SortOrder);
    if let Some(pole_id) = &panel.hierarchy_id {
        grades = grades.filter(grade::Column::HierarchyId.eq(pole_id.as_str()));
    }
    let grades = grades.all(db);
    let staff = grade_of_each(db, &data_id, panel.hierarchy_id.as_deref());
    let (grades, staff) = tokio::try_join!(grades, staff)?;

    let mut holders: HashMap<&str, Vec<String>> = HashMap::new();
    for (user_id, grade) in &staff {
        let line = format!("- <@{user_id}>");
        holders.entry(grade).or_default().push(line);
    }
    let shown: Vec<String> = grades
        .iter()
        .filter_map(|grade| {
            let holders = holders.get(grade.name.as_str())?.join("\n");
            let role = grade.discord_role_id.as_deref();
            let title = match role.filter(|id| !id.is_empty()) {
                Some(role_id) => format!("<@&{role_id}>"),
                None => grade.name.clone(),
            };
            Some(format!("## {title}\n{holders}"))
        })
        .collect();
    if shown.is_empty() {
        let lang = language::spoken_on(db, &panel.guild_id).await;
        return Ok(lang.get("bot.x9_stafflist_empty").into_owned());
    }
    let list = shown.join("\n\n");
    if length(&list) <= LONGEST_LIST {
        return Ok(list);
    }
    let kept = cut_text(&list, LONGEST_LIST);
    let kept = kept.rsplit_once('\n').map_or(kept, |(kept, _)| kept);
    Ok(format!("{kept}\n…"))
}

/// The account and the grade of each member, those longest in the staff first. In a
/// pole, the grade that counts is the one held there.
async fn grade_of_each(
    db: &ADb,
    data_id: &str,
    pole_id: Option<&str>,
) -> Result<Vec<(String, String)>, DbErr> {
    let Some(pole_id) = pole_id else {
        return search!(staff_member::Entity =>
            GuildId eq data_id, SuspendedAt isnull, asc JoinedStaffAt)
        .into_select()
        .select_only()
        .columns([staff_member::Column::UserId, staff_member::Column::Grade])
        .into_tuple()
        .all(db)
        .await;
    };
    pole_grade::Entity::find()
        .inner_join(staff_member::Entity)
        .select_only()
        .column(staff_member::Column::UserId)
        .column(pole_grade::Column::Grade)
        .filter(pole_grade::Column::HierarchyId.eq(pole_id))
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(staff_member::Column::SuspendedAt.is_null())
        .order_by_asc(staff_member::Column::JoinedStaffAt)
        .into_tuple()
        .all(db)
        .await
}
