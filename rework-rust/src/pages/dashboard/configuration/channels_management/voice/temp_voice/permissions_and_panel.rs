//! The rights of the owner, their panel and the channels open.
use runique::{prelude::*, translation::current_lang};

use super::{
    choices::{
        CLAIMERS, COLORS, COMPONENTS, LAYOUTS, MENTIONS, MODES, PolicyChoices, VISIBILITIES,
    },
    generators::{HANDOVER, allowed},
};
use crate::{
    answer::{Answer, ModPermissions, Policy},
    choice_cards::cards,
};
use pages_core::dashboard::shared::{
    forms::{
        form_choices::{Choice, with_missing_choices},
        shown_choices::ChoiceCard,
    },
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Permissions {
    pub(super) policy: Policy,
    choices: PolicyChoices,
    roles: Vec<Choice>,
    visibilities: Vec<ChoiceCard>,
    handover: Vec<Switch>,
    sends_message: bool,
    delay: i64,
    shortest_delay: u32,
    longest_delay: u32,
    delay_hint: String,
    claimers: Vec<ChoiceCard>,
    claimer: String,
}

#[derive(Serialize)]
struct Switch {
    name: &'static str,
    label: String,
    hint: String,
    is_on: bool,
}

#[derive(Serialize)]
pub(super) struct Panel {
    has_own_panels: bool,
    components: Vec<ChoiceCard>,
    component: String,
    modes: Vec<ChoiceCard>,
    mode: String,
    layouts: Vec<ChoiceCard>,
    layout: String,
    mentions: Vec<ChoiceCard>,
    mention: String,
    colors: Vec<ChoiceCard>,
    color: String,
}

#[derive(Serialize)]
pub(super) struct OpenChannels {
    channels: Vec<OpenChannel>,
    roles: Vec<Choice>,
}

#[derive(Serialize)]
struct OpenChannel {
    id: String,
    name: String,
    creator: String,
    avatar: Option<String>,
    members: String,
    role_id: Option<String>,
}

/// `/channels-management/temp-voice/channels`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TempChannel {
    id: String,
    name: String,
    creator_name: String,
    creator_avatar: Option<String>,
    members_count: i64,
    role_id: Option<String>,
}

pub(super) fn permissions(answer: Answer, roles: Vec<Choice>) -> Permissions {
    let policy = answer.temp_voice_defaults;
    let server = answer.temp_voice_mod_permissions;
    let switch = |name, label, hint, is_on| Switch {
        name,
        label: text(label),
        hint: text(hint),
        is_on,
    };
    let saved: Vec<_> = allowed([&policy].into_iter()).collect();
    let (shortest, longest) = HANDOVER;
    Permissions {
        roles: with_missing_choices(roles, &saved.iter().collect::<Vec<_>>(), ""),
        choices: PolicyChoices::new(),
        visibilities: cards(&VISIBILITIES),
        policy,
        handover: vec![
            switch(
                "handoverDmEnabled",
                "cm_tv_own_dm_label",
                "cm_tv_own_dm_hint",
                server.handover_dm_enabled,
            ),
            switch(
                "claimEmbedEnabled",
                "cm_tv_own_embed_label",
                "cm_tv_own_embed_hint",
                server.claim_embed_enabled,
            ),
            switch(
                "moderatorClaimOverride",
                "cm_tv_own_override_label",
                "cm_tv_own_override_hint",
                server.moderator_claim_override,
            ),
            switch(
                "deleteWhenEmpty",
                "cm_tv_own_delete_label",
                "cm_tv_own_delete_hint",
                server.delete_when_empty,
            ),
        ],
        sends_message: server.handover_dm_enabled,
        delay: server.handover_delay_seconds,
        shortest_delay: shortest,
        longest_delay: longest,
        delay_hint: text_with(
            "cm_tv_own_delay_hint",
            &[
                ("min", &shortest.to_string()),
                ("max", &longest.to_string()),
            ],
        ),
        claimers: cards(&CLAIMERS),
        claimer: server.claim_who,
    }
}

pub(super) fn panel(server: ModPermissions) -> Panel {
    Panel {
        has_own_panels: server.per_generator_presentation,
        components: cards(&COMPONENTS),
        component: server.panel_components,
        modes: cards(&MODES),
        mode: server.panel_mode,
        layouts: cards(&LAYOUTS),
        layout: server.state_layout,
        mentions: cards(&MENTIONS),
        mention: server.owner_mention_placement,
        colors: cards(&COLORS),
        color: server.state_colors,
    }
}

pub(super) fn open_channels(open: Vec<TempChannel>, roles: Vec<Choice>) -> OpenChannels {
    let saved: Vec<_> = open.iter().map(|channel| &channel.role_id).collect();
    OpenChannels {
        roles: with_missing_choices(roles, &saved, ""),
        channels: open
            .into_iter()
            .map(|channel| OpenChannel {
                id: channel.id,
                name: channel.name,
                creator: channel.creator_name,
                avatar: channel.creator_avatar,
                members: connected(channel.members_count),
                role_id: channel.role_id,
            })
            .collect(),
    }
}

/// French keeps the singular for none.
fn connected(count: i64) -> String {
    let is_one = count == 1 || (count == 0 && current_lang().code() == "fr");
    let name = if is_one {
        "cm_members_connected_one"
    } else {
        "cm_members_connected_other"
    };
    text_with(name, &[("count", &number(count))])
}
