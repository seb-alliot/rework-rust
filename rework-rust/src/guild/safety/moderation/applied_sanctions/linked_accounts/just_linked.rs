//! What the account of a member who has others owes once linked, when it arrives or when it
//! writes: the sanction still running on another one, and the quarantine when each member
//! has a single account.
// Bot: linkedSanctionService.ts, `onAccountsLinked`, `enforceOneAccount`,
// `enforceGroupSanction`.
use runique::prelude::*;

use super::{
    super::{Deed, Order, Person, Reach, Source, apply, jail},
    Settings, accounts_of, announced,
    copies::Copying,
    main_of, settings_of,
};
use base_discord::{
    members::bans,
    rights::{permissions::ADMINISTRATOR, reach::BotReach},
    server_content::server::{self, Member},
};
use base_memory::short_memory::ShortMemory;
use base_web::response::Failure;
use entities_sanctions::{
    linked_account::{Column, Entity, LinkedAccountStatus},
    sanction::{self, SanctionStatus, SanctionType},
};
use guild_core::{
    language,
    network::{data_server, data_server_of},
};

/// The bans looked at to find one that still holds.
const BANS_READ: u64 = 5;

/// `data_id` is the server whose links between accounts are read.
pub async fn catch_up(db: &ADb, guild_id: &str, data_id: &str, user_ids: &[&str]) {
    let settings = match settings_of(db, guild_id).await {
        Ok(settings) => settings,
        Err(error) => {
            tracing::warn!(%error, guild_id, "réglages des comptes liés non lus");
            return;
        }
    };
    for user_id in user_ids {
        if let Err(error) = catch_up_one(db, guild_id, data_id, user_id, &settings).await {
            tracing::warn!(?error, guild_id, user_id, "compte lié non rattrapé");
        }
    }
}

async fn catch_up_one(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
    settings: &Settings,
) -> Result<(), Failure> {
    if !settings.one_account_each && !settings.traps {
        return Ok(());
    }
    let member = server::ask_member(guild_id, user_id).await?;
    let Some(member) = member.filter(|member| !member.user.bot) else {
        return Ok(());
    };
    let accounts = accounts_of(db, data_id, user_id).await?;
    if accounts.len() < 2 {
        return Ok(());
    }
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let sanction_data_id = sanction_data_id.as_str();
    if settings.one_account_each {
        hold_second_account(
            db,
            guild_id,
            (data_id, sanction_data_id),
            &member,
            &accounts,
        )
        .await?;
    }
    if settings.traps {
        share_running(db, (guild_id, sanction_data_id), &accounts, settings).await?;
    }
    Ok(())
}

/// The accounts confirmed to be somebody's among others, by server: every message asks.
static LINKED: LazyLock<ShortMemory<HashSet<String>>> =
    LazyLock::new(|| ShortMemory::of_servers(Duration::from_secs(60)));

/// All the accounts of a member who has several, theirs first.
async fn linked_to(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
) -> Result<Option<Vec<String>>, DbErr> {
    let linked = LINKED.recent(guild_id, async {
        let links = search!(Entity =>
            GuildId eq data_id, Status eq LinkedAccountStatus::Validated)
        .into_select()
        .select_only()
        .columns([Column::User1Id, Column::User2Id])
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
        let accounts = links
            .into_iter()
            .flat_map(|(first, second)| [first, second]);
        Ok::<HashSet<String>, DbErr>(accounts.collect())
    });
    if !linked.await?.contains(user_id) {
        return Ok(None);
    }
    let accounts = accounts_of(db, data_id, user_id).await?;
    Ok(Some(accounts).filter(|accounts| accounts.len() > 1))
}

/// A member arrived: the sanction of their group, else the quarantine of a second account.
pub async fn on_arrival(db: &ADb, guild_id: &str, member: &Member) -> Result<(), Failure> {
    let data_id = data_server(db, guild_id).await;
    if member.user.bot {
        return Ok(());
    }
    let Some(accounts) = linked_to(db, guild_id, &data_id, member.id()).await? else {
        return Ok(());
    };
    let settings = settings_of(db, guild_id).await?;
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let sanction_data_id = sanction_data_id.as_str();
    let is_followed = (settings.traps || settings.on_arrival)
        && share_running(db, (guild_id, sanction_data_id), &accounts, &settings).await?;
    if !is_followed && settings.one_account_each {
        let data_ids = (data_id.as_str(), sanction_data_id);
        hold_second_account(db, guild_id, data_ids, member, &accounts).await?;
    }
    Ok(())
}

