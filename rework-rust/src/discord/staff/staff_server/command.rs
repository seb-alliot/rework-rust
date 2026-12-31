//! `/staffserver`: ties the server of the staff to the community's, and pairs their roles
//! (`apps/bot/src/commands/admin/staffserver.ts`).
use runique::{prelude::*, translation::Lang};

use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message},
    server_content::server,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        embeds,
        panels::{PRIMARY, WARNING},
    },
    sending::calls::CommandCall,
};
use entities_team::{
    staff_server_link as link, staff_server_link::StaffServerSyncMode,
    staff_server_role_mapping as mapping,
};
use guild_staff_server::{
    ends_of,
    links::{forget_ends, undo},
    new_link::{NewLink, pair_and_copy, tie},
    role_mappings,
    role_sync::copy_all,
};

use crate::following::name_of;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    match call.path().as_slice() {
        ["setup"] => set_up(call, guild_id).await,
        ["mapping"] => pair_roles(call, guild_id).await,
        ["unmap"] => unpair_roles(call, guild_id).await,
        ["list"] => list(call, guild_id).await,
        ["sync"] => copy_now(call, guild_id).await,
        ["remove"] => remove(call, guild_id).await,
        _ => Ok(()),
    }
}

/// `name`: the end of the name of the text.
fn word(lang: Lang, name: &str) -> String {
    said(lang, &format!("b4_staffserver_{name}"))
}

fn worded(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    said_with(lang, &format!("b4_staffserver_{name}"), values)
}

async fn refuse(call: &CommandCall, why: String) -> Result<(), Failed> {
    let refusal = embeds::failure(call.lang, &said(call.lang, "b4_error"), why).await;
    call.edit_answer(&Message::embed(refusal)).await
}

async fn succeed(call: &CommandCall, title: &str, text: String) -> Result<(), Failed> {
    let answer = embeds::success(call.lang, &word(call.lang, title), text).await;
    call.edit_answer(&Message::embed(answer)).await
}

async fn say(call: &CommandCall, color: u32, text: &str) -> Result<(), Failed> {
    let told = Embed {
        description: Some(word(call.lang, text)),
        color,
        ..Embed::default()
    };
    call.edit_answer(&Message::embed(told)).await
}

fn name_of_mode(lang: Lang, mode: &StaffServerSyncMode) -> String {
    let name = match mode {
        StaffServerSyncMode::MainToStaff => "mode_main_to_staff",
        StaffServerSyncMode::StaffToMain => "mode_staff_to_main",
        StaffServerSyncMode::Bidirectional => "mode_bidirectional",
    };
    word(lang, name)
}

async fn set_up(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let lang = call.lang;
    let (Some(staff_id), Some(mode)) = (call.text("staff-server"), call.text("mode")) else {
        return Ok(());
    };
    let Ok(sync_mode) = mode.parse::<StaffServerSyncMode>() else {
        return Ok(());
    };
    // An identifier that isn't one of a server is refused before Discord is asked.
    let staff = server::server(staff_id).await;
    let Some(staff) = staff.as_deref().ok().and_then(Option::as_ref) else {
        return refuse(call, word(lang, "bot_not_present")).await;
    };

    let simple_role = call
        .role("simple-staff-role")
        .map(|role| role.id.to_string());
    let main_log = call
        .channel("main-log")
        .map(|channel| channel.id.to_string());
    let hierarchy_id = call.text("hierarchy");
    let mode_name = name_of_mode(lang, &sync_mode);
    let asked = NewLink {
        main_id: guild_id,
        staff_id,
        author_id: &call.user_id,
        sync_mode,
        hierarchy_id,
        simple_staff_role_id: simple_role.as_deref(),
        main_log_channel_id: main_log.as_deref(),
        staff_log_channel_id: call.text("staff-log"),
    };
    let tied = match tie(&call.engine, asked).await {
        Ok(tied) => tied,
        Err(refusal @ Failure::Refused(..)) => {
            let why = refusal.said().unwrap_or_default();
            return refuse(call, why).await;
        }
        Err(failure) => return Err(failure.into()),
    };
    say(call, WARNING, "link_created_progress").await?;

    let (paired, copied) = pair_and_copy(&call.engine, &tied).await?;
    let counted = [
        paired.matched,
        paired.created,
        paired.failed,
        copied.synced,
        copied.errors,
    ];
    let [matched, created, failed, synced, errors] = counted.map(|count| count.to_string());
    let failed = match paired.failed {
        0 => String::new(),
        _ => worded(lang, "setup_failed_line", &[("failed", &failed)]),
    };
    let every_role = word(lang, "all");
    let role = simple_role.map(|role| format!("<@&{role}>"));
    let values = [
        ("staffName", staff.name.as_str()),
        ("syncMode", &mode_name),
        ("hierarchy", hierarchy_id.unwrap_or(&every_role)),
        (
            "simpleRole",
            &role.unwrap_or_else(|| word(lang, "not_configured")),
        ),
        ("linkId", &tied.id),
        ("matched", &matched),
        ("created", &created),
        ("staffName2", &staff.name),
        ("failedLine", &failed),
        ("synced", &synced),
        ("errors", &errors),
    ];
    let text = worded(lang, "setup_success_desc", &values);
    succeed(call, "setup_success_title", text).await
}

