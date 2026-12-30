//! `POST /staff-server`: ties the server the staff works on to the community's. The
//! grades find their role there, made when it is missing, and the members get them.
// Bot: routes/dashboard/staffServer.ts and staffServerService.ts, `createStaffServerLink`.
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::{Condition, TransactionTrait};
use runique::{prelude::*, translation::t};

use super::{
    enter_to_configure,
    inherited_plan::{follow_in, tell_followed},
    links::{forget_ends, link_value},
    matching_roles, role_sync,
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
        return Err(refused("api.staff_link_incomplete"));
    };
    let Ok(sync_mode) = mode.parse::<StaffServerSyncMode>() else {
        return Err(refused("api.payload_invalid"));
    };
    let main_id = member.guild_id.as_str();
    let hierarchy_id = named("hierarchyId");
    check(db, main_id, staff_id, &member.session.user_id, hierarchy_id).await?;

    let own = |field: &str| named(field).map(str::to_string);
    let data_id = data_server_of(db, staff_id, economy_config::Entity).await;
    let transaction = db.begin().await?;
    let tied = link::ActiveModel {
        main_guild_id: Set(main_id.to_string()),
        staff_guild_id: Set(staff_id.to_string()),
        sync_mode: Set(sync_mode),
        hierarchy_id: Set(hierarchy_id.map(str::to_string)),
        simple_staff_role_id: Set(own("simpleStaffRoleId")),
        main_log_channel_id: Set(own("mainLogChannelId")),
        staff_log_channel_id: Set(own("staffLogChannelId")),
        created_by_user_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(&transaction)
    .await
    .map_err(refused_by_rule)?;
    let followed = follow_in(&transaction, staff_id, data_id).await?;
    transaction.commit().await?;
    forget_ends(&engine, main_id, staff_id).await;
    tell_followed(&engine, staff_id, followed).await;

    // Gone through to the end even when the page is left meanwhile.
    let done = tokio::spawn(async move { pair_and_copy(&engine, &tied).await });
    let answer = done.await.map_err(|cause| {
        tracing::error!(%cause, "mise en place d'un serveur staff interrompue");
        Failure::refused(
            StatusCode::INTERNAL_SERVER_ERROR,
            &t("api.staff_link_setup_failed"),
        )
    })??;
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// The link is there whatever becomes of its roles: what fails is counted.
async fn pair_and_copy(engine: &AEngine, tied: &link::Model) -> Result<Value, Failure> {
    let db = &engine.db;
    let paired = matching_roles::pair(db, tied).await?;
    forget_ends(engine, &tied.main_guild_id, &tied.staff_guild_id).await;
    let synced = role_sync::copy_all(db, &tied.id).await?;
    let mut answer = link_value(db, tied).await?;
    answer["autoSetup"] = json!(paired);
    answer["initialSync"] = json!(synced);
    Ok(answer)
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
        return Err(refused("api.staff_link_bot_missing"));
    };
    let lang = language::spoken_on(db, main_id).await;
    let because = |key: &str| Failure::refused(StatusCode::BAD_REQUEST, &lang.get(key));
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

fn refused(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}
