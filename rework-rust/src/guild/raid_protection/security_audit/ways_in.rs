//! The ways in that need no account of the staff: webhooks and invitations.
use super::{
    modules,
    reading::{Invite, Read, Webhook},
    report::{Category, Entity, Report, Severity},
};
use base::discord::server_content::server::kind;

const WEBHOOKS: Category = Category::Webhooks;
const INVITES: Category = Category::Invites;

/// The most invitations a finding shows.
const MOST_INVITES: usize = 10;

fn guards_invites(read: &Read) -> bool {
    read.protection
        .as_ref()
        .is_some_and(|protection| protection.invite_guard_enabled)
}

pub fn check_webhooks(read: &Read, report: &mut Report) {
    let Some(webhooks) = &read.webhooks else {
        report.skip("skip_webhooks");
        return;
    };
    let id = "webhooks.count";
    let count = webhooks.len().to_string();
    match webhooks.len() {
        0 => {
            let detail = report.say("webhooks_none");
            report.approve(WEBHOOKS, id, report.say("cat_webhooks"), detail);
            return;
        }
        1..=10 => {
            let detail = report.say_with("webhooks_count", &[("count", &count)]);
            report.approve(WEBHOOKS, id, report.say("cat_webhooks"), detail);
        }
        // A webhook writes without an account: no filter stops it.
        _ => {
            report.flag(
                (WEBHOOKS, id),
                Severity::Warning,
                6,
                "webhooks_many",
                &[("count", &count)],
            );
        }
    }

    let in_public: Vec<&Webhook> = webhooks
        .iter()
        .filter(|webhook| {
            let channel = webhook.channel_id.as_deref();
            channel
                .and_then(|id| read.server.channel(id))
                .is_some_and(|channel| channel.kind == kind::TEXT && read.server.is_open(channel))
        })
        .collect();
    if !in_public.is_empty() {
        report
            .flag(
                (WEBHOOKS, "webhooks.public_channels"),
                Severity::Info,
                3,
                "webhooks_public",
                &[("count", &in_public.len().to_string())],
            )
            .entities = Some(
            in_public
                .iter()
                .map(|webhook| Entity {
                    id: webhook.id.clone(),
                    name: webhook.name.clone(),
                    kind: "webhook",
                    detail: None,
                })
                .collect(),
        );
    }

    if !guards_invites(read) {
        let fix = modules::guard_invites(report);
        let id = "webhooks.no_guard";
        report
            .flag((WEBHOOKS, id), Severity::Info, 3, "webhooks_guard", &[])
            .fix = Some(fix);
    }
}

pub fn check_invites(read: &Read, report: &mut Report) {
    let Some(invites) = &read.invites else {
        report.skip("skip_invites");
        return;
    };

    let permanent: Vec<&Invite> = invites
        .iter()
        .filter(|invite| invite.max_age == Some(0))
        .collect();
    let id = "invites.permanent";
    if permanent.is_empty() {
        let detail = report.say("invites_ok_detail");
        report.approve(INVITES, id, report.say("invites_ok_title"), detail);
    } else {
        report
            .flag(
                (INVITES, id),
                Severity::Warning,
                7,
                "invites_permanent",
                &[("count", &permanent.len().to_string())],
            )
            .entities = Some(
            permanent
                .iter()
                .take(MOST_INVITES)
                .map(|invite| {
                    let mut entity = Entity::new("invite", &invite.code, &invite.code);
                    entity.detail = invite.inviter.as_ref().map(|user| user.username.clone());
                    entity
                })
                .collect(),
        );
    }

    let unlimited = invites
        .iter()
        .filter(|invite| invite.max_uses == Some(0))
        .count();
    if unlimited > 3 {
        // Only told: asking for single-use links would cost the members more
        // than the server gains.
        report
            .flag(
                (INVITES, "invites.unlimited_uses"),
                Severity::Info,
                0,
                "invites_unlimited",
                &[("count", &unlimited.to_string())],
            )
            .recommendation = None;
    }

    if invites.len() > 50 {
        report.flag(
            (INVITES, "invites.count"),
            Severity::Info,
            2,
            "invites_many",
            &[("count", &invites.len().to_string())],
        );
    }

    let id = "invites.guard_disabled";
    if guards_invites(read) {
        let detail = report.say("guard_ok_detail");
        report.approve(INVITES, id, report.say("guard_ok_title"), detail);
    } else {
        let fix = modules::guard_invites(report);
        report
            .flag((INVITES, id), Severity::Warning, 7, "guard_off", &[])
            .fix = Some(fix);
    }
}
