//! One line of the journal by click on a panel: what was asked, what was answered, and what
//! it changed.
mod choice;
mod photo;

use runique::translation::Lang;

use discord_shared::{failures::Failed, language::said};

use self::{choice::Choice, photo::Photo};
use super::{Actor, Entry, Line, write};
use crate::clicks::{
    asked::{Asked, How},
    click::Click,
};

/// Those with a sentence of their own. The former panels still have some of them.
const NAMED: [&str; 52] = [
    "salon",
    "membres",
    "propriete",
    "reglages",
    "demander",
    "bascule_verrou",
    "limit",
    "limit_modal",
    "rename",
    "rename_modal",
    "status",
    "status_modal",
    "reserve",
    "reserve_select",
    "reserve_membres",
    "mode_select",
    "visibility_select",
    "saved_select",
    "reglages_mod",
    "membre_ici",
    "membre_select",
    "m_kick",
    "m_ban",
    "m_trust",
    "m_untrust",
    "m_transfer",
    "m_ecrire",
    "m_redemander",
    "ecr_appliquer",
    "ecr_garder",
    "ecr_jamais",
    "claim",
    "reclamer",
    "reclam_annuler",
    "leader",
    "resa_rien",
    "resa_deplacer",
    "resa_deconnecter",
    "demande_ok",
    "demande_non",
    "demande_ban",
    "transfer_select",
    "trust_select",
    "kick_select",
    "ban_select",
    "lock",
    "unlock",
    "chat",
    "kick",
    "ban",
    "trust",
    "transfer",
];

/// They answer with a whole panel: its description tells nothing of a result.
const SHOWS_A_PANEL: [&str; 6] = [
    "salon",
    "membres",
    "propriete",
    "reglages",
    "membre_ici",
    "membre_select",
];

/// They open a form or a menu, and change nothing.
const ASKS_MORE: [&str; 7] = [
    "limit", "rename", "status", "kick", "ban", "trust", "transfer",
];

/// They are there to show, to ask, or to leave things as they are: that nothing changed
/// says nothing about them. For all the others, it is that they had no effect.
const MAY_CHANGE_NOTHING: [&str; 7] = [
    // The state doesn't say it.
    "status_modal",
    "demander",
    "reserve",
    "ecr_garder",
    "reclam_annuler",
    "resa_rien",
    "demande_non",
];

/// The channel as the click finds it; `None` for one that only shows something, or when it
/// can't be read.
pub async fn state(click: &Click<'_>, asked: &Asked<'_>) -> Option<Photo> {
    if SHOWS_A_PANEL.contains(&asked.action) || ASKS_MORE.contains(&asked.action) {
        return None;
    }
    photo::take(click, asked).await
}

/// Once all is answered, `failure` being what stopped it. `before` is the [`state`] found.
pub async fn note(
    click: &Click<'_>,
    asked: &Asked<'_>,
    before: Option<Photo>,
    failure: Option<&Failed>,
) {
    let around = &click.around;
    let lang = around.lang;
    let is_expired = failure.is_some_and(Failed::is_expired);
    let mut changes = None;
    let mut had_no_effect = false;
    // Too late for Discord, nothing was done.
    if let Some(before) = before.filter(|_| !is_expired)
        && let Some(after) = photo::take(click, asked).await
    {
        changes = photo::changes(before, after);
        had_no_effect = changes.is_none() && is_to_change(asked.action);
    }
    let outcome = if failure.is_some() {
        Some("error")
    } else if click.outcome.is_refused {
        Some("refused")
    } else if had_no_effect && click.outcome.without_role.is_empty() {
        Some("no_effect")
    } else {
        None
    };
    let told = if is_expired {
        Some(said(lang, "log_tempvoice_expired"))
    } else {
        let is_result = outcome.is_some() || !SHOWS_A_PANEL.contains(&asked.action);
        click.answers.told().filter(|_| is_result)
    };

    let mut lines = asked_for(asked, lang);
    let mut add = |name: &str, value: String, is_beside| {
        lines.push((field(lang, name), value, is_beside));
    };
    if let Some(outcome) = outcome {
        let outcome = said(lang, &format!("log_tempvoice_outcome_{outcome}"));
        add("outcome", outcome, true);
    }
    if let Some((former, new)) = &click.outcome.owners {
        add("owner", format!("<@{former}> → <@{new}>"), true);
    }
    if let Some((before, after)) = changes {
        add("before", before, true);
        add("after", after, true);
    }
    if !click.outcome.without_role.is_empty() {
        add(
            "affected",
            choice::mentions(&click.outcome.without_role),
            false,
        );
        if let Some(channel_id) = &click.outcome.moved_to {
            add("fallback", format!("<#{channel_id}>"), true);
        }
    }
    if let Some(told) = told.filter(|told| !told.is_empty()) {
        let name = if outcome.is_some() { "reason" } else { "reply" };
        add(name, told, false);
    }

    let call = asked.call;
    let entry = Entry {
        channel_id: &click.channel_id,
        category_id: around.category_of(&click.channel_id, click.open.generator_id.as_deref()),
        actor: Some(Actor {
            id: call.user_id.clone(),
            tag: call.user_tag(),
        }),
        label: label_of(asked.action, lang),
        lines,
        is_error: outcome.is_some(),
    };
    write(around, entry).await;
}

fn field(lang: Lang, name: &str) -> String {
    said(lang, &format!("log_tempvoice_field_{name}"))
}

fn label_of(action: &str, lang: Lang) -> String {
    if NAMED.contains(&action) {
        said(lang, &format!("log_tempvoice_action_{action}"))
    } else {
        action.to_string()
    }
}

fn is_to_change(action: &str) -> bool {
    NAMED.contains(&action) && !MAY_CHANGE_NOTHING.contains(&action)
}

/// What was clicked, then what was chosen and about whom.
fn asked_for(asked: &Asked<'_>, lang: Lang) -> Vec<Line> {
    let kind = match asked.how {
        How::Button => "button",
        How::Menu => "menu",
        How::Form => "modal",
    };
    let kind = said(lang, &format!("log_tempvoice_kind_{kind}"));
    let component = format!("{kind} `{}`", asked.custom_id);
    let mut lines = vec![(field(lang, "component"), component, false)];
    let Choice { value, target } = Choice::of(asked, lang);
    lines.extend(value.map(|value| (field(lang, "value"), value, true)));
    lines.extend(target.map(|target| (field(lang, "target"), target, true)));
    lines
}
