//! Giving the channel to someone: from their card, or from the menu of the ownership.
use base_discord::server_content::server::Member;
use guild_temp_voice::{
    acting::{Action, MemberAction, may_act_on},
    open,
};

use super::{
    change::{Changed, change_owner},
    stages::{self, Stage},
};
use crate::{
    actions::{
        Stop, allowed, enter,
        members::{self, ChosenFrom},
    },
    channel::OnDiscord,
    clicks::click::Click,
    panel::icons::{CROWN, WARNING},
    sub_panels::{Screen, choosing, member_card, notice},
    texts::{panel, panel_with},
};

const TRANSFER: MemberAction = MemberAction::Transfer;

/// Asks to whom. To its present owner, it would change nothing.
pub async fn pick(click: &Click<'_>) -> Result<(), Stop> {
    allowed(click, Action::To(TRANSFER))?;
    let lang = click.around.lang;
    let placeholder = panel(lang, "pick_member_placeholder");
    let owner_id = Some(click.open.owner_id.as_str());
    let menu = choosing::members(click, "transfer_select", placeholder, 1, owner_id).await;
    let Some(menu) = menu else {
        return Err(Stop::Told(click.text(WARNING, "err_nobody_to_act_on")));
    };
    let asked = notice(panel(lang, "pick_transfer"));
    let screen = Screen::under(vec![asked], vec![menu]);
    Ok(click.answers.show(screen).await?)
}

/// The member chosen in the menu.
pub async fn to_chosen(click: &mut Click<'_>, member_id: &str) -> Result<(), Stop> {
    if member_id.is_empty() {
        let why = panel(click.around.lang, "err_no_member_selected");
        return Err(Stop::Told(why));
    }
    transfer(click, member_id, ChosenFrom::Menu).await
}

pub async fn from_card(click: &mut Click<'_>, member_id: &str) -> Result<(), Stop> {
    may_transfer(click)?;
    transfer(click, member_id, ChosenFrom::Card).await
}

fn may_transfer(click: &Click<'_>) -> Result<(), Stop> {
    let may = click.may(Action::To(TRANSFER));
    may.map_err(|refusal| Stop::Told(click.icons.before(CROWN, &refusal.said)))
}

async fn transfer(click: &mut Click<'_>, member_id: &str, from: ChosenFrom) -> Result<(), Stop> {
    let next = members::read(click, member_id).await?;
    let lang = click.around.lang;
    // It would never give the channel to anyone, nor close it.
    if next.user.bot {
        return Err(Stop::Told(panel(lang, "err_bot_target")));
    }
    let done = give(click, &next, from).await;
    click.refresh_after(&done);
    let (changed, stage) = done?;
    if let Some(stage) = stage {
        stage.tell_taken_by(next.id()).await;
    }
    let name = [("name", next.shown_name())];
    click
        .answers
        .tell(panel_with(lang, "transferred", &name))
        .await;
    changed.note(click, &next).await;
    Ok(())
}

/// Gives the stage it ends too, whose message is then to be closed.
async fn give(
    click: &mut Click<'_>,
    next: &Member,
    from: ChosenFrom,
) -> Result<(Changed, Option<Stage>), Stop> {
    let _turn = enter(click).await?;
    let lang = click.around.lang;
    // The staff may give their powers back to the owner that way.
    if from == ChosenFrom::Menu && next.id() == click.open.owner_id && !click.is_staff {
        return Err(Stop::Told(panel(lang, "err_owner_target")));
    }
    may_transfer(click)?;
    let mut channel = OnDiscord::read(&click.around.guild_id, &click.channel_id).await?;
    if from == ChosenFrom::Card {
        let target = member_card::target(click, &channel, next);
        let rights = &click.settings.staff_rights;
        let may = may_act_on(click.role, TRANSFER, rights, &target, lang);
        may.map_err(|refusal| Stop::Told(click.icons.before(CROWN, &refusal.said)))?;
    }
    let changed = change_owner(click, &mut channel, next).await?;
    if changed.former_id != next.id() {
        // The one it was given to may not be there: they never left.
        open::change(&click.channel_id, |open| open.owner_left_at = None);
    }
    Ok((changed, stages::end(&click.channel_id)))
}
