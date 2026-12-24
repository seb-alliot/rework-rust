//! What can be done with the tournament.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{DEEDS_FORM, Known, board_tab::has_no_draw};
use crate::answer::{Status, Tournament};
use pages_core::dashboard::shared::{
    forms::form_choices::channel_name,
    writing::translated_texts::{text, text_with},
};

/// As the title of a tournament may be.
const LONGEST_TITLE: usize = 100;

/// A button that writes: `components/tournaments/write.html`.
#[derive(Serialize)]
pub struct Write {
    pub label: String,
    /// Where the form of the sheet is sent.
    pub sends: String,
    pub confirms: String,
    /// What the button of the question says, and its tone.
    pub confirm_label: String,
    pub tone: &'static str,
}

impl Write {
    pub fn new(label: String, sends: String) -> Self {
        Self {
            label,
            sends,
            confirms: String::new(),
            confirm_label: String::new(),
            tone: "",
        }
    }

    /// `title` and `description`: their texts, already written.
    pub fn asking(self, title: &str, description: &str) -> Self {
        Self {
            confirms: format!("{title}\n\n{description}"),
            confirm_label: self.label.clone(),
            ..self
        }
    }

    /// The question warns of a loss.
    pub fn at_risk(self) -> Self {
        Self {
            tone: "danger",
            ..self
        }
    }
}

#[derive(Serialize)]
pub(super) struct StartForm {
    sends: String,
    /// It is the first thing to do.
    is_main: bool,
    /// Why it can't start.
    blocked: Option<String>,
    /// The matches are picked by hand: nothing to draw.
    has_no_draw: bool,
}

/// As `components/actions/menu.html` takes it.
#[derive(Default, Serialize)]
pub(super) struct MenuItem {
    label: String,
    pub(super) description: String,
    icon: &'static str,
    href: String,
    opens_new: bool,
    /// The dialog it opens.
    opens: &'static str,
    sends: String,
    /// The form of the sheet.
    form: &'static str,
    confirms: String,
    confirm_label: String,
    tone: &'static str,
}

impl Known<'_> {
    fn write(&self, label: &str, deed: &str) -> Write {
        Write::new(text(label), format!("{}/{deed}", self.sends()))
    }

    /// Why it can't start.
    fn blocker(&self) -> Option<String> {
        if self.detail.entrants.len() < 2 {
            Some(text("trn_start_needs_two"))
        } else if self.tournament().vote_minutes > 0 && self.tournament().channel_id.is_none() {
            Some(text("trn_votes_needs_channel"))
        } else {
            None
        }
    }

    /// Opening the entries comes first, starting next. Without a channel, or for
    /// votes that are ready, a draft starts at once.
    pub(super) fn first_actions(&self) -> (Option<Write>, Option<StartForm>) {
        let tournament = self.tournament();
        if !self.may_manage || !tournament.status.is_open() {
            return (None, None);
        }
        let blocked = self.blocker();
        let has_ready_votes = tournament.vote_minutes > 0 && blocked.is_none();
        let publish = (tournament.status == Status::Draft && !has_ready_votes)
            .then(|| self.publish())
            .flatten();
        let start = StartForm {
            sends: format!("{}/start", self.sends()),
            is_main: publish.is_none(),
            blocked,
            has_no_draw: has_no_draw(tournament),
        };
        (publish, Some(start))
    }

    /// `None` without a channel.
    fn publish(&self) -> Option<Write> {
        let tournament = self.tournament();
        let channel = channel_name(tournament.channel_id.as_deref()?, self.channels);
        Some(self.write("trn_btn_publish", "publish").asking(
            &text_with("trn_publish_confirm_title", &[("title", &tournament.title)]),
            &text_with("trn_publish_confirm_desc", &[("channel", &channel)]),
        ))
    }

    pub(super) fn menu(&self, start: Option<&StartForm>) -> Vec<MenuItem> {
        let tournament = self.tournament();
        let status = tournament.status;
        let mut items = Vec::new();
        if let (Some(channel), Some(message)) = (&tournament.channel_id, &tournament.message_id) {
            items.push(MenuItem {
                label: text("trn_btn_discord"),
                icon: "external-link",
                href: format!(
                    "https://discord.com/channels/{}/{channel}/{message}",
                    self.guild_id
                ),
                opens_new: true,
                ..MenuItem::default()
            });
        }
        if !self.may_manage {
            return items;
        }
        if status != Status::Cancelled {
            items.push(MenuItem {
                label: text("trn_btn_edit"),
                icon: "pencil",
                href: format!("{}?edit={}", self.address, tournament.id),
                ..MenuItem::default()
            });
        }
        if start.is_some_and(|start| !start.is_main && start.blocked.is_none()) {
            items.push(MenuItem {
                label: text("trn_btn_start"),
                description: text("trn_menu_start_desc"),
                icon: "play",
                opens: "start-form",
                ..MenuItem::default()
            });
        }
        if status == Status::Draft
            && start.is_some_and(|start| start.is_main)
            && let Some(publish) = self.publish()
        {
            items.push(MenuItem::writing(publish, "send"));
        }
        items.push(MenuItem::writing(
            self.write("trn_btn_duplicate", "copy"),
            "copy",
        ));
        if status.has_started() {
            let reopen = self.write("trn_btn_reopen", "reopen").asking(
                &text("trn_reopen_confirm_title"),
                &text("trn_reopen_confirm_desc"),
            );
            items.push(MenuItem {
                description: text("trn_menu_reopen_desc"),
                ..MenuItem::writing(reopen.at_risk(), "rotate-ccw")
            });
        }
        if !status.is_over() {
            let cancel = self.write("trn_btn_cancel", "cancel").asking(
                &text("trn_cancel_confirm_title"),
                &text("trn_cancel_confirm_desc"),
            );
            items.push(MenuItem::writing(cancel.at_risk(), "ban"));
        }
        let delete = self.write("trn_btn_delete", "delete").asking(
            &text_with("trn_delete_confirm_title", &[("title", &tournament.title)]),
            &text("trn_delete_confirm_desc"),
        );
        items.push(MenuItem::writing(delete.at_risk(), "trash"));
        items
    }
}

/// What a copy of `tournament` starts with: neither its entrants, its date nor the
/// matches picked by hand, which name them.
pub fn copy_of(tournament: &Tournament) -> Value {
    let title = text_with("trn_copy_title", &[("title", &tournament.title)]);
    let phases: Vec<_> = tournament
        .phases
        .iter()
        .cloned()
        .map(|mut phase| {
            phase.layout = None;
            phase
        })
        .collect();
    json!({
        "title": title.chars().take(LONGEST_TITLE).collect::<String>(),
        "description": tournament.description,
        "channelId": tournament.channel_id,
        "phases": phases,
        "maxEntrants": tournament.max_entrants,
        "requiredRoleIds": tournament.required_role_ids,
        "resultRoleIds": tournament.result_role_ids,
        "scheduledAt": null,
        "voteMinutes": tournament.vote_minutes,
        "votesAtOnce": tournament.votes_at_once,
        "teamSize": tournament.team_size,
    })
}

impl MenuItem {
    fn writing(write: Write, icon: &'static str) -> Self {
        Self {
            label: write.label,
            icon,
            sends: write.sends,
            form: DEEDS_FORM,
            confirms: write.confirms,
            confirm_label: write.confirm_label,
            tone: write.tone,
            ..Self::default()
        }
    }
}
