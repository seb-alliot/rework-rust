//! `POST /staff-server`: ties the server the staff works on to the community's. The
//! grades find their role there, made when it is missing, and the members get them.
// Bot: routes/dashboard/staffServer.ts and staffServerService.ts, `createStaffServerLink`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{Condition, TransactionTrait},
};

use super::{
    enter_to_configure,
    inherited_plan::{follow_in, tell_followed},
    links::{forget_ends, link_value},
    matching_roles::{self, Paired},
    role_sync::{self, Copied},
};
use base_discord::server_content::server::{ask_member, server};
use base_web::{
    request::JsonBody,
    response::{Failure, refused_by_rule},
};
use entities_games::economy_config;
use entities_team::{
    staff_hierarchy as hierarchy, staff_server_link as link, staff_server_link::StaffServerSyncMode,
};
use guild_core::{access::Own, language, network::data_server_of};

/// `{ staffGuildId, syncMode, hierarchyId?, simpleStaffRoleId?, mainLogChannelId?,
/// staffLogChannelId? }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let named = |field: &str| {
        sent.get(field)
            .and_then(Value::as_str)
            .filter(|said| !said.is_empty())
    };
    let (Some(staff_id), Some(mode)) = (named("staffGuildId"), named("syncMode")) else {
        return Err(Failure::wrong("api.staff_link_incomplete"));
    };
    let Ok(sync_mode) = mode.parse::<StaffServerSyncMode>() else {
        return Err(Failure::wrong("api.payload_invalid"));
    };
    let main_id = member.guild_id.as_str();
    let asked = NewLink {
        main_id,
        staff_id,
        author_id: &member.session.user_id,
        sync_mode,
        hierarchy_id: named("hierarchyId"),
        simple_staff_role_id: named("simpleStaffRoleId"),
        main_log_channel_id: named("mainLogChannelId"),
        staff_log_channel_id: named("staffLogChannelId"),
    };
    let tied = tie(&engine, asked).await?;

    // Gone through to the end even when the page is left meanwhile.
    let done = tokio::spawn(async move { answer_with_roles(&engine, &tied).await });
    let answer = done.await.map_err(|cause| {
        tracing::error!(%cause, "mise en place d'un serveur staff interrompue");
        Failure::because(
            StatusCode::INTERNAL_SERVER_ERROR,
            "api.staff_link_setup_failed",
        )
    })??;
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

async fn answer_with_roles(engine: &AEngine, tied: &link::Model) -> Result<Value, Failure> {
    let (paired, copied) = pair_and_copy(engine, tied).await?;
    let mut answer = link_value(&engine.db, tied).await?;
    answer["autoSetup"] = json!(paired);
    answer["initialSync"] = json!(copied);
    Ok(answer)
}

pub struct NewLink<'a> {
    /// The community's server.
    pub main_id: &'a str,
    pub staff_id: &'a str,
    pub author_id: &'a str,
    pub sync_mode: StaffServerSyncMode,
    /// `None` for all of them.
    pub hierarchy_id: Option<&'a str>,
    pub simple_staff_role_id: Option<&'a str>,
    pub main_log_channel_id: Option<&'a str>,
    pub staff_log_channel_id: Option<&'a str>,
}

/// Ties both servers. Their roles come after: [`pair_and_copy`].
pub async fn tie(engine: &AEngine, asked: NewLink<'_>) -> Result<link::Model, Failure> {
    let db = &engine.db;
    let (main_id, staff_id) = (asked.main_id, asked.staff_id);
    check(db, main_id, staff_id, asked.author_id, asked.hierarchy_id).await?;

    let own = |id: Option<&str>| id.map(str::to_string);
    let data_id = data_server_of(db, staff_id, economy_config::Entity).await;
    let transaction = db.begin().await?;
    let tied = link::ActiveModel {
        main_guild_id: Set(main_id.to_string()),
        staff_guild_id: Set(staff_id.to_string()),
        sync_mode: Set(asked.sync_mode),
        hierarchy_id: Set(own(asked.hierarchy_id)),
        simple_staff_role_id: Set(own(asked.simple_staff_role_id)),
        main_log_channel_id: Set(own(asked.main_log_channel_id)),
        staff_log_channel_id: Set(own(asked.staff_log_channel_id)),
        created_by_user_id: Set(asked.author_id.to_string()),
        ..Default::default()
    }
    .insert(&transaction)
    .await
    .map_err(refused_by_rule)?;
    let followed = follow_in(&transaction, staff_id, data_id).await?;
    transaction.commit().await?;
    forget_ends(engine, main_id, staff_id).await;
    tell_followed(engine, staff_id, followed).await;
    Ok(tied)
}

/// Gives the grades their role on the staff's server, and the members theirs. The link is
/// there whatever becomes of its roles: what fails is counted.
pub async fn pair_and_copy(
    engine: &AEngine,
    tied: &link::Model,
) -> Result<(Paired, Copied), Failure> {
    let db = &engine.db;
    let paired = matching_roles::pair(db, tied).await?;
    forget_ends(engine, &tied.main_guild_id, &tied.staff_guild_id).await;
    Ok((paired, role_sync::copy_all(db, &tied.id).await?))
}

/// Why both servers can't be tied, in the language of the community's.
async fn check(
    db: &ADb,
    main_id: &str,
    staff_id: &str,
    author_id: &str,
    hierarchy_id: Option<&str>,
) -> Result<(), Failure> {
    let staff_server = server(staff_id).await?;
    let Some(staff_server) = (*staff_server).as_ref() else {
        return Err(Failure::wrong("api.staff_link_bot_missing"));
    };
    let lang = language::spoken_on(db, main_id).await;
    let because = |key: &str| Failure::wrong_saying(&lang.get(key));
    if main_id == staff_id {
        return Err(because("bot.x9_ss_err_same"));
    }
    // The staff's server is given roles and loses some: one of its administrators has to
    // be who ties it.
    let author = ask_member(staff_id, author_id).await?;
    if !author.is_some_and(|author| staff_server.is_admin(&author)) {
        return Err(because("bot.x9_ss_err_admin"));
    }

    // A server is either a community's or a staff's.
    let reversed = Condition::any()
        .add(link::Column::StaffGuildId.eq(main_id))
        .add(link::Column::MainGuildId.eq(staff_id));
    let reversed = link::Entity::find()
        .select_only()
        .column(link::Column::StaffGuildId)
        .filter(reversed)
        .into_tuple::<String>()
        .one(db)
        .await?;
    if let Some(staff_of_other) = reversed {
        return Err(because(if staff_of_other == main_id {
            "bot.x9_ss_err_is_staff"
        } else {
            "bot.x9_ss_err_is_main"
        }));
    }

    let mut same = search!(link::Entity => MainGuildId eq main_id, StaffGuildId eq staff_id);
    if let Some(id) = hierarchy_id {
        let data_id = data_server_of(db, main_id, hierarchy::Entity).await;
        let own = search!(hierarchy::Entity => Id eq id, GuildId eq data_id);
        if own.count(db).await? == 0 {
            return Err(because("bot.x9_ss_err_hierarchy"));
        }
        same = same.filter(link::Column::HierarchyId.eq(id));
    } else {
        same = same.filter(link::Column::HierarchyId.is_null());
    }
    if same.count(db).await? > 0 {
        return Err(because("bot.x9_ss_err_exists"));
    }
    Ok(())
}
