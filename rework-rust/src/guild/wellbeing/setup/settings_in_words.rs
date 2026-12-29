//! What a change of the settings leaves in the journal: who came in, who left, and each
//! setting that isn't as it was.
// Bot: wellbeingAccessPolicy.ts, `describeConfigChange`.
use super::settings::USUAL_ALERTS;
use crate::listed;
use entities_support::wellbeing_config::Model;

/// Everyone and every role that may be named: those in one of the two only.
pub fn moved<'a>(before: Option<&'a Model>, after: &'a Model) -> Vec<&'a str> {
    let mut moved = Vec::new();
    for group in [team, direction] {
        let (from, to) = (before.map(group).unwrap_or_default(), group(after));
        let left = from.iter().filter(|id| !to.contains(*id));
        moved.extend(left.copied());
        moved.extend(to.iter().filter(|id| !from.contains(*id)).copied());
    }
    moved
}

fn team(config: &Model) -> Vec<&str> {
    let ids = listed(&config.team_role_ids).iter();
    ids.chain(listed(&config.team_user_ids))
        .map(String::as_str)
        .collect()
}

fn direction(config: &Model) -> Vec<&str> {
    let ids = listed(&config.director_role_ids).iter();
    ids.chain(listed(&config.director_user_ids))
        .map(String::as_str)
        .collect()
}

/// The line of the journal; `name_of` gives the name of a role or of a member.
pub fn described(
    before: Option<&Model>,
    after: &Model,
    name_of: impl Fn(&str) -> String,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    // Before the first settings, the cell is as a new one: closed and with nobody.
    let was = |read: fn(&Model) -> bool, usual: bool| before.map_or(usual, read);
    let days = |read: fn(&Model) -> i32, usual: i32| before.map_or(usual, read);

    if was(|config| config.enabled, false) != after.enabled {
        let state = either(after.enabled, "activée", "désactivée");
        lines.push(format!("Cellule {state}"));
    }
    for (label, group) in [
        ("Équipe", team as fn(&Model) -> Vec<&str>),
        ("Direction", direction),
    ] {
        let (from, to) = (before.map(group).unwrap_or_default(), group(after));
        let came = to.iter().filter(|id| !from.contains(*id));
        let came = came.map(|id| format!("+{}", name_of(id)));
        let left = from.iter().filter(|id| !to.contains(*id));
        let left = left.map(|id| format!("-{}", name_of(id)));
        let changes: Vec<String> = came.chain(left).collect();
        if !changes.is_empty() {
            lines.push(format!("{label} : {}", changes.join(", ")));
        }
    }
    if was(|config| config.require_reason, true) != after.require_reason {
        let state = either(after.require_reason, "obligatoire", "facultatif");
        lines.push(format!("Motif d'accès d'urgence : {state}"));
    }
    if alerts_differ(before, after) {
        lines.push("Alertes modifiées".to_owned());
    }
    if was(|config| config.break_glass_approval, false) != after.break_glass_approval {
        let state = either(after.break_glass_approval, "exigée", "retirée");
        lines.push(format!("Seconde validation de l'accès d'urgence : {state}"));
    }
    if was(|config| config.report_enabled, false) != after.report_enabled {
        let state = either(after.report_enabled, "ouverts", "fermés");
        lines.push(format!("Signalements Discord : {state}"));
    }
    if days(|config| config.stale_critical_days, 7) != after.stale_critical_days {
        let state = in_days(after.stale_critical_days);
        lines.push(format!("Relance des dossiers critiques : {state}"));
    }
    if was(|config| config.crisis_protocol, true) != after.crisis_protocol {
        let state = either(after.crisis_protocol, "activé", "désactivé");
        lines.push(format!("Protocole de crise : {state}"));
    }
    if days(|config| config.follow_up_days, 30) != after.follow_up_days {
        let state = in_days(after.follow_up_days);
        lines.push(format!("Prise de nouvelles après clôture : {state}"));
    }
    if was(|config| config.sanction_signal, false) != after.sanction_signal {
        let state = either(after.sanction_signal, "activé", "désactivé");
        lines.push(format!("Signal aux modérateurs : {state}"));
    }
    if was(|config| config.distress_watch, false) != after.distress_watch {
        let state = either(after.distress_watch, "activé", "désactivé");
        lines.push(format!("Repérage des mots de détresse : {state}"));
    }
    if was(|config| config.network_pool, false) != after.network_pool {
        let state = either(after.network_pool, "partagés", "plus partagés");
        lines.push(format!("Référents du réseau : {state}"));
    }
    // The first time, how long the notes are kept isn't a change.
    let months = after.profile_retention_months;
    if before.is_some_and(|before| before.profile_retention_months != months) {
        lines.push(format!("Conservation des fiches : {months} mois"));
    }
    if lines.is_empty() {
        "Aucun changement".to_owned()
    } else {
        lines.join(" · ")
    }
}

fn either(is_on: bool, on: &'static str, off: &'static str) -> &'static str {
    if is_on { on } else { off }
}

fn in_days(days: i32) -> String {
    if days == 0 {
        "désactivée".to_owned()
    } else {
        format!("{days} jour(s)")
    }
}

/// Whether someone else is told, somewhere else, or of something else.
fn alerts_differ(before: Option<&Model>, after: &Model) -> bool {
    let events = listed(&after.alert_events);
    match before {
        Some(before) => {
            before.alert_channel_id != after.alert_channel_id
                || listed(&before.alert_user_ids) != listed(&after.alert_user_ids)
                || listed(&before.alert_events) != events
        }
        None => {
            after.alert_channel_id.is_some()
                || !listed(&after.alert_user_ids).is_empty()
                || events != USUAL_ALERTS
        }
    }
}
