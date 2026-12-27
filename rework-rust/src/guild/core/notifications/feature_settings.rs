//! `GET …/notifications/features`: the line of every section (channel, role,
//! journal) with who may do what in it. Many pages read it to find their own.
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_query::Query as Statement;

use crate::{
    access::InGuild,
    features, modules,
    staff_rows::{LevelRule, NotificationTarget, RoleRule, SectionSettings},
};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_settings::{
    dashboard_feature_config as settings, dashboard_feature_role_access as role_rule,
    dashboard_role_access as level_rule, mcp_api_key, mcp_key_feature_access as key_rule,
    notification_target as target,
};

#[derive(Serialize)]
struct FeaturesAnswer<'a> {
    features: Vec<Section<'a>>,
}

/// A section, with every rule about it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Section<'a> {
    #[serde(flatten)]
    settings: SectionSettings<'a>,
    role_access: Vec<LevelRule<'a>>,
    role_access_by_role: Vec<RoleRule<'a>>,
    notification_targets: Vec<NotificationTarget<'a>>,
    key_access: Vec<KeyRule<'a>>,
}

/// What an MCP key may do in a section.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyRule<'a> {
    id: &'a str,
    guild_id: &'a str,
    key_id: &'a str,
    feature_key: &'a str,
    can_view: bool,
    can_moderate: bool,
    can_configure: bool,
    can_delete: bool,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a key_rule::Model> for KeyRule<'a> {
    fn from(rule: &'a key_rule::Model) -> Self {
        Self {
            id: &rule.id,
            guild_id: &rule.guild_id,
            key_id: &rule.key_id,
            feature_key: &rule.feature_key,
            can_view: rule.can_view,
            can_moderate: rule.can_moderate,
            can_configure: rule.can_configure,
            can_delete: rule.can_delete,
            created_at: IsoDate(rule.created_at),
            updated_at: IsoDate(rule.updated_at),
        }
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    // Adds the lines the server misses, as opening the dashboard does.
    if features::of_server_named(db, guild_id).await?.is_none() {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }

    let (lines, level_rules, role_rules, targets, key_rules) = tokio::try_join!(
        settings::Entity::find()
            .filter(settings::Column::GuildId.eq(guild_id))
            .order_by_asc(settings::Column::CreatedAt)
            .all(db),
        level_rule::Entity::find()
            .filter(level_rule::Column::GuildId.eq(guild_id))
            .order_by_asc(level_rule::Column::StaffRoleLevel)
            .all(db),
        role_rule::Entity::find()
            .filter(role_rule::Column::GuildId.eq(guild_id))
            .order_by_asc(role_rule::Column::RoleId)
            .all(db),
        target::Entity::find()
            .filter(target::Column::GuildId.eq(guild_id))
            .all(db),
        key_rules(db, guild_id),
    )?;

    let mut level_rules = by_section(&level_rules, |rule| &rule.feature_id);
    let mut role_rules = by_section(&role_rules, |rule| &rule.feature_id);
    let mut targets = by_section(&targets, |target| &target.feature_id);
    let mut key_rules = by_section(&key_rules, |rule| &rule.feature_key);
    let features = lines
        .iter()
        .filter(|line| is_listed(&line.feature_key))
        .map(|line| Section {
            settings: line.into(),
            role_access: level_rules.remove(line.id.as_str()).unwrap_or_default(),
            role_access_by_role: role_rules.remove(line.id.as_str()).unwrap_or_default(),
            notification_targets: targets.remove(line.id.as_str()).unwrap_or_default(),
            key_access: key_rules
                .remove(line.feature_key.as_str())
                .unwrap_or_default(),
        })
        .collect();
    Ok(Json(FeaturesAnswer { features }).into_response())
}

/// The `lines` under the section each is about, in the same order.
fn by_section<'a, Line, Shown: From<&'a Line>>(
    lines: &'a [Line],
    section_of: impl Fn(&'a Line) -> &'a String,
) -> HashMap<&'a str, Vec<Shown>> {
    let mut by_section: HashMap<&str, Vec<Shown>> = HashMap::new();
    for line in lines {
        by_section
            .entry(section_of(line))
            .or_default()
            .push(line.into());
    }
    by_section
}

/// A module that decides alone who reaches it, or one withdrawn from the
/// product, has no line to show.
pub fn is_listed(key: &str) -> bool {
    if modules::is_restricted(key) {
        return false;
    }
    !modules::find(key).is_some_and(|module| module.paused && !module.core)
}

/// What the MCP keys still in use may do, section by section.
async fn key_rules(db: &ADb, guild_id: &str) -> Result<Vec<key_rule::Model>, DbErr> {
    let active_keys = Statement::select()
        .column(mcp_api_key::Column::Id)
        .from(mcp_api_key::Entity)
        .and_where(mcp_api_key::Column::IsActive.eq(true))
        .to_owned();
    key_rule::Entity::find()
        .filter(key_rule::Column::GuildId.eq(guild_id))
        .filter(key_rule::Column::KeyId.in_subquery(active_keys))
        .order_by_asc(key_rule::Column::KeyId)
        .all(db)
        .await
}