/// A member wrote: where the server sets traps, the sanction of their group.
pub async fn on_message(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), Failure> {
    let data_id = data_server(db, guild_id).await;
    let Some(accounts) = linked_to(db, guild_id, &data_id, user_id).await? else {
        return Ok(());
    };
    let settings = settings_of(db, guild_id).await?;
    if settings.traps {
        let data_id = data_server_of(db, guild_id, sanction::Entity).await;
        share_running(db, (guild_id, &data_id), &accounts, &settings).await?;
    }
    Ok(())
}

/// Gives the first of `accounts` the sanction still running on another one. Without the
/// traps, only the kinds the server copies.
async fn share_running(
    db: &ADb,
    (guild_id, data_id): (&str, &str),
    accounts: &[String],
    settings: &Settings,
) -> Result<bool, Failure> {
    let [user_id, others @ ..] = accounts else {
        return Ok(false);
    };
    let others: Vec<&str> = others.iter().map(String::as_str).collect();
    let running = running_on(db, guild_id, data_id, &others).await?;
    let running = running.filter(|running| settings.traps || settings.copies(&running.kind));
    let Some(running) = running else {
        return Ok(false);
    };
    let (reason, why) = if settings.traps {
        ("bot.ls_reason_evasion", announced::Why::Evaded)
    } else {
        ("bot.ls_reason_join", announced::Why::Arrived)
    };
    let lang = language::chosen(db, guild_id).await;
    let reason = lang.get(reason).replace("{reason}", &running.reason);
    let copying = Copying {
        guild_id,
        data_id,
        first: &running,
        reason: &reason,
        evidence_links: &[],
    };
    if copying.to(db, user_id).await?.is_none() {
        return Ok(false);
    }
    let touched = std::slice::from_ref(user_id);
    announced::publish(db, guild_id, &running, touched, &[], why).await;
    Ok(true)
}

async fn hold_second_account(
    db: &ADb,
    guild_id: &str,
    (data_id, sanction_data_id): (&str, &str),
    member: &Member,
    accounts: &[String],
) -> Result<(), Failure> {
    let main = main_of(db, data_id, accounts).await?;
    let Some(main) = main.filter(|main| main != member.id()) else {
        return Ok(());
    };
    let is_held = jail::of_member(db, sanction_data_id, member.id())
        .await?
        .is_some();
    if is_held || !jail::is_set_up(db, guild_id).await? {
        return Ok(());
    }
    let (server, reach) = tokio::try_join!(server::server(guild_id), BotReach::on(guild_id))?;
    let is_admin = (*server)
        .as_ref()
        .is_none_or(|server| server.grants(member, ADMINISTRATOR));
    if is_admin || !reach.is_over(member) {
        return Ok(());
    }
    let reason = language::chosen(db, guild_id)
        .await
        .get("bot.ls_reason_one_account")
        .replace("{primary}", &main);
    let bot = Person::bot().await?;
    let order = Order {
        guild_id,
        target: &Person::from(member),
        moderator: &bot,
        reason: &reason,
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Copy { group_id: None },
    };
    let deed = Deed::Jail {
        lasts: None,
        source: Source::LinkedAccount,
    };
    apply(db, order, deed).await?;
    Ok(())
}

/// The sanction that still runs on one of these accounts, the latest first.
async fn running_on(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    others: &[&str],
) -> Result<Option<sanction::Model>, Failure> {
    let running = search!(sanction::Entity =>
        GuildId eq data_id, TargetUserId in (others), Status eq SanctionStatus::Active,
        Kind in [SanctionType::Timeout, SanctionType::Jail, SanctionType::TempBan],
        ArchivedAt isnull, desc CreatedAt)
    .first(db)
    .await?;
    if running.is_some() {
        return Ok(running);
    }
    // A ban for good is closed as soon as it is given: Discord says whether it holds.
    let bans = search!(sanction::Entity =>
        GuildId eq data_id, TargetUserId in (others), Kind eq SanctionType::Ban,
        ArchivedAt isnull, desc CreatedAt)
    .limit(BANS_READ)
    .all(db)
    .await?;
    for ban in bans {
        if bans::of(guild_id, &ban.target_user_id).await?.is_some() {
            return Ok(Some(ban));
        }
    }
    Ok(None)
}
