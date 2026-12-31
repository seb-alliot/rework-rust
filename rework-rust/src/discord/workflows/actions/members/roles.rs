//! Giving a role to a member, for good or for a time, and taking it back.
use runique::chrono::TimeDelta;
use runique::prelude::serde_json::Value;

use super::{amount, input, target};
use crate::{
    effects::{Around, Refused},
    listening::echoes::{Change, expect_role},
};
use base_bot::told::cascade;
use base_discord::{
    members::roles::{give, take},
    server_content::server::{self, Server},
};
use discord_shared::language::said;
use guild_core::language::spoken_on;
use guild_progression::{
    levels::reward_roles::is_given_by_itself,
    role_gifts::{Given, NotGiven, give_for},
};
use guild_workflows::{
    effects::Inputs, graph::catalog::LONGEST_TEMPORARY_ROLE_MINUTES, values::RoleValue,
};

/// Shown in the journal of the server.
const REASON: &str = "Workflow";

pub(super) async fn change(
    around: &Around<'_>,
    inputs: &Inputs,
    change: Change,
) -> Result<(), Refused> {
    let member = target(around, inputs).await?;
    let (role, may_be_given) = wanted_role(around, input(inputs, "role"), "Rôle").await?;
    let is_given = change == Change::Added;
    if is_given && !may_be_given {
        return Err(makes_administrator("Rôle", &role));
    }

    let (here, user_id) = (around.here, member.id());
    // Told before it is done: Discord may send the change back before it answers. It sends
    // nothing when nothing changes, and the next gesture of somebody would be taken for it.
    let changes = member.has_role(&role.id) != is_given;
    let depth = Some(cascade::current());
    let expected = changes.then(|| expect_role(here, user_id, &role.id, change, depth));
    let (action, done) = if is_given {
        let given = give(here, user_id, &role.id, REASON).await;
        ("Ajouter un rôle", given)
    } else {
        let taken = take(here, user_id, &role.id, REASON).await;
        ("Retirer un rôle", taken)
    };
    done.map_err(|error| {
        if let Some(expected) = expected {
            expected.forget();
        }
        Refused::of(action, error)
    })
}

pub(super) async fn give_for_a_time(around: &Around<'_>, inputs: &Inputs) -> Result<(), Refused> {
    const ACTION: &str = "Donner un rôle temporaire";

    let member = target(around, inputs).await?;
    let (role, _) = wanted_role(around, input(inputs, "role"), ACTION).await?;
    let minutes = input(inputs, "minutes");
    let minutes = amount(minutes, LONGEST_TEMPORARY_ROLE_MINUTES, ACTION, "durée")?;

    let (db, here, user_id) = (&around.engine.db, around.here, member.id());
    let reason = said(spoken_on(db, here).await, "x6_wf_reason_temp_role");
    let depth = Some(cascade::current());
    let changes = !member.has_role(&role.id);
    let expected = changes.then(|| expect_role(here, user_id, &role.id, Change::Added, depth));
    let lasts = TimeDelta::minutes(minutes);
    let given = give_for(db, here, user_id, &role.id, lasts, &reason).await;
    if !matches!(given, Ok(Given::Added))
        && let Some(expected) = expected
    {
        expected.forget();
    }
    match given {
        Ok(_) => Ok(()),
        Err(NotGiven::Administrator) => Err(makes_administrator("Rôle temporaire", &role)),
        Err(error) => Err(Refused::of(ACTION, error)),
    }
}

/// The role as the server names it today, and whether the bot may give it by itself.
async fn wanted_role(
    around: &Around<'_>,
    written: &Value,
    action: &str,
) -> Result<(RoleValue, bool), Refused> {
    let wanted =
        RoleValue::read(written).ok_or_else(|| Refused::of(action, "rôle absent ou invalide"))?;
    if let Some(found) = found_on(around.server, &wanted) {
        return Ok(found);
    }
    // Made since the automation started.
    let server = server::ask_server(around.here).await;
    let server = server.map_err(|error| Refused::of(action, error))?;
    let found = server.and_then(|server| found_on(&server, &wanted));
    found.ok_or_else(|| Refused::of(action, format!("{} est introuvable", wanted.name)))
}

fn found_on(server: &Server, wanted: &RoleValue) -> Option<(RoleValue, bool)> {
    let role = server.roles.iter().find(|role| role.id == wanted.id)?;
    let today = RoleValue {
        id: role.id.clone(),
        name: role.name.clone(),
    };
    Some((today, is_given_by_itself(server, &role.id)))
}

fn makes_administrator(action: &str, role: &RoleValue) -> Refused {
    let why = "donne la permission Administrateur et ne s'attribue pas par une automatisation";
    Refused::of(action, format!("{} {why}", role.name))
}
