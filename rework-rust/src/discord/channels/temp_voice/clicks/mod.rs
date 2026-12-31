//! What a click on a panel does, and a form sent from one.
pub mod answers;
pub mod asked;
pub mod click;
pub mod doors;
mod finding;
mod saved_settings;
mod staff_rights;

use base_discord::requests::messages::Message;
use discord_shared::{
    checks::{failures::Failed, refusals},
    sending::calls::{ComponentCall, FormCall},
};

use self::{
    answers::Answers,
    asked::{Asked, How},
    click::Click,
    finding::Found,
};
use crate::{
    AUTO_THREAD,
    access_requests::{self, Answer, answer},
    actions::{
        Stop, channel_settings, forms, lock,
        members::{self, ChosenFrom, Gesture},
        reservation::{self, overflow},
        visibility, write_exception, write_questions, writing_mode,
    },
    journal::clicks as journal,
    ownership,
    sub_panels::{Tab, notice},
    texts::panel,
};

/// Neither the owner nor the staff alone: claiming and asking are for the others, and the
/// message of a question, like the one to choose the next owner, has its own check.
const OPEN_TO_ALL: [&str; 8] = [
    "claim",
    "reclamer",
    "demander",
    "propriete",
    "leader",
    "ecr_appliquer",
    "ecr_garder",
    "ecr_jamais",
];

/// The door each action is under, which « Back » leads to.
fn door_of(action: &str) -> Option<Tab> {
    Some(match action {
        "bascule_verrou" | "mode_select" | "visibility_select" | "reserve" | "reserve_select"
        | "reserve_membres" | "reglages" | "reglages_mod" | "rename" | "rename_modal"
        | "status" | "status_modal" | "limit" | "limit_modal" | "resa_rien" | "resa_deplacer"
        | "resa_deconnecter" | "lock" | "unlock" | "chat" => Tab::Channel,
        "trust_select" | "kick_select" | "ban_select" | "membre_select" | "membre_ici"
        | "m_kick" | "m_ban" | "m_trust" | "m_untrust" | "m_ecrire" | "m_redemander" | "kick"
        | "ban" | "trust" => Tab::Members,
        "saved_select" | "transfer_select" | "m_transfer" | "transfer" | "claim" => Tab::Ownership,
        _ => return None,
    })
}

pub async fn button(call: &ComponentCall) -> Result<(), Failed> {
    received(Asked::of_component(call, How::Button)).await
}

pub async fn menu(call: &ComponentCall) -> Result<(), Failed> {
    received(Asked::of_component(call, How::Menu)).await
}

pub async fn form(call: &FormCall) -> Result<(), Failed> {
    received(Asked::of_form(call)).await
}

async fn received(asked: Asked<'_>) -> Result<(), Failed> {
    let call = asked.call;
    // The registry doesn't name these buttons: nothing else stops them with the module.
    if let Some(refusal) = refusals::of_the_module(call, Some(AUTO_THREAD)).await? {
        return call.answer_privately(&Message::text(refusal)).await;
    }
    let here = call.channel_ids.first().map(String::as_str);
    let Some(channel_id) = asked.channel_id.or(here) else {
        let why = Message::embed(notice(panel(call.lang, "err_not_temp")));
        return call.answer_privately(&why).await;
    };
    let answers = Answers::new(&asked, channel_id, door_of(asked.action));
    let Found {
        mut click,
        too_late,
    } = match finding::read(&asked, &answers, channel_id).await {
        Ok(found) => found,
        Err(stop) => return finding::give_up(call, &answers, channel_id, stop).await,
    };
    let done = if OPEN_TO_ALL.contains(&asked.action) {
        Ok(())
    } else {
        click.stop_strangers()
    };
    // What a stranger clicks changes nothing: there is no state to compare.
    let mut before = None;
    let done = match (done, too_late) {
        (Ok(()), Some(failure)) => Err(failure.into()),
        (Ok(()), None) => {
            before = journal::state(&click, &asked).await;
            act(&mut click, &asked).await
        }
        (stopped, _) => stopped,
    };
    let failure = match done {
        Ok(()) => None,
        Err(Stop::Told(text)) => {
            answers.tell(text).await;
            None
        }
        Err(Stop::Failed(failure)) => Some(failure),
    };
    if let Some(failure) = &failure
        && !failure.is_expired()
    {
        let why = panel(answers.lang(), "err_action_failed");
        answers.tell_failure(why).await;
    }
    journal::note(&click, &asked, before, failure.as_ref()).await;
    failure.map_or(Ok(()), Err)
}

