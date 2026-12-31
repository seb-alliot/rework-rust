//! The actions on a member: their roles, their nickname, sanctions, coins, notes, tickets.
// Bot: effects.ts, `runAction`.
mod coins_and_xp;
mod nickname;
mod note;
mod roles;
mod sanctions;
mod ticket;

use runique::prelude::serde_json::Value;

use crate::{
    effects::{Around, Refused},
    listening::echoes::Change,
};
use base_discord::server_content::server::{self, Member};
use guild_workflows::{
    effects::{ActionCall, Inputs, Outputs},
    values::{MemberValue, as_number, as_text},
};

/// Does the action, already checked, and gives what its ports are worth.
pub async fn run(around: &Around<'_>, call: ActionCall<'_>) -> Result<Outputs, Refused> {
    let inputs = call.inputs;
    let done = match call.kind {
        "AddRole" => roles::change(around, inputs, Change::Added).await,
        "RemoveRole" => roles::change(around, inputs, Change::Removed).await,
        "AddTemporaryRole" => roles::give_for_a_time(around, inputs).await,
        "SetNickname" => nickname::change(around, inputs).await,
        "TimeoutMember" => Box::pin(sanctions::time_out(around, inputs)).await,
        "KickMember" => Box::pin(sanctions::kick(around, inputs)).await,
        "BanMember" => Box::pin(sanctions::ban(around, inputs)).await,
        "GiveXp" => Box::pin(coins_and_xp::give_xp(around, inputs)).await,
        "AddMemberNote" => note::add(around, inputs).await,
        "GiveCoins" => return coins_and_xp::give_coins(around, inputs).await,
        "RemoveCoins" => return coins_and_xp::take_coins(around, inputs).await,
        "CreateTicket" => return Box::pin(ticket::open(around, inputs)).await,
        unknown => Err(Refused::of(unknown, "action inconnue")),
    };
    done.map(|()| Outputs::new())
}

/// What comes in the port `name`, null when nothing does.
fn input<'a>(inputs: &'a Inputs, name: &str) -> &'a Value {
    inputs.get(name).unwrap_or(&Value::Null)
}

/// The member the action is about, as they are now: they may have left, or changed, since
/// the automation started.
async fn target(around: &Around<'_>, inputs: &Inputs) -> Result<Member, Refused> {
    const MEMBER: &str = "Membre";

    let wanted = MemberValue::read(input(inputs, "member"))
        .ok_or_else(|| Refused::of(MEMBER, "entrée absente ou invalide"))?;
    let found = server::ask_member(around.here, &wanted.id).await;
    let found = found.map_err(|error| Refused::of(MEMBER, error))?;
    let gone = || format!("{} est introuvable sur le serveur", wanted.tag);
    found.ok_or_else(|| Refused::of(MEMBER, gone()))
}

/// A whole number of at least one, brought back to `most`. Below, the action fails: a word
/// that isn't a number counts as zero, and giving nothing would hide the mistake.
fn amount(written: &Value, most: i64, action: &str, what: &str) -> Result<i64, Refused> {
    let amount = as_number(written).floor();
    if amount < 1.0 {
        let written = as_text(written);
        let shown = match written.as_str() {
            "" => "vide",
            written => written,
        };
        let why = format!("{what} invalide ({shown}), minimum 1");
        return Err(Refused::of(action, why));
    }
    Ok(Ord::min(amount as i64, most))
}
