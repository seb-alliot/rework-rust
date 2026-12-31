//! Silencing, kicking and banning a member, in the name of the bot. They go through the
//! sanctions of the server: its records, its counts, its staff and the linked accounts
//! would know nothing of what is only done on Discord.
use runique::chrono::TimeDelta;

use super::{input, target};
use crate::effects::{Around, Refused};
use base_discord::server_content::server::Member;
use base_web::response::Failure;
use discord_shared::language::said;
use entities_sanctions::sanction::SanctionType;
use guild_core::language::spoken_on;
use guild_moderation::{
    applied_sanctions::{Deed, Order, Person, Reach, apply},
    ban_appeals::before_leaving,
};
use guild_workflows::{
    effects::Inputs,
    values::{as_number, as_text},
};

/// Four weeks.
const LONGEST_SILENCE_MINUTES: f64 = 40_320.0;
/// Ten years.
const LONGEST_BAN_DAYS: f64 = 3650.0;
const MINUTE: f64 = 60_000.0;
const DAY: f64 = 86_400_000.0;

pub(super) async fn time_out(around: &Around<'_>, inputs: &Inputs) -> Result<(), Refused> {
    let member = target(around, inputs).await?;
    let minutes = as_number(input(inputs, "minutes")).clamp(1.0, LONGEST_SILENCE_MINUTES);
    let reason = reason_of(around, inputs).await;
    let deed = Deed::TimeOut {
        lasts: lasting(minutes * MINUTE),
    };
    // The journal of Discord names the bot after the reason, unlike for the two others.
    give(
        around,
        "Exclure temporairement",
        &member,
        deed,
        (&reason, None),
    )
    .await
}

pub(super) async fn kick(around: &Around<'_>, inputs: &Inputs) -> Result<(), Refused> {
    let member = target(around, inputs).await?;
    let reason = reason_of(around, inputs).await;
    tell_before(around, &member, &SanctionType::Kick).await;
    let reasons = (reason.as_str(), Some(reason.as_str()));
    give(around, "Expulser", &member, Deed::Kick, reasons).await
}

/// For good when the days aren't said.
pub(super) async fn ban(around: &Around<'_>, inputs: &Inputs) -> Result<(), Refused> {
    let member = target(around, inputs).await?;
    let days = as_number(input(inputs, "days")).clamp(0.0, LONGEST_BAN_DAYS);
    let lasts = (days > 0.0).then(|| lasting(days * DAY));
    let reason = reason_of(around, inputs).await;
    let kind = if lasts.is_some() {
        SanctionType::TempBan
    } else {
        SanctionType::Ban
    };
    tell_before(around, &member, &kind).await;
    let deed = Deed::Ban {
        lasts,
        erased_seconds: 0,
    };
    let reasons = (reason.as_str(), Some(reason.as_str()));
    give(around, "Bannir", &member, deed, reasons).await
}

fn lasting(milliseconds: f64) -> TimeDelta {
    TimeDelta::milliseconds(milliseconds as i64)
}

/// The one written in the automation, or that it is one.
async fn reason_of(around: &Around<'_>, inputs: &Inputs) -> String {
    let written = as_text(input(inputs, "reason"));
    if !written.is_empty() {
        return written;
    }
    let lang = spoken_on(&around.engine.db, around.here).await;
    said(lang, "x6_wf_automation")
}

/// Tells the member how to contest what makes them leave, while they can still be reached.
async fn tell_before(around: &Around<'_>, member: &Member, kind: &SanctionType) {
    before_leaving::tell(&around.engine.db, around.here, member.id(), kind).await;
}

/// `on_discord` is the reason the journal of Discord keeps, when it isn't the usual one.
async fn give(
    around: &Around<'_>,
    action: &str,
    member: &Member,
    deed: Deed,
    (reason, on_discord): (&str, Option<&str>),
) -> Result<(), Refused> {
    let given = async {
        let moderator = Person::bot().await?;
        let order = Order {
            guild_id: around.here,
            target: &Person::from(member),
            moderator: &moderator,
            reason,
            reason_on_discord: on_discord,
            evidence_links: &[],
            reach: Reach::Everywhere,
        };
        // Done on Discord but missing from the record: already logged, and not a failure.
        apply(&around.engine.db, order, deed).await.map(drop)
    };
    given.await.map_err(|failure| match failure {
        Failure::Db(error) => Refused::of(action, error),
        Failure::Discord(error) => Refused::of(action, error),
        Failure::Refused(_, said) => Refused::of(action, as_text(&said["error"])),
    })
}
