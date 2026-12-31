//! Who is in the thread, who is kept out of it, and who manages it.
use runique::prelude::tracing;

use super::{Asked, Outcome, not_allowed};
use crate::auto_threads::server_with;
use base_discord::{
    Refusal,
    rights::permissions::MANAGE_THREADS,
    server_content::{server, threads},
};
use base_writing::format::{is_discord_id, mentions};
use discord_shared::checks::failures::Failed;
use guild_channels::threads::thread_panels::{
    banned, on_discord,
    opened::{self, Given},
};

/// The members chosen, each once.
fn targets(values: &[String]) -> Vec<String> {
    let mut targets: Vec<String> = Vec::new();
    for id in values {
        if is_discord_id(id) && !targets.contains(id) {
            targets.push(id.clone());
        }
    }
    targets
}

fn plural(members: &[String]) -> &'static str {
    if members.len() > 1 { "s" } else { "" }
}

/// Those of the targets who can be put aside: neither the member themselves, the owner, a
/// bot, a moderator, nor somebody who isn't on the server.
async fn unprotected(asked: &Asked<'_>, values: &[String]) -> Result<Vec<String>, Failed> {
    let here = asked.here;
    let parent_id = &here.record.parent_id;
    let server = server_with(here.guild_id, parent_id).await;
    let server = server.map_err(Refusal::from)?;
    let mut free = targets(values);
    free.retain(|id| *id != here.call.user_id && *id != here.record.owner_id);
    let mut kept = Vec::with_capacity(free.len());
    for id in free {
        let member = server::member(here.guild_id, &id).await;
        let member = member.map_err(Refusal::from)?;
        let (Some(server), Some(member)) = (&*server, &*member) else {
            continue;
        };
        if !member.user.bot && !server.allows(parent_id, member, MANAGE_THREADS) {
            kept.push(id);
        }
    }
    Ok(kept)
}

/// Lets them in the thread they already have a right on: Discord refusing takes nothing
/// from them.
async fn let_in(asked: &Asked<'_>, member_id: &str) {
    let thread_id = asked.here.thread_id;
    if let Err(error) = threads::add_member(thread_id, member_id).await {
        tracing::warn!(%error, thread_id, member_id, "membre non ajouté au fil");
    }
}

async fn change_lists(
    asked: &Asked<'_>,
    change: impl FnOnce(&mut Vec<String>, &mut Vec<String>),
) -> Result<(), Failed> {
    let here = asked.here;
    let engine = &here.call.engine;
    opened::change_lists(&engine.db, here.thread_id, change).await?;
    Ok(())
}

async fn forget_banned(asked: &Asked<'_>) {
    banned::forget(&asked.here.call.engine, asked.here.guild_id).await;
}

fn join(list: &mut Vec<String>, members: &[String]) {
    for id in members {
        if !list.contains(id) {
            list.push(id.clone());
        }
    }
}

fn leave(list: &mut Vec<String>, members: &[String]) {
    list.retain(|id| !members.contains(id));
}

pub async fn add(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let here = asked.here;
    let targets = targets(values).into_iter();
    let (banned, allowed): (Vec<_>, Vec<_>) = targets.partition(|id| here.is_banned(id));
    let mut added = Vec::new();
    let mut refusal = None;
    // One Discord refuses doesn't keep the others out.
    for id in allowed {
        match threads::add_member(here.thread_id, &id).await {
            Ok(()) => added.push(id),
            Err(error) => {
                let thread_id = here.thread_id;
                tracing::warn!(%error, thread_id, member_id = id, "membre non ajouté au fil");
                refusal = Some(Refusal::from(error));
            }
        }
    }
    if let Some(refusal) = refusal.filter(|_| added.is_empty()) {
        return Err(refusal.into());
    }
    let skipped = |said: &str| match banned.as_slice() {
        [] => String::new(),
        banned => format!(" {said}{}.", mentions(banned)),
    };
    let names = |nobody: &str| match added.as_slice() {
        [] => nobody.to_string(),
        added => mentions(added),
    };
    let told = asked.says(
        format!(
            "Ajouté{} : {}.{}",
            plural(&added),
            names("personne"),
            skipped("Bannis ignorés : ")
        ),
        format!(
            "Added: {}.{}",
            names("nobody"),
            skipped("Banned members skipped: ")
        ),
    );
    Ok(Outcome::done_to(added, told))
}

fn nobody_to_remove(asked: &Asked<'_>) -> Outcome {
    asked.refuses(
        "Personne à retirer : le propriétaire, les modérateurs et les bots sont protégés.",
        "Nobody to remove: the owner, moderators and bots are protected.",
    )
}

