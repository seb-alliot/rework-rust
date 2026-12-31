//! What the owner is shown of who asks: enough to decide without leaving the channel.
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Component, Style},
    },
    server_content::server::Member,
};
use base_writing::sent_values::date_in;

use crate::{
    around::{Around, now_in_ms},
    journal::lifetime::in_words,
    panel::{
        buttons::button,
        icons::{BAN, CHECK, CROSS, DOT, Icons, PROFILE},
    },
    sub_panels::{ACCENT, member_card::highest_role},
    texts::{panel, panel_with},
};

pub struct RequestCard {
    embed: Embed,
    answers: Component,
}

impl RequestCard {
    /// `ends_at` in milliseconds.
    pub fn of(
        around: &Around,
        icons: &Icons,
        channel_id: &str,
        member: &Member,
        was_refused: bool,
        ends_at: i64,
    ) -> Self {
        let (lang, now) = (around.lang, now_in_ms());
        let joined_at = member.joined_at.as_deref().and_then(date_in);
        let since = match joined_at {
            Some(joined_at) => {
                let lasted = now - joined_at.and_utc().timestamp_millis();
                let duration = in_words(lasted, lang);
                panel_with(lang, "since_for", &[("duration", &duration)])
            }
            None => panel(lang, "date_unknown"),
        };
        let role = highest_role(around.server(), member);
        let role = role.map_or_else(|| panel(lang, "role_member"), |role| role.name.clone());
        let (icon, refused) = if was_refused {
            (CROSS, "yes_cap")
        } else {
            (DOT, "no_cap")
        };
        let refused = icons.before(icon, &panel(lang, refused));
        let title = panel_with(lang, "request_title", &[("name", member.shown_name())]);
        let left = in_words(Ord::max(ends_at - now, 0), lang);
        let embed = Embed {
            title: icons.before(PROFILE, &title),
            color: ACCENT,
            fields: vec![
                (panel(lang, "field_in_server"), since, true),
                (panel(lang, "field_role"), role, true),
                (panel(lang, "field_already_denied"), refused, true),
            ],
            footer: Some(panel_with(lang, "request_expires", &[("duration", &left)])),
            ..Embed::default()
        };
        // The message may be out of the channel: its buttons say which one it is about.
        let answer = |action: &str, name: &str, style, icon| {
            let id = format!("{action}:{}:{channel_id}", member.id());
            button(style, &id, panel(lang, name)).with_emoji(&icons.draw(icon))
        };
        let answers = Component::buttons(vec![
            answer("demande_ok", "action_trust", Style::Success, CHECK),
            answer("demande_non", "btn_deny", Style::Danger, CROSS),
            answer("demande_ban", "btn_deny_ban", Style::Secondary, BAN),
        ]);
        Self { embed, answers }
    }

    pub fn message(&self) -> Message {
        Message::embed(self.embed.clone()).with_components(vec![self.answers.clone()])
    }
}
