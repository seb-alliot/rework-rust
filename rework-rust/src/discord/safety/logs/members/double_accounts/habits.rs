//! What the newcomer and the accounts already named have in common: their language, their
//! sanctions, their address; and how often they came back.
use runique::{chrono::TimeDelta, prelude::*};

use super::{Newcomer, Raised, about, strengthen};
use base_database::{data_server::data_server_of, db::now};
use base_discord::{DiscordError, members::bans};
use entities_measures::member_invite as arrival;
use entities_protection::security_verification::{self as verification, VerificationStatus};
use entities_sanctions::sanction::{self, SanctionType};
use entities_servers::member_profile as profile;
use guild_members::double_accounts::{
    evidence::{Signal, sharing_servers},
    young_accounts::said_age,
};

const SANCTIONED_SINCE: TimeDelta = TimeDelta::days(30);
const MOST_SANCTIONS: usize = 10;
/// Fewer messages than that, an account hardly talks.
const FEW_MESSAGES: i32 = 5;
const YOUNG: TimeDelta = TimeDelta::days(3);

/// Whom a sanction is about, its kind, and who gave it.
type Given = (String, SanctionType, String);

pub(super) async fn look(newcomer: &Newcomer<'_>, raised: &mut Raised) -> Result<(), DbErr> {
    let alts = raised.alts.clone();
    alike(newcomer, &alts, raised).await?;
    banned(newcomer, &alts, raised).await;
    came_back(newcomer, raised).await?;
    sanctioned_alike(newcomer, &alts, raised).await?;
    without_picture(newcomer, raised);
    same_address(newcomer, raised).await
}

/// The same language, and accounts that hardly talk.
async fn alike(newcomer: &Newcomer<'_>, alts: &[String], raised: &mut Raised) -> Result<(), DbErr> {
    use profile::{Column, Entity};

    if alts.is_empty() {
        return Ok(());
    }
    let ids = alts.iter().map(String::as_str);
    let known: Vec<(String, Option<String>, i32)> = Entity::find()
        .filter(Column::GuildId.eq(newcomer.data_id))
        .filter(Column::UserId.is_in(ids.chain([newcomer.user_id])))
        .select_only()
        .columns([Column::UserId, Column::Locale, Column::MessageCount])
        .into_tuple()
        .all(newcomer.db)
        .await?;
    let own = known.iter().find(|(id, ..)| id == newcomer.user_id);
    let own_locale = own.and_then(|(_, locale, _)| locale.as_deref());
    let own_locale = own_locale.filter(|locale| !locale.is_empty());
    for (other, locale, messages) in &known {
        if other == newcomer.user_id {
            continue;
        }
        if own_locale.is_some() && locale.as_deref() == own_locale {
            strengthen(raised, other, 5);
        }
        if *messages < FEW_MESSAGES {
            strengthen(raised, other, 10);
        }
    }
    Ok(())
}

async fn banned(newcomer: &Newcomer<'_>, alts: &[String], raised: &mut Raised) {
    for other in alts {
        match bans::of(newcomer.guild_id, other).await {
            Ok(Some(_)) => {
                let label = format!("<@{other}> est actuellement banni du serveur");
                raised.add(about("banned_alt", 35, other, label));
            }
            Ok(None) => {}
            // The bot can't read the bans: asking for the others is of no use.
            Err(DiscordError::Refused(_)) => return,
            Err(error) => {
                tracing::debug!(%error, guild_id = newcomer.guild_id, other, "ban illisible");
            }
        }
    }
}

async fn came_back(newcomer: &Newcomer<'_>, raised: &mut Raised) -> Result<(), DbErr> {
    let (guild_id, user_id) = (newcomer.guild_id, newcomer.user_id);
    let arrivals = search!(arrival::Entity => GuildId eq guild_id, UserId eq user_id);
    let times = arrivals.count(newcomer.db).await?;
    if times >= 2 {
        raised.add(Signal {
            kind: "repeat_rejoiner",
            label: format!("Ce membre a rejoint {times} fois le serveur"),
            score: if times >= 4 { 40 } else { 30 },
            matched_user_id: None,
            detail: None,
        });
    }
    Ok(())
}

