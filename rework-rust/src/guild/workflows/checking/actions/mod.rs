//! Whether the bot could do an action, found out without doing anything: a trial, and the
//! save of a graph, then warn of the very things a run would be refused for.
// Bot: workflow/effects.ts, `checkAction` and `checkActionAhead`.
mod needs;

use runique::prelude::{DbErr, serde_json::Value, tracing};

use super::found::{
    Made, Place, by_discord, given, given_message, given_place, place, role_on, server_since,
};
use crate::{
    effects::{Around, Inputs, Refused},
    graph::catalog,
    values::{MemberValue, RoleValue},
};
use base_database::db::read_column;
use base_discord::{
    DiscordError,
    rights::{bot_rights, reach::BotReach},
    server_content::server::{self, Member, kind},
};
use entities_servers::guild;
use guild_progression::is_running;
use needs::{
    Deed, Permission, WRITE, WRITE_IN_THREADS, Where, deed_of, module_of, needed_in_channel,
    needed_on_server,
};

/// Why an action isn't let through.
enum Stopped {
    /// It couldn't be done, for this reason.
    Refused(Refused),
    /// Discord or the database didn't answer: nothing is known of the action.
    Unread(Refused),
}

impl From<Refused> for Stopped {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused)
    }
}

impl From<DbErr> for Stopped {
    fn from(error: DbErr) -> Self {
        Self::Unread(error.into())
    }
}

impl From<DiscordError> for Stopped {
    fn from(error: DiscordError) -> Self {
        Self::Unread(by_discord(error))
    }
}

/// How much is known of what comes in the action.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Known {
    All,
    /// Only what is chosen in the editor: the rest comes with a run, and isn't looked at.
    Chosen,
}

/// Fails as the action `kind` would: its module off, a right missing, a role or a member out
/// of reach.
pub async fn check(around: &Around<'_>, kind: &str, inputs: &Inputs) -> Result<(), Refused> {
    let checked = check_what_is(Known::All, around, kind, inputs).await;
    checked.map_err(|(Stopped::Refused(why) | Stopped::Unread(why))| why)
}

/// Why the action would be refused, with only the `inputs` known before any run.
pub async fn check_ahead(around: &Around<'_>, kind: &str, inputs: &Inputs) -> Option<Refused> {
    match check_what_is(Known::Chosen, around, kind, inputs).await {
        Ok(()) => None,
        Err(Stopped::Refused(why)) => Some(why),
        Err(Stopped::Unread(why)) => {
            let here = around.here;
            tracing::debug!(%why, here, kind, "action impossible à vérifier d'avance");
            None
        }
    }
}

async fn check_what_is(
    known: Known,
    around: &Around<'_>,
    kind: &str,
    inputs: &Inputs,
) -> Result<(), Stopped> {
    let is_given = |port: &str| known == Known::All || !given(inputs, port).is_null();
    let action = catalog::node(kind).map_or(kind, |node| node.label.as_str());

    if let Some((module, name)) = module_of(kind)
        && !is_running(&around.engine.db, around.here, module).await?
    {
        let why = format!("le module {name} est désactivé");
        return Err(Refused::of(action, why).into());
    }
    if let Some((name, needed)) = needed_on_server(kind)
        && let Some(rights) = bot_rights::on_server(around.here).await
        && rights.grants(around.server, needed) == Some(false)
    {
        let why = format!("il manque au bot « {name} » sur le serveur");
        return Err(Refused::of(action, why).into());
    }
    if let Some((place, needed)) = needed_in_channel(kind)
        && place.port().is_none_or(is_given)
    {
        let place = match place {
            Where::Given => given_place(around, given(inputs, "channel")).await?,
            Where::OfMessage => {
                let message = given(inputs, "message");
                given_message(around, message, action).await?.0
            }
            Where::Logs => log_channel(around, action).await?,
        };
        let lacking = lacking_in(around, &place, needed).await;
        if !lacking.is_empty() {
            let names: Vec<_> = lacking.iter().map(|name| format!("« {name} »")).collect();
            let why = format!("il manque au bot {} dans #{}", names.join(", "), place.name);
            return Err(Refused::of(action, why).into());
        }
    }
    if matches!(kind, "AddRole" | "RemoveRole" | "AddTemporaryRole") && is_given("role") {
        check_role(around, action, given(inputs, "role")).await?;
    }
    if let Some((deed, refusal)) = deed_of(kind)
        && is_given("member")
    {
        check_member(around, action, given(inputs, "member"), deed, refusal).await?;
    }
    Ok(())
}

