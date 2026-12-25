//! What a newcomer goes through, in this order: a captcha, their identity, the
//! rules to accept. The first two are settings of the security pages.
use runique::prelude::*;

use super::{captcha::Captcha, identity::Identity};
use dashboard_frame::{
    layout::page_frame::Overview,
    visit::{member_visit::Visit, server_choices},
};
use tools::{
    forms::form_choices::{Choice, with_missing_choices},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub struct Arrival {
    steps: Vec<Step>,
    captcha: Option<Captcha>,
    captcha_page: String,
    identity: Option<Identity>,
    identity_page: String,
    acceptance: Acceptance,
}

#[derive(Serialize)]
struct Step {
    /// The part of the page it leads to.
    id: &'static str,
    title: String,
    description: String,
    icon: &'static str,
    state: String,
    is_on: bool,
}

#[derive(Serialize)]
struct Acceptance {
    is_on: bool,
    /// Asked before it is turned on.
    question: String,
    role_id: String,
    roles: Vec<Choice>,
    hides_channels: bool,
}

/// What the settings pick from.
#[derive(Default)]
pub struct Lists {
    pub channels: Vec<Choice>,
    pub voice: Vec<Choice>,
    pub roles: Vec<Choice>,
}

impl Arrival {
    pub async fn load(visit: &Visit, state: &Overview) -> Self {
        let (channels, voice, roles) = tokio::join!(
            server_choices::writable_channels(visit),
            server_choices::voice_channels(visit),
            server_choices::roles(visit),
        );
        let lists = Lists {
            channels: channels.unwrap_or_default(),
            voice: voice.unwrap_or_default(),
            roles: roles.unwrap_or_default(),
        };
        // Their routes close with their module.
        let captcha = async {
            if state.is_on("raid_protection") {
                Captcha::ask(visit, &lists).await
            } else {
                None
            }
        };
        let identity = async {
            if state.is_on("double_accounts") {
                Some(Identity::ask(visit, &lists, false).await)
            } else {
                None
            }
        };
        let (captcha, identity) = tokio::join!(captcha, identity);
        let id = visit.guild_id();
        let saved = &state.rules;
        let is_accepted = saved.regulation_verification_enabled;
        Self {
            steps: vec![
                Step::of(
                    ("step-captcha", "user-check"),
                    ("regulation_step_captcha", "regulation_step_captcha_desc"),
                    captcha.as_ref().map(Captcha::is_on),
                ),
                Step::of(
                    ("step-identity", "shield-check"),
                    ("regulation_step_identity", "regulation_step_identity_desc"),
                    identity.as_ref().map(Identity::is_on),
                ),
                Step::of(
                    ("step-rules", "gavel"),
                    ("regulation_step_rules", "regulation_step_rules_desc"),
                    Some(is_accepted),
                ),
            ],
            captcha,
            captcha_page: link_to(id, "/security/anti-raid/captcha"),
            identity,
            identity_page: link_to(id, "/security/accounts/verification"),
            acceptance: Acceptance {
                is_on: is_accepted,
                question: ["title", "desc1", "desc2"]
                    .map(|part| {
                        text_with(
                            &format!("regulation_warning_modal_{part}"),
                            &[("everyone", "@everyone")],
                        )
                    })
                    .join("\n\n"),
                role_id: saved.regulation_role_id.clone().unwrap_or_default(),
                roles: with_missing_choices(lists.roles, &[&saved.regulation_role_id], "@"),
                hides_channels: saved.regulation_lock_enabled,
            },
        }
    }
}

impl Step {
    /// `is_on`: `None` when it can't be set up from here.
    fn of(
        (id, icon): (&'static str, &'static str),
        (title, description): (&str, &str),
        is_on: Option<bool>,
    ) -> Self {
        Self {
            id,
            title: text(title),
            description: text(description),
            icon,
            state: text(match is_on {
                None => "regulation_step_unavailable",
                Some(true) => "regulation_step_on",
                Some(false) => "regulation_step_off",
            }),
            is_on: is_on == Some(true),
        }
    }
}
