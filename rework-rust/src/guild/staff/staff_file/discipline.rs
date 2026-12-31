//! Warning a member of the staff, and keeping someone out of it for good.
// Bot: staffManagementService.ts, `issueStaffWarning` and `blacklistStaff`.
use runique::prelude::*;

use super::{
    Team, discord_roles::take_back, line_named, membership::about_profile, on_server, stopped,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_team::{
    staff_blacklist, staff_hierarchy as pole, staff_member,
    staff_member_hierarchy_grade as pole_grade, staff_warning,
};
use guild_core::{language, network::data_server};
use guild_members::member_file::member_profile::linked_accounts;
use member_notifications::{
    kinds::{BLACKLISTED, Severity, WARNING_ISSUED, WARNING_RECEIVED},
    sending::{Notice, Ways, send_or_log, send_to_each},
};

/// What someone who was never in the staff is written with, to be kept out of it.
const KEPT_OUT: &str = "Blacklisted";

pub struct NewWarning<'a> {
    /// Their line in the staff or their Discord account.
    pub member: &'a str,
    /// The Discord account of who warns.
    pub issuer_id: &'a str,
    pub reason: &'a str,
    pub expires_at: Option<NaiveDateTime>,
}

/// Warns a member of the staff: they are told, and so are who warned them and the
/// heads of their poles.
pub async fn warn(team: &Team, new: NewWarning<'_>) -> Result<staff_warning::Model, Failure> {
    let db = team.db();
    let line = line_named(db, &team.data_id, new.member).await?;
    let line = line.ok_or_else(|| stopped("api.staff_warning_member_not_found"))?;
    let warning = staff_warning::ActiveModel {
        guild_id: Set(team.data_id.clone()),
        staff_user_id: Set(line),
        issued_by_user_id: Set(new.issuer_id.to_string()),
        reason: Set(new.reason.to_string()),
        expires_at: Set(new.expires_at),
        ..Default::default()
    }
    .insert(db)
    .await?;
    if let Err(error) = tell_warning(team, &warning.staff_user_id, &new).await {
        tracing::warn!(%error, "avertissement non annoncé");
    }
    Ok(warning)
}

async fn tell_warning(team: &Team, line: &str, new: &NewWarning<'_>) -> Result<(), DbErr> {
    let db = team.db();
    let warned = staff_member::Entity::find_by_id(line).one(db);
    let heads = pole_grade::Entity::find()
        .select_only()
        .column(pole::Column::ResponsableUserId)
        .inner_join(pole::Entity)
        .filter(pole_grade::Column::StaffMemberId.eq(line))
        .into_tuple::<Option<String>>()
        .all(db);
    let issuer = search!(staff_member::Entity =>
        GuildId eq team.data_id.as_str(), UserId eq new.issuer_id)
    .first(db);
    let (warned, heads, issuer) = tokio::try_join!(warned, heads, issuer)?;
    let Some(warned) = warned else {
        return Ok(());
    };

    let lang = language::chosen(db, &team.guild_id).await;
    let title = lang.get("bot.y4_staffMgmt_warn_title");
    let message = lang.get("bot.y4_staffMgmt_warn_msg");
    let message = message.replace("{reason}", new.reason);
    let text = (&*title, message.as_str());
    let notice = Notice {
        actor_id: Some(new.issuer_id),
        ..about_profile(
            team,
            &warned.user_id,
            &WARNING_RECEIVED,
            text,
            Severity::Warning,
        )
    };
    send_or_log(db, notice, Ways::default()).await;

    let an_admin = lang.get("bot.y4_staffMgmt_an_admin");
    let issuer = issuer.as_ref().and_then(name_of).unwrap_or(&an_admin);
    let name = name_of(&warned).unwrap_or_default();
    let title = lang.get("bot.y4_staffMgmt_warn_issued_title");
    let title = title.replace("{name}", name);
    let message = lang
        .get("bot.y4_staffMgmt_warn_issued_msg")
        .replace("{issuer}", issuer)
        .replace("{name}", name)
        .replace("{reason}", new.reason);
    let notice = Notice {
        link: Some("/staff-management"),
        actor_id: Some(new.issuer_id),
        ..about_profile(
            team,
            new.issuer_id,
            &WARNING_ISSUED,
            (&title, &message),
            Severity::Warning,
        )
    };
    // Who is warned already got their own message.
    let others: Vec<&str> = std::iter::once(new.issuer_id)
        .chain(heads.iter().filter_map(Option::as_deref))
        .filter(|user_id| !user_id.is_empty() && *user_id != warned.user_id)
        .collect();
    send_to_each(db, others, &notice, Ways::default).await;
    Ok(())
}

