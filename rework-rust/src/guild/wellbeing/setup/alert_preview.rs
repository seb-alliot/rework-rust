//! `GET /wellbeing/alert-preview`: the exact text of each alert, on an
//! example, for the owner who chooses them. In French, as the bot sends them.
use runique::prelude::Serialize;
use runique::{prelude::*, translation::Lang};

use crate::{Cell, closed};
use base::common::web::response::Failure;
use guild_core::access::InGuild;

/// How long someone who opens many cases is watched, in minutes.
const WATCHED_MINUTES: &str = "10";
/// The cell is told this many days before a case is erased.
const NOTICE_DAYS: &str = "7";

#[derive(Serialize)]
pub struct PreviewsAnswer {
    pub previews: AlertPreviews,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertPreviews {
    #[serde(rename = "BREAK_GLASS")]
    pub break_glass: String,
    #[serde(rename = "EMERGENCY_READ")]
    pub emergency_read: String,
    #[serde(rename = "TEAM_READ")]
    pub team_read: String,
    #[serde(rename = "CASE_CHANGE")]
    pub case_change: String,
    #[serde(rename = "CONFIG_CHANGE")]
    pub config_change: String,
    #[serde(rename = "REPORT")]
    pub report: String,
    #[serde(rename = "REMINDER")]
    pub reminder: String,
    #[serde(rename = "MEMBERSHIP_CHANGE")]
    pub membership_change: String,
    #[serde(rename = "PURGE_SOON")]
    pub purge_soon: String,
    #[serde(rename = "UNUSUAL_ACCESS")]
    pub unusual_access: String,
    #[serde(rename = "DISSOLUTION")]
    pub dissolution: String,
    #[serde(rename = "DISTRESS")]
    pub distress: String,
    #[serde(rename = "SANCTION_SIGNAL")]
    pub sanction_signal: String,
}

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

    Ok(Json(PreviewsAnswer {
        previews: AlertPreviews {
            break_glass: fill(
                "break_glass_activated",
                &[actor, ("until", &until), ("reason", &reason)],
            ),
            emergency_read: fill("emergency_read", &[actor, count]),
            team_read: fill("team_read", &[actor, count]),
            case_change: fill("case_change", &[("action", &action), actor]),
            config_change: fill("config_change", &[actor]),
            report: fill("report_named", &[actor]),
            reminder: say("reminder_review"),
            membership_change: fill(
                "membership_added",
                &[("author", actor.1), ("target", &target), ("group", &team)],
            ),
            purge_soon: fill("purge_cases", &[count, ("days", NOTICE_DAYS)]),
            unusual_access: fill(
                "unusual_access",
                &[actor, count, ("minutes", WATCHED_MINUTES)],
            ),
            dissolution: fill("dissolution_requested", &[actor, ("until", &starting)]),
            distress: say("distress"),
            sanction_signal: fill("sanction_signal", &[actor]),
        },
    })
    .into_response())
}