pub async fn remove(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let targets = unprotected(asked, values).await?;
    if targets.is_empty() {
        return Ok(nobody_to_remove(asked));
    }
    let thread_id = asked.here.thread_id;
    let mut removed = Vec::new();
    let mut refusal = None;
    // One Discord refuses doesn't keep the others in.
    for id in targets {
        match on_discord::remove_member(thread_id, &id).await {
            Ok(()) => removed.push(id),
            Err(error) => {
                tracing::warn!(%error, thread_id, member_id = id, "membre non retiré du fil");
                refusal = Some(error);
            }
        }
    }
    if let Some(refusal) = refusal.filter(|_| removed.is_empty()) {
        return Err(refusal.into());
    }
    let names = mentions(&removed);
    let told = asked.says(
        format!("Retiré{} du fil : {names}.", plural(&removed)),
        format!("Removed from the thread: {names}."),
    );
    Ok(Outcome::done_to(removed, told))
}

pub async fn ban(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let targets = unprotected(asked, values).await?;
    if targets.is_empty() {
        return Ok(nobody_to_remove(asked));
    }
    // Written first: they may be writing.
    change_lists(asked, |trusted, banned| {
        leave(trusted, &targets);
        join(banned, &targets);
    })
    .await?;
    forget_banned(asked).await;
    let thread_id = asked.here.thread_id;
    for id in &targets {
        if let Err(error) = on_discord::remove_member(thread_id, id).await {
            tracing::warn!(%error, thread_id, member_id = id, "banni non retiré du fil");
        }
    }
    let names = mentions(&targets);
    let told = asked.says(
        format!("Banni{} du fil : {names}.", plural(&targets)),
        format!("Banned from the thread: {names}."),
    );
    Ok(Outcome::done_to(targets, told))
}

pub async fn unban(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let targets = targets(values);
    change_lists(asked, |_, banned| leave(banned, &targets)).await?;
    forget_banned(asked).await;
    let names = mentions(&targets);
    let told = asked.says(
        format!("Débanni{} : {names}.", plural(&targets)),
        format!("Unbanned: {names}."),
    );
    Ok(Outcome::done_to(targets, told))
}

pub async fn trust(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let targets = unprotected(asked, values).await?;
    if targets.is_empty() {
        return Ok(asked.refuses(
            "Choisis des membres du serveur, hors bots et modérateurs.",
            "Pick server members, not bots or moderators.",
        ));
    }
    change_lists(asked, |trusted, banned| {
        join(trusted, &targets);
        leave(banned, &targets);
    })
    .await?;
    forget_banned(asked).await;
    for id in &targets {
        let_in(asked, id).await;
    }
    let names = mentions(&targets);
    let told = asked.says(
        format!("De confiance : {names}. Ils ont les mêmes boutons que toi, sauf le transfert."),
        format!("Trusted: {names}. They get the same controls as you, except transfer."),
    );
    Ok(Outcome::done_to(targets, told))
}

pub async fn untrust(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let targets = targets(values);
    change_lists(asked, |trusted, _| leave(trusted, &targets)).await?;
    let names = mentions(&targets);
    let told = asked.says(
        format!("Confiance retirée : {names}."),
        format!("Trust removed: {names}."),
    );
    Ok(Outcome::done_to(targets, told))
}

pub async fn transfer(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let here = asked.here;
    let another = || {
        asked.refuses(
            "Choisis un autre membre du serveur.",
            "Pick another server member.",
        )
    };
    let Some(id) = targets(values).into_iter().next() else {
        return Ok(another());
    };
    let member = server::member(here.guild_id, &id).await;
    let member = member.map_err(Refusal::from)?;
    let is_person = (*member).as_ref().is_some_and(|member| !member.user.bot);
    if !is_person || id == here.record.owner_id {
        return Ok(another());
    }
    let given = if here.is_banned(&id) {
        Given::Banned
    } else {
        opened::give(&here.call.engine.db, &here.record, &id).await?
    };
    match given {
        Given::Done => {}
        Given::OwnerChanged => {
            return Ok(Outcome::refused(not_allowed(here.call.lang, asked.action)));
        }
        Given::Banned => {
            return Ok(asked.refuses(
                "Ce membre est banni du fil.",
                "This member is banned from the thread.",
            ));
        }
    }
    let_in(asked, &id).await;
    let told = asked.says(
        format!("Le fil appartient maintenant à <@{id}>."),
        format!("The thread now belongs to <@{id}>."),
    );
    Ok(Outcome::done_to(vec![id], told))
}
