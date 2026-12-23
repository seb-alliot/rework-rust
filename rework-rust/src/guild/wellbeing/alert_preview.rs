//! `GET /wellbeing/alert-preview`: the exact text of each alert, on an
//! example, for the owner who chooses them. In French, as the bot sends them.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::Lang};

use super::{Cell, closed};
use crate::{common::response::Failure, guild::access::InGuild};

/// How long someone who opens many cases is watched, in minutes.
const WATCHED_MINUTES: &str = "10";
/// The cell is told this many days before a case is erased.
const NOTICE_DAYS: &str = "7";

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter(&engine.db, member).await?;
    if !cell.is_owner {
        return Err(closed("api.wellbeing_owner_only"));
    }
    let lang = Lang::from("fr");
    let say = |name: &str| lang.get(&format!("bot.x10_wb_alert_{name}")).into_owned();

    let actor = format!("@{}", cell.member.session.username);
    let target = format!("@{}", say("preview_member"));
    // On Discord, a date counts down: here it reads.
    let in_two_hours = say("preview_in_two_hours");
    let until = format!(" {}", say("until").replace("<t:{ts}:R>", &in_two_hours));
    let starting = format!(" {in_two_hours}");
    let (reason, action, team) = (
        say("preview_reason"),
        say("preview_action"),
        say("group_team"),
    );
    let fill = |name: &str, values: &[(&str, &str)]| {
        values.iter().fold(say(name), |text, (key, value)| {
            text.replace(&format!("{{{key}}}"), value)
        })
    };
    let actor = ("actor", actor.as_str());
    let count = ("count", "3");

    Ok(Json(json!({ "previews": {
        "BREAK_GLASS": fill(
            "break_glass_activated",
            &[actor, ("until", &until), ("reason", &reason)],
        ),
        "EMERGENCY_READ": fill("emergency_read", &[actor, count]),
        "TEAM_READ": fill("team_read", &[actor, count]),
        "CASE_CHANGE": fill("case_change", &[("action", &action), actor]),
        "CONFIG_CHANGE": fill("config_change", &[actor]),
        "REPORT": fill("report_named", &[actor]),
        "REMINDER": say("reminder_review"),
        "MEMBERSHIP_CHANGE": fill(
            "membership_added",
            &[("author", actor.1), ("target", &target), ("group", &team)],
        ),
        "PURGE_SOON": fill("purge_cases", &[count, ("days", NOTICE_DAYS)]),
        "UNUSUAL_ACCESS": fill(
            "unusual_access",
            &[actor, count, ("minutes", WATCHED_MINUTES)],
        ),
        "DISSOLUTION": fill("dissolution_requested", &[actor, ("until", &starting)]),
        "DISTRESS": say("distress"),
        "SANCTION_SIGNAL": fill("sanction_signal", &[actor]),
    } }))
    .into_response())
}