async fn pair_roles(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let link_id = call.text("link-id").unwrap_or_default();
    let main_role = call.role("main-role").map(|role| role.id.to_string());
    let staff_role = call.text("staff-role");
    if main_role.is_none() && staff_role.is_none() {
        return refuse(call, word(lang, "mapping_need_role")).await;
    }
    let Some((main_id, staff_id)) = ends_of(db, guild_id, link_id).await? else {
        return refuse(call, word(lang, "link_not_found")).await;
    };

    let grade_id = call.text("staff-role-id");
    let pair = role_mappings::write(db, link_id, grade_id, main_role.as_deref(), staff_role);
    let pair = pair.await?;
    forget_ends(&call.engine, &main_id, &staff_id).await;
    let unspecified = || word(lang, "unspecified");
    let main_role = main_role.map_or_else(unspecified, |role| format!("<@&{role}>"));
    let staff_role = staff_role.map_or_else(unspecified, |role| format!("`{role}`"));
    let values = [
        ("mappingId", pair.id.as_str()),
        ("mainRole", &main_role),
        ("staffRole", &staff_role),
    ];
    let text = worded(lang, "mapping_added_desc", &values);
    succeed(call, "mapping_added_title", text).await
}

async fn unpair_roles(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let mapping_id = call.text("mapping-id").unwrap_or_default();
    let pair = mapping::Entity::find_by_id(mapping_id).one(db).await?;
    let ends = match &pair {
        Some(pair) => ends_of(db, guild_id, &pair.link_id).await?,
        None => None,
    };
    let Some((main_id, staff_id)) = ends else {
        return refuse(call, word(lang, "link_not_found")).await;
    };
    mapping::Entity::delete_by_id(mapping_id).exec(db).await?;
    forget_ends(&call.engine, &main_id, &staff_id).await;
    let text = worded(lang, "mapping_removed_desc", &[("mappingId", mapping_id)]);
    succeed(call, "mapping_removed_title", text).await
}

async fn list(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    const SHOWN_OF_ID: usize = 8;

    let (db, lang) = (&call.engine.db, call.lang);
    let links = search!(link::Entity =>
        or(MainGuildId eq guild_id, StaffGuildId eq guild_id), desc CreatedAt)
    .all(db)
    .await?;
    if links.is_empty() {
        return say(call, PRIMARY, "none_linked").await;
    }
    let ids = links.iter().map(|link| link.id.as_str());
    let pairs: Vec<String> = mapping::Entity::find()
        .select_only()
        .column(mapping::Column::LinkId)
        .filter(mapping::Column::LinkId.is_in(ids))
        .into_tuple()
        .all(db)
        .await?;

    let mut lines = Vec::with_capacity(links.len());
    for link in &links {
        let (other_id, role) = if link.main_guild_id == guild_id {
            (&link.staff_guild_id, "role_main")
        } else {
            (&link.main_guild_id, "role_staff")
        };
        let mark = if link.enabled { "🟢" } else { "🔴" };
        let id: String = link.id.chars().take(SHOWN_OF_ID).collect();
        let (name, role) = (name_of(other_id).await, word(lang, role));
        let count = pairs.iter().filter(|link_id| **link_id == link.id).count();
        let count = count.to_string();
        let mode = name_of_mode(lang, &link.sync_mode);
        let values = [("mode", mode.as_str()), ("mappingCount", &count)];
        let how = worded(lang, "list_line_mode", &values);
        lines.push(format!("{mark} `{id}` **{name}** ({role})\n{how}"));
    }
    let count = links.len().to_string();
    let listed = Embed {
        title: word(lang, "list_title"),
        description: Some(lines.join("\n\n")),
        color: PRIMARY,
        footer: Some(worded(lang, "list_footer", &[("count", &count)])),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    call.edit_answer(&Message::embed(listed)).await
}

async fn copy_now(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let link_id = call.text("link-id").unwrap_or_default();
    if ends_of(db, guild_id, link_id).await?.is_none() {
        return refuse(call, word(lang, "link_not_found")).await;
    }
    say(call, WARNING, "sync_progress").await?;
    let copied = copy_all(db, link_id).await?;
    let (synced, errors) = (copied.synced.to_string(), copied.errors.to_string());
    let values = [("synced", synced.as_str()), ("errors", &errors)];
    let text = worded(lang, "sync_done_desc", &values);
    succeed(call, "sync_done_title", text).await
}

async fn remove(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let (engine, lang) = (&call.engine, call.lang);
    let link_id = call.text("link-id").unwrap_or_default();
    let Some(ends) = ends_of(&engine.db, guild_id, link_id).await? else {
        return refuse(call, word(lang, "link_not_found")).await;
    };
    undo(engine, link_id, &ends).await?;
    let text = worded(lang, "link_removed_desc", &[("linkId", link_id)]);
    succeed(call, "link_removed_title", text).await
}
