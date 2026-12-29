//! The roles: a menu read in a message, the hierarchy of the staff, the member role.
use runique::{
    prelude::{serde_json::json, *},
    sea_orm::TransactionTrait,
    utils::aliases::ADb,
};

use crate::findings::{
    RoleChoice,
    roles::{MEMBER_ROLE, StaffRole},
};
use base_database::db::{read_column, short_id};
use base_discord::server_content::server::{self, Member};
use base_discord_people::identities::avatar_of;
use base_web::response::Failure;
use entities_community_life::reaction_role_menu as menu;
use entities_servers::guild;
use entities_team::{staff_hierarchy as pole, staff_role as grade};
use guild_core::{access::InGuild, hold_server};
use guild_reaction_roles::writes::publish_new;
use guild_server_template::known_ids::{self, KnownIds};
use guild_staff_file::{Arrival, Known, Team, bring_in};

const NAME_OF_HIERARCHY: &str = "Repris de Discord";
const AVATAR_SIZE: u16 = 256;

/// Nothing in a channel where Kotbo already has a menu.
pub async fn post_menu(
    engine: &AEngine,
    member: &InGuild,
    channel_id: &str,
    title: &str,
    options: &[RoleChoice],
) -> Result<bool, Failure> {
    let guild_id = member.guild_id.as_str();
    let known = search!(menu::Entity => GuildId eq guild_id, ChannelId eq channel_id)
        .count(&engine.db)
        .await?;
    if known > 0 {
        return Ok(false);
    }
    let sent = json!({ "channelId": channel_id, "title": title, "options": options });
    publish_new(engine, member, &sent).await?;
    Ok(true)
}

/// The hierarchy, then the members who have its roles: without them it would be an empty
/// chart.
pub async fn make_hierarchy(
    engine: &AEngine,
    guild_id: &str,
    ladder: &[StaffRole],
) -> Result<bool, Failure> {
    let team = Team::of(engine, guild_id).await;
    let Some(pole_id) = write_ladder(&team, ladder).await? else {
        return Ok(false);
    };
    if let Err(failure) = bring_holders(&team, &pole_id, ladder).await {
        super::log(guild_id, "staff.hierarchy", failure);
    }
    Ok(true)
}

/// All of it or nothing. `None` where there is a hierarchy already.
async fn write_ladder(team: &Team, ladder: &[StaffRole]) -> Result<Option<String>, DbErr> {
    let data_id = team.data_id.as_str();
    let transaction = team.db().begin().await?;
    hold_server(&transaction, data_id).await?;
    let known = pole::Entity::find()
        .filter(pole::Column::GuildId.eq(data_id))
        .count(&transaction)
        .await?;
    if known > 0 {
        return Ok(None);
    }
    let pole = pole::ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id.to_string()),
        name: Set(NAME_OF_HIERARCHY.to_string()),
        sort_order: Set(0),
        ..Default::default()
    };
    let pole = pole.insert(&transaction).await?;
    let last = grade::Entity::find()
        .select_only()
        .column_as(grade::Column::SortOrder.max(), "last")
        .filter(grade::Column::GuildId.eq(data_id))
        .into_tuple::<Option<i32>>()
        .one(&transaction)
        .await?
        .flatten();
    let mut rank = last.unwrap_or(-1);
    // From the highest: the levels go down to 1.
    let levels = (1..).take(ladder.len()).collect::<Vec<i32>>();
    for (role, level) in ladder.iter().zip(levels.into_iter().rev()) {
        rank += 1;
        let grade = grade::ActiveModel {
            guild_id: Set(data_id.to_string()),
            name: Set(role.name.clone()),
            level: Set(level),
            discord_role_id: Set(Some(role.role_id.clone())),
            color: Set(role.color.clone()),
            sort_order: Set(rank),
            hierarchy_id: Set(Some(pole.id.clone())),
            is_responsable: Set(role.role_id == ladder[0].role_id),
            ..Default::default()
        };
        grade.insert(&transaction).await?;
    }
    transaction.commit().await?;
    Ok(Some(pole.id))
}

/// Each enters once, at the highest of their roles.
async fn bring_holders(team: &Team, pole_id: &str, ladder: &[StaffRole]) -> Result<(), Failure> {
    let guild_id = team.guild_id.as_str();
    let members = server::ask_members(guild_id).await?;
    let mut placed: HashSet<&str> = HashSet::new();
    for role in ladder {
        let holders: Vec<&Member> = members
            .iter()
            .filter(|member| member.has_role(&role.role_id) && placed.insert(member.id()))
            .collect();
        let arrivals: Vec<Arrival> = holders
            .into_iter()
            .map(|member| Arrival {
                user_id: member.id().to_string(),
                known: Known {
                    tag: None,
                    username: Some(member.user.username.clone()),
                    display_name: Some(member.shown_name().to_string()),
                    avatar_url: avatar_of(guild_id, member, AVATAR_SIZE),
                },
            })
            .collect();
        bring_in(team, pole_id, &role.name, &arrivals).await?;
    }
    Ok(())
}

/// Nothing when Kotbo has one that is still on the server. Nobody receives the role here:
/// the setup and the bot read this trace.
pub async fn keep_member_role(db: &ADb, guild_id: &str, role_id: &str) -> Result<bool, Failure> {
    let kept: Option<Option<serde_json::Value>> = read_column::<guild::Entity, _>(
        db,
        guild::Column::ServerTemplateRefs,
        (guild::Column::Id, guild_id),
    )
    .await?;
    let known = known_ids::read(kept.flatten().as_ref());
    if let Some(known) = known.get(MEMBER_ROLE) {
        let server = server::server(guild_id).await?;
        let mut roles = (*server).iter().flat_map(|server| &server.roles);
        if roles.any(|role| role.id == *known) {
            return Ok(false);
        }
    }
    let added = KnownIds::from([(MEMBER_ROLE.to_string(), role_id.to_string())]);
    known_ids::remember_all(db, guild_id, &added).await?;
    Ok(true)
}