async fn act(click: &mut Click<'_>, asked: &Asked<'_>) -> Result<(), Stop> {
    use How::{Button, Form, Menu};

    let chosen = asked.chosen();
    let member_id = asked.member_id.unwrap_or_default();
    match (asked.action, asked.how) {
        ("salon", Button) => Ok(doors::open(click, Tab::Channel).await?),
        ("membres", Button) => Ok(doors::open(click, Tab::Members).await?),
        ("propriete", Button) => Ok(doors::open(click, Tab::Ownership).await?),
        ("reglages", Button) => Ok(doors::open_settings(click).await?),
        ("membre_ici", Menu) => Ok(doors::show_present_member(click, chosen).await?),
        ("membre_select", Menu) => Ok(doors::show_any_member(click, chosen).await?),
        ("reglages_mod", Menu) => Ok(staff_rights::change(click, asked.values).await?),
        ("saved_select", Menu) => saved_settings::used(click, chosen).await,

        ("bascule_verrou", Button) => lock::change(click, lock::Wish::Toggle).await,
        ("lock", Button) => lock::change(click, lock::Wish::Lock).await,
        ("unlock", Button) => lock::change(click, lock::Wish::Unlock).await,
        ("visibility_select", Menu) => visibility::choose(click, chosen).await,
        ("mode_select", Menu) => writing_mode::choose(click, chosen).await,
        ("chat", Button) => writing_mode::toggle_chat(click).await,

        ("limit", Button) => forms::ask_limit(click).await,
        ("rename", Button) => forms::ask_name(click).await,
        ("status", Button) => forms::ask_status(click).await,
        ("limit_modal", Form) => channel_settings::limit(click, asked.text).await,
        ("rename_modal", Form) => channel_settings::rename(click, asked.text).await,
        ("status_modal", Form) => channel_settings::set_status(click, asked.text).await,

        ("reserve", Button) => reservation::offer::open(click).await,
        ("reserve_select", Menu) => reservation::for_role::chosen(click, chosen).await,
        ("reserve_membres", Menu) => reservation::for_members::chosen(click, asked.values).await,
        ("resa_rien", Button) => overflow::leave_them(click).await,
        ("resa_deplacer", Button) => overflow::answered(click, overflow::Wish::Move).await,
        ("resa_deconnecter", Button) => overflow::answered(click, overflow::Wish::Disconnect).await,

        ("m_kick", Button) => members::act(click, member_id, Gesture::Kick, ChosenFrom::Card).await,
        ("m_ban", Button) => members::act(click, member_id, Gesture::Ban, ChosenFrom::Card).await,
        ("m_trust", Button) => {
            members::act(click, member_id, Gesture::Trust, ChosenFrom::Card).await
        }
        ("m_untrust", Button) => {
            members::act(click, member_id, Gesture::Untrust, ChosenFrom::Card).await
        }
        ("m_ecrire", Menu) => write_exception::choose(click, member_id, chosen).await,
        ("m_redemander", Button) => write_questions::ask_again(click, member_id).await,
        ("ecr_appliquer" | "ecr_garder" | "ecr_jamais", Button) => {
            write_questions::answered(click, member_id, asked.action).await
        }

        ("claim" | "reclamer", Button) => ownership::claim(click, asked).await,
        ("reclam_annuler", Button) => ownership::undo(click, member_id).await,
        ("leader", Menu) => ownership::chosen(click, asked).await,
        ("transfer", Button) => ownership::pick(click).await,
        ("transfer_select", Menu) => ownership::to_chosen(click, chosen).await,
        ("m_transfer", Button) => ownership::from_card(click, member_id).await,

        ("demander", Button) => access_requests::ask(click).await,
        ("demande_ok", Button) => answer(click, asked, Answer::LetIn).await,
        ("demande_non", Button) => answer(click, asked, Answer::Refuse).await,
        ("demande_ban", Button) => answer(click, asked, Answer::Ban).await,

        // From the panels of before the cards.
        ("kick", Button) => members::pick(click, Gesture::Kick).await,
        ("ban", Button) => members::pick(click, Gesture::Ban).await,
        ("trust", Button) => members::pick(click, Gesture::Trust).await,
        ("kick_select", Menu) => members::act(click, chosen, Gesture::Kick, ChosenFrom::Menu).await,
        ("ban_select", Menu) => members::act(click, chosen, Gesture::Ban, ChosenFrom::Menu).await,
        ("trust_select", Menu) => {
            members::act(click, chosen, Gesture::Trust, ChosenFrom::Menu).await
        }

        // A button of a panel from long ago, or a name nobody knows.
        _ => Err(Stop::Told(panel(click.around.lang, "err_action_failed"))),
    }
}
