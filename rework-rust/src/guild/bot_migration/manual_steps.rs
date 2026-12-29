//! What Kotbo can't read on the server and the staff will write again: it is in the
//! database of the other bot. Told at once, so that nobody finds a hole a month later.
use runique::{prelude::*, translation::t};

use crate::{bots::DetectedBot, findings::Finding};

#[derive(Serialize)]
pub struct ManualStep {
    feature: &'static str,
    label: String,
    why: String,
}

struct Step {
    feature: &'static str,
    /// The keys of two texts: what is to do, and why.
    said: (&'static str, &'static str),
    /// The finding that does most of it, and what is then left to do.
    done_by: Option<(&'static str, Option<(&'static str, &'static str)>)>,
}

static STEPS: [Step; 6] = [
    Step {
        feature: "leveling",
        said: (
            "api.migration_manual_levels",
            "api.migration_manual_levels_why",
        ),
        done_by: None,
    },
    Step {
        feature: "reactionRoles",
        said: (
            "api.migration_manual_roles",
            "api.migration_manual_roles_why",
        ),
        done_by: None,
    },
    Step {
        feature: "welcome",
        said: (
            "api.migration_manual_welcome",
            "api.migration_manual_welcome_why",
        ),
        done_by: Some(("welcome.message", None)),
    },
    Step {
        feature: "tickets",
        said: (
            "api.migration_manual_tickets",
            "api.migration_manual_tickets_why",
        ),
        done_by: Some((
            "tickets.panel",
            Some((
                "api.migration_manual_forms",
                "api.migration_manual_forms_why",
            )),
        )),
    },
    Step {
        feature: "automod",
        said: (
            "api.migration_manual_automod",
            "api.migration_manual_automod_why",
        ),
        done_by: None,
    },
    Step {
        feature: "stats",
        said: (
            "api.migration_manual_stats",
            "api.migration_manual_stats_why",
        ),
        done_by: None,
    },
];

/// Those of the features the bots of the server cover, in the order they come.
pub fn left(bots: &[DetectedBot], findings: &[Finding]) -> Vec<ManualStep> {
    let mut seen = HashSet::new();
    let covered = bots.iter().flat_map(|bot| bot.covers).copied();
    covered
        .filter(|feature| seen.insert(*feature))
        .filter_map(|feature| {
            let step = STEPS.iter().find(|step| step.feature == feature)?;
            let (label, why) = match step.done_by {
                Some((key, left)) if findings.iter().any(|found| found.key == key) => left?,
                _ => step.said,
            };
            Some(ManualStep {
                feature: step.feature,
                label: t(label).into_owned(),
                why: t(why).into_owned(),
            })
        })
        .collect()
}
