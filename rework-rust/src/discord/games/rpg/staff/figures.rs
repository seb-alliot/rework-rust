//! Setting the coins, the level or the experience of a player.
use base_discord::requests::messages::Message;
use base_writing::{format::is_discord_id, sent_values::leading_number};
use discord_game_screens::{Panel, Rpg, Seat};
use discord_shared::{
    checks::failures::Failed,
    screens::{
        embeds,
        forms::{Form, TextField},
    },
    sending::calls::FormCall,
};
use guild_adventures::staff::{Figure, set_figure};
use guild_progression::{
    players::{Member, Playing},
    refusals::Stopped,
};

/// What `rpg:` calls the form once sent.
pub(super) const SENT: &str = "adminsetsubmit";
const MEMBER: &str = "membre";
const VALUE: &str = "valeur";

pub(super) const fn label_of(figure: Figure) -> &'static str {
    match figure {
        Figure::Balance => "rpg_hub_admin_btn_balance",
        Figure::Level => "rpg_hub_admin_btn_level",
        Figure::Xp => "rpg_hub_admin_btn_xp",
    }
}

pub(super) fn form(seat: &Seat<'_>, figure: Figure) -> Form {
    let label = seat.said(label_of(figure));
    let title = seat.said_with("rpg_hub_admin_set_modal_title", &[("stat", &label)]);
    let member = TextField::line(MEMBER).hint(seat.said("rpg_hub_admin_member_hint"));
    Form::new(Rpg::id(seat, SENT, &[figure.key()]), title)
        .with(seat.said("rpg_hub_admin_field_member"), member)
        .with(
            seat.said("rpg_hub_admin_field_value"),
            TextField::line(VALUE),
        )
}

pub(super) async fn set(seat: &Seat<'_>, form: &FormCall, figure: Figure) -> Result<(), Failed> {
    let typed = |field| form.text(field).unwrap_or_default();
    let member_id = member_in(typed(MEMBER));
    let (Some(member_id), Some(value)) = (member_id, leading_number(typed(VALUE))) else {
        let why = seat.said("rpg_hub_pay_invalid_recipient");
        return seat.tell_failure("rpg_admin_modify_error_title", why).await;
    };
    let member = Member {
        engine: seat.engine(),
        guild_id: seat.guild_id(),
        user_id: member_id,
        settings: seat.settings(),
    };
    if let Err(mut why) = set_figure(&member, figure, value).await {
        // Named by its label, and not as the database does.
        if let Stopped::Refused(refusal) = &mut why {
            for (name, value) in &mut refusal.values {
                if *name == "field" {
                    *value = seat.said(label_of(figure));
                }
            }
        }
        return seat.refuse(why).await;
    }
    let done = match figure {
        Figure::Balance => "rpg_admin_balance_set_desc",
        Figure::Level => "rpg_admin_level_set_desc",
        Figure::Xp => "rpg_admin_xp_set_desc",
    };
    let value = value.to_string();
    let values = [("id", member_id), ("value", value.as_str())];
    let title = seat.said("rpg_admin_stats_updated_title");
    let embed = embeds::success(seat.call.lang, &title, seat.said_with(done, &values)).await;
    seat.call.answer_privately(&Message::embed(embed)).await
}

/// The member named, by a mention or an identifier and nothing around.
fn member_in(typed: &str) -> Option<&str> {
    let typed = typed.trim();
    let mention = typed.strip_prefix("<@").and_then(|id| id.strip_suffix('>'));
    let id = mention.map_or(typed, |id| id.strip_prefix('!').unwrap_or(id));
    is_discord_id(id).then_some(id)
}