fn name_of(member: &staff_member::Model) -> Option<&str> {
    let names = [member.display_name.as_deref(), member.username.as_deref()];
    names.into_iter().flatten().find(|name| !name.is_empty())
}

/// Keeps someone out of the staff, with all their linked accounts: those who aren't in
/// it get a line of their own, and everyone loses the Discord roles of the staff.
/// Gives back the line about the account that was named.
pub async fn blacklist(
    team: &Team,
    user_id: &str,
    issuer_id: &str,
    reason: &str,
    ends_at: Option<NaiveDateTime>,
) -> Result<staff_blacklist::Model, Failure> {
    let db = team.db();
    let data_id = data_server(db, &team.guild_id).await;
    let mut accounts = linked_accounts::of_member_or_alone(db, &data_id, user_id).await;
    // The named one first: it is the one answered.
    accounts.retain(|account| account != user_id);
    accounts.insert(0, user_id.to_string());

    // The page may name a line of the staff rather than an account.
    let mut kept_out: Vec<staff_member::Model> = Vec::with_capacity(accounts.len());
    for account in &accounts {
        let member = line_to_keep_out(team, account).await?;
        if !kept_out.iter().any(|known| known.id == member.id) {
            kept_out.push(member);
        }
    }
    let rows: Vec<_> = kept_out
        .iter()
        .map(|member| staff_blacklist::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.clone()),
            staff_user_id: Set(member.id.clone()),
            issued_by_user_id: Set(issuer_id.to_string()),
            reason: Set(reason.to_string()),
            start_date: Set(now()),
            end_date: Set(ends_at),
            created_at: Set(now()),
            updated_at: Set(now()),
            ..Default::default()
        })
        .collect();
    let written = staff_blacklist::Entity::insert_many(rows)
        .exec_with_returning(db)
        .await?;
    let named = kept_out.first().map(|member| member.id.as_str());
    let answered = written
        .into_iter()
        .find(|row| Some(row.staff_user_id.as_str()) == named)
        .ok_or(DbErr::RecordNotInserted)?;

    let user_ids: Vec<&str> = kept_out
        .iter()
        .map(|member| member.user_id.as_str())
        .collect();
    take_back(team, &user_ids, false).await;

    let lang = language::chosen(db, &team.guild_id).await;
    let title = lang.get("bot.y4_staffMgmt_bl_title");
    let message = lang.get("bot.y4_staffMgmt_bl_msg");
    let message = message.replace("{reason}", reason);
    let text = (&*title, message.as_str());
    let notice = about_profile(team, user_id, &BLACKLISTED, text, Severity::Error);
    send_to_each(db, user_ids, &notice, Ways::default).await;
    Ok(answered)
}

/// The line of someone in the staff, a new one for who never was.
async fn line_to_keep_out(team: &Team, account: &str) -> Result<staff_member::Model, Failure> {
    let db = team.db();
    if let Some(line) = line_named(db, &team.data_id, account).await?
        && let Some(member) = staff_member::Entity::find_by_id(line).one(db).await?
    {
        return Ok(member);
    }
    let known = match on_server(&team.guild_id, account).await {
        Ok(known) => known.unwrap_or_default(),
        Err(error) => {
            tracing::warn!(%error, "nom d'un membre blacklisté illisible");
            Default::default()
        }
    };
    let member = staff_member::ActiveModel {
        guild_id: Set(team.data_id.clone()),
        user_id: Set(account.to_string()),
        grade: Set(KEPT_OUT.to_string()),
        username: Set(Some(
            known.username.unwrap_or_else(|| format!("User_{account}")),
        )),
        display_name: Set(Some(
            known
                .display_name
                .unwrap_or_else(|| format!("User {account}")),
        )),
        avatar_url: Set(Some(known.avatar_url.unwrap_or_default())),
        ..Default::default()
    };
    Ok(member.insert(db).await?)
}