/// The channel the server keeps for its logs.
pub async fn log_channel(around: &Around<'_>, action: &str) -> Result<Place, Refused> {
    let owner = (guild::Column::Id, around.here);
    let db = &around.engine.db;
    let set: Option<Option<String>> =
        read_column::<guild::Entity, _>(db, guild::Column::LogChannelId, owner).await?;
    let Some(id) = set.flatten().filter(|id| !id.is_empty()) else {
        let why = "aucun salon de logs n'est configuré sur le serveur";
        return Err(Refused::of(action, why));
    };
    let place = place(around, &id).await;
    place
        .filter(|place| kind::takes_messages(place.kind))
        .ok_or_else(|| Refused::of(action, "le salon de logs configuré est introuvable"))
}

/// Those of `needed` the bot lacks there. None when Discord doesn't tell: it will answer the
/// action itself.
async fn lacking_in(
    around: &Around<'_>,
    place: &Place,
    needed: &[Permission],
) -> Vec<&'static str> {
    // A forum may let answer in its posts who can't open one.
    let needed: Vec<Permission> = needed
        .iter()
        .map(|asked| match *asked {
            WRITE if place.is_thread() => WRITE_IN_THREADS,
            asked => asked,
        })
        .collect();
    let Some(channel_id) = place.ruled_by() else {
        return Vec::new();
    };
    let Some(rights) = bot_rights::on_server(around.here).await else {
        return Vec::new();
    };
    if around.server.channel(channel_id).is_some() {
        return rights.lacks_in(around.server, channel_id, &needed);
    }
    let since = server_since(around.here, Made::Channel(channel_id)).await;
    let since = since.as_deref().and_then(Option::as_ref);
    since
        .filter(|server| server.channel(channel_id).is_some())
        .map_or_else(Vec::new, |server| {
            rights.lacks_in(server, channel_id, &needed)
        })
}

/// Discord would refuse a role without saying which one nor why.
async fn check_role(around: &Around<'_>, action: &str, given: &Value) -> Result<(), Stopped> {
    let Some(wanted) = RoleValue::read(given) else {
        return Err(Refused::of(action, "rôle absent ou invalide").into());
    };
    let since;
    let role = match role_on(around.server, &wanted.id) {
        Some(role) => Some(role),
        None => {
            since = server_since(around.here, Made::Role(&wanted.id)).await;
            let server = since.as_deref().and_then(Option::as_ref);
            server.and_then(|server| role_on(server, &wanted.id))
        }
    };
    let Some(role) = role else {
        let why = format!("{} est introuvable", wanted.name);
        return Err(Refused::of(action, why).into());
    };
    let reach = BotReach::with_roles(around.here, &[&role.id]).await?;
    if !reach.may_change(&role.id) {
        let why = format!(
            "le bot ne peut pas gérer {} (hiérarchie ou permission)",
            role.name
        );
        return Err(Refused::of(action, why).into());
    }
    if role.managed {
        let why = format!(
            "{} est géré par une intégration et ne s'attribue pas",
            role.name
        );
        return Err(Refused::of(action, why).into());
    }
    Ok(())
}

async fn check_member(
    around: &Around<'_>,
    action: &str,
    given: &Value,
    deed: Deed,
    refusal: &str,
) -> Result<(), Stopped> {
    const WHAT: &str = "Membre";

    let Some(wanted) = MemberValue::read(given) else {
        return Err(Refused::of(WHAT, "entrée absente ou invalide").into());
    };
    let found = server::member(around.here, &wanted.id).await.ok();
    let Some(member) = found.as_deref().and_then(Option::as_ref) else {
        let why = format!("{} est introuvable sur le serveur", wanted.tag);
        return Err(Refused::of(WHAT, why).into());
    };
    if may(around, member, deed).await? {
        return Ok(());
    }
    let why = format!("{} {refusal}", member.user.tag());
    Err(Refused::of(action, why).into())
}

async fn may(around: &Around<'_>, member: &Member, deed: Deed) -> Result<bool, DiscordError> {
    let reach = BotReach::on(around.here).await?;
    Ok(match deed {
        Deed::Rename => reach.is_over(member),
        Deed::TimeOut => reach.may_time_out(member),
        Deed::Kick => reach.may_kick(member),
        Deed::Ban => reach.may_ban(member),
        Deed::Reward => !member.user.bot,
    })
}