/// The same sanctions, given by the same moderators.
async fn sanctioned_alike(
    newcomer: &Newcomer<'_>,
    alts: &[String],
    raised: &mut Raised,
) -> Result<(), DbErr> {
    use sanction::{Column, Entity};

    if alts.is_empty() {
        return Ok(());
    }
    let db = newcomer.db;
    let data_id = data_server_of(db, newcomer.guild_id, Entity).await;
    let recent = || {
        Entity::find()
            .filter(Column::GuildId.eq(data_id.as_str()))
            .filter(Column::CreatedAt.gte(now() - SANCTIONED_SINCE))
            .order_by_desc(Column::CreatedAt)
            .select_only()
            .columns([Column::TargetUserId, Column::Kind, Column::ModeratorUserId])
    };
    let own: Vec<Given> = recent()
        .filter(Column::TargetUserId.eq(newcomer.user_id))
        .limit(MOST_SANCTIONS as u64)
        .into_tuple()
        .all(db)
        .await?;
    if own.is_empty() {
        return Ok(());
    }
    let theirs: Vec<Given> = recent()
        .filter(Column::TargetUserId.is_in(alts.iter().map(String::as_str)))
        .limit((alts.len() * MOST_SANCTIONS) as u64)
        .into_tuple()
        .all(db)
        .await?;
    let is_shared = |(_, kind, moderator): &Given| {
        let mut own = own.iter();
        own.any(|(_, own_kind, own_moderator)| own_kind == kind && own_moderator == moderator)
    };
    for other in alts {
        let latest = theirs.iter().filter(|(target, ..)| target == other);
        if latest.take(MOST_SANCTIONS).any(is_shared) {
            strengthen(raised, other, 30);
        }
    }
    Ok(())
}

fn without_picture(newcomer: &Newcomer<'_>, raised: &mut Raised) {
    let age = newcomer.joined_at.map(|at| at - newcomer.created_at);
    let Some(age) = age.filter(|age| *age < YOUNG) else {
        return;
    };
    if newcomer.user.avatar.is_none() {
        let age = said_age(age);
        raised.add(Signal {
            kind: "no_profile_picture",
            label: format!("Aucun avatar personnalisé et compte récent (créé il y a {age})"),
            score: 15,
            matched_user_id: None,
            detail: None,
        });
    }
}

/// The address the newcomer was verified from, already that of a second account on another
/// server. Only between servers that all share what they decide.
async fn same_address(newcomer: &Newcomer<'_>, raised: &mut Raised) -> Result<(), DbErr> {
    use verification::{Column, Entity};

    let (db, guild_id) = (newcomer.db, newcomer.guild_id);
    let sharing = sharing_servers(db, guild_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "serveurs qui partagent illisibles");
        None
    });
    let Some(sharing) = sharing.filter(|servers| !servers.is_empty()) else {
        return Ok(());
    };
    let everywhere = sharing.iter().map(String::as_str).chain([guild_id]);
    let own: Option<Option<String>> = Entity::find()
        .filter(Column::UserId.eq(newcomer.user_id))
        .filter(Column::GuildId.is_in(everywhere))
        .filter(Column::Status.eq(VerificationStatus::Verified))
        .filter(Column::IpAddress.is_not_null())
        .order_by_desc(Column::CreatedAt)
        .select_only()
        .column(Column::IpAddress)
        .into_tuple()
        .one(db)
        .await?;
    let Some(address) = own.flatten().filter(|address| !address.is_empty()) else {
        return Ok(());
    };
    let other: Option<Option<String>> = Entity::find()
        .filter(Column::GuildId.is_in(sharing.iter().map(String::as_str)))
        .filter(Column::IpAddress.eq(address))
        .filter(Column::UserId.ne(newcomer.user_id))
        .filter(Column::DuplicateDetected.eq(true))
        .select_only()
        .column(Column::DuplicateUserId)
        .into_tuple()
        .one(db)
        .await?;
    if let Some(other) = other.flatten().filter(|other| !other.is_empty()) {
        let label = "Même IP détectée comme DC sur un autre serveur".to_string();
        raised.add(about("cross_server_alt", 45, &other, label));
    }
    Ok(())
}
