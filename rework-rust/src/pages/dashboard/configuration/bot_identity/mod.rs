//! `/dashboard/{guild_id}/custom-bot`, as `CustomBot.svelte`: the profile Kotbo
//! wears on this server, or that of the server's own bot; the way to that bot,
//! step by step, down to the switch; and the dashboard on the server's domain.
mod texts;

use runique::prelude::*;

use crate::common::response::Failure;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/bot_identity.html";
const PATH: &str = "/custom-bot";
const BIO_MAX: usize = 190;
const PORTAL: &str = "https://discord.com/developers/applications";

const STATUSES: [(&str, &str, &str); 4] = [
    ("ONLINE", "cbx_status_online", "online"),
    ("IDLE", "cbx_status_idle", "idle"),
    ("DND", "cbx_status_dnd", "dnd"),
    ("INVISIBLE", "cbx_status_invisible", "invisible"),
];

const ACTIVITIES: [(&str, &str); 6] = [
    ("NONE", "cbx_activity_none"),
    ("PLAYING", "cbx_activity_playing"),
    ("STREAMING", "cbx_activity_streaming"),
    ("LISTENING", "cbx_activity_listening"),
    ("WATCHING", "cbx_activity_watching"),
    ("COMPETING", "cbx_activity_competing"),
];

// ── What the bot answers ────────────────────────────────────────────────────

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Answer {
    /// `false` without the Plus offer: then there is no `config`.
    allowed: Option<bool>,
    config: Option<Config>,
    is_running: bool,
    own_bot: Option<OwnBot>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Config {
    enabled: bool,
    is_running: bool,
    last_error: Option<String>,
    secrets_unreadable: bool,
    /// Masked by the bot, as is the secret.
    bot_token: Option<String>,
    bot_client_id: Option<String>,
    bot_client_secret: Option<String>,
    bot_name: Option<String>,
    bot_avatar_url: Option<String>,
    bot_banner_url: Option<String>,
    bot_bio: Option<String>,
    bot_status: Option<String>,
    activity_type: Option<String>,
    activity_text: Option<String>,
    activity_url: Option<String>,
    custom_dashboard_url: Option<String>,
    custom_domain_verified_at: Option<String>,
    custom_domain_only: bool,
    domain: Option<Domain>,
}

#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Domain {
    /// `None`: this instance offers no domain of one's own.
    target: Option<String>,
    verification: Option<Record>,
    redirect_uri: Option<String>,
    active: bool,
}

#[derive(Deserialize, Serialize, Default)]
#[serde(default)]
struct Record {
    name: String,
    value: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct OwnBot {
    switched: bool,
    bot_in_guild: bool,
    kotbo_in_guild: bool,
    invite_permissions: String,
    kotbo_client_id: String,
}

// ── What the page shows ─────────────────────────────────────────────────────

/// What `pages/dashboard/configuration/bot_identity.html` shows.
#[derive(Serialize)]
struct IdentityPage {
    api: String,
    guild_id: String,
    billing: String,
    /// The bot didn't answer, or refused.
    is_missing: bool,
    allowed: bool,
    running_without_plan: bool,
    own_on: bool,
    has_token: bool,
    is_running: bool,
    switched: bool,
    kotbo_in_guild: bool,
    bot_in_guild: bool,
    last_error: Option<String>,
    secrets_unreadable: bool,
    token: String,
    portal: String,
    error_portal: String,
    profile: Profile,
    statuses: Vec<Choice>,
    activities: Vec<Choice>,
    /// The names of the link fields of the images.
    avatar_link: String,
    banner_link: String,
    bio_max: usize,
    /// `{count}` left to the script.
    bio_count: String,
    steps: Vec<Step>,
    may_switch: bool,
    own_invite: String,
    kotbo_invite: String,
    own_off_confirm: String,
    switch_confirm: String,
    revert_confirm: String,
    domain: Domain,
    domain_state: &'static str,
    saved_host: String,
    domain_verified: bool,
    domain_only: bool,
    active_title: String,
    open_dashboard: String,
    secret_placeholder: String,
    /// The texts the script says, its `{…}` filled there.
    token_valid: String,
    profile_partial: String,
    text: Texts,
}

/// What the form holds when the page opens.
#[derive(Serialize)]
struct Profile {
    name: String,
    avatar: String,
    banner: String,
    bio: String,
    status: String,
    activity_type: String,
    activity_text: String,
    activity_url: String,
    host: String,
    client_id: String,
    /// The name the preview shows without one.
    fallback_name: String,
    activity_label: String,
    status_dot: &'static str,
}

#[derive(Serialize)]
struct Choice {
    value: &'static str,
    label: String,
    dot: &'static str,
    picked: bool,
}

#[derive(Serialize)]
struct Step {
    key: &'static str,
    number: usize,
    title: String,
    is_done: bool,
    is_current: bool,
    /// A step done is folded, unless it is the current one.
    is_open: bool,
}

/// The address that adds a bot to this server, with what it needs.
fn invite_url(client_id: &str, permissions: &str, guild_id: &str) -> String {
    let is_id =
        |value: &str| !value.is_empty() && value.chars().all(|digit| digit.is_ascii_digit());
    if !is_id(client_id) || !is_id(permissions) {
        return String::new();
    }
    format!(
        "https://discord.com/oauth2/authorize?client_id={client_id}&scope=bot+applications.commands&permissions={permissions}&guild_id={guild_id}&disable_guild_select=true"
    )
}

/// A question with its consequences, for `confirm()`.
fn question(title: &str, description: &str, impacts: &[String]) -> String {
    let mut said = format!("{}\n\n{}", text(title), text(description));
    for impact in impacts {
        said.push_str("\n• ");
        said.push_str(impact);
    }
    said
}

pub async fn custom_bot(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Some((shell, _state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let answer = visit.ask_bot::<Answer>(PATH).await;
    let is_missing = answer.is_none();
    let answer = answer.unwrap_or_default();
    let allowed = answer.allowed != Some(false);
    let config = answer.config.unwrap_or_default();
    let own = answer.own_bot.unwrap_or_default();

    let own_on = config.enabled;
    let has_token = config.bot_token.is_some();
    let is_running = config.is_running;
    let saved_host = config.custom_dashboard_url.clone().unwrap_or_default();
    let oauth_ready = config.bot_client_id.is_some() && config.bot_client_secret.is_some();
    let domain = config.domain.unwrap_or_default();
    let domain_state = if saved_host.is_empty() {
        "none"
    } else if config.custom_domain_verified_at.is_none() {
        "dns"
    } else if !oauth_ready {
        "oauth"
    } else if domain.active {
        "active"
    } else {
        "syncing"
    };

    let status = config.bot_status.clone().unwrap_or_else(|| "ONLINE".into());
    let activity_type = config
        .activity_type
        .clone()
        .unwrap_or_else(|| "NONE".into());
    let activity_text = config.activity_text.clone().unwrap_or_default();
    let activity_label = ACTIVITIES
        .iter()
        .find(|(value, _)| *value == activity_type)
        .filter(|(value, _)| own_on && *value != "NONE" && !activity_text.is_empty())
        .map(|(_, label)| format!("{} {activity_text}", text(label)))
        .unwrap_or_default();
    let status_dot = STATUSES
        .iter()
        .find(|(value, ..)| *value == status)
        .filter(|_| own_on)
        .map_or("online", |(.., dot)| *dot);

    let done = [
        ("token", text("cbd_s_token"), has_token),
        ("start", text("cbd_s_start"), is_running),
        (
            "domain",
            format!("{} ({})", text("cbd_s_domain"), text("cbd_optional")),
            domain_state == "active",
        ),
        ("invite", text("cbd_s_invite"), own.bot_in_guild),
        ("switch", text("cbd_s_switch"), own.switched),
    ];
    let current = done
        .iter()
        .find(|(_, _, is_done)| !is_done)
        .map_or("switch", |(key, ..)| *key);
    let steps = done
        .into_iter()
        .enumerate()
        .map(|(index, (key, title, is_done))| Step {
            key,
            number: index + 1,
            title,
            is_done,
            is_current: key == current,
            is_open: key == current || !is_done,
        })
        .collect();

    let client_id = config.bot_client_id.clone().unwrap_or_default();
    let page = IdentityPage {
        api: format!("/api/dashboard/guilds/{id}"),
        guild_id: id.to_string(),
        billing: link_to(id, "/billing"),
        is_missing,
        allowed,
        running_without_plan: !allowed && answer.is_running,
        own_on,
        has_token,
        is_running,
        switched: own.switched,
        kotbo_in_guild: own.kotbo_in_guild,
        bot_in_guild: own.bot_in_guild,
        last_error: config.last_error.filter(|error| !error.is_empty()),
        secrets_unreadable: config.secrets_unreadable,
        token: config.bot_token.unwrap_or_default(),
        portal: PORTAL.into(),
        error_portal: if client_id.is_empty() {
            PORTAL.into()
        } else {
            format!("{PORTAL}/{client_id}/bot")
        },
        profile: Profile {
            name: config.bot_name.unwrap_or_default(),
            avatar: config.bot_avatar_url.unwrap_or_default(),
            banner: config.bot_banner_url.unwrap_or_default(),
            bio: config.bot_bio.unwrap_or_default(),
            fallback_name: if own_on {
                text("cbx_name_ph")
            } else {
                "Kotbo".into()
            },
            status: status.clone(),
            activity_type: activity_type.clone(),
            activity_text,
            activity_url: config.activity_url.unwrap_or_default(),
            host: saved_host.clone(),
            client_id: client_id.clone(),
            activity_label,
            status_dot,
        },
        statuses: STATUSES
            .iter()
            .map(|(value, label, dot)| Choice {
                value,
                label: text(label),
                dot,
                picked: *value == status,
            })
            .collect(),
        activities: ACTIVITIES
            .iter()
            .map(|(value, label)| Choice {
                value,
                label: text(label),
                dot: "",
                picked: *value == activity_type,
            })
            .collect(),
        avatar_link: text_with("imgp_link_label", &[("label", &text("cbx_avatar"))]),
        banner_link: text_with("imgp_link_label", &[("label", &text("cbx_banner"))]),
        bio_max: BIO_MAX,
        bio_count: text_with("cbx_bio_count", &[("max", &BIO_MAX.to_string())]),
        steps,
        may_switch: has_token && is_running && own.bot_in_guild,
        own_invite: invite_url(&client_id, &own.invite_permissions, id),
        kotbo_invite: invite_url(&own.kotbo_client_id, &own.invite_permissions, id),
        own_off_confirm: question("cbd_own_off_confirm", "cbd_own_off_desc", &[]),
        switch_confirm: question(
            "cbd_switch_confirm",
            "cbd_switch_confirm_desc",
            &[
                text("cbd_switch_impact_kotbo"),
                if domain_state == "active" {
                    text_with("cbd_switch_impact_dashboard", &[("host", &saved_host)])
                } else {
                    text("cbd_switch_impact_nodash")
                },
                text("cbd_switch_impact_back"),
            ],
        ),
        revert_confirm: question("cbd_revert_confirm", "cbd_revert_confirm_desc", &[]),
        domain,
        domain_state,
        domain_verified: config.custom_domain_verified_at.is_some(),
        domain_only: config.custom_domain_only,
        active_title: text_with("cbd_state_active", &[("host", &saved_host)]),
        open_dashboard: format!("https://{saved_host}"),
        secret_placeholder: match &config.bot_client_secret {
            Some(secret) => text_with("cbx_secret_set", &[("value", secret)]),
            None => text("cbx_secret_ph"),
        },
        saved_host,
        token_valid: text_with("cb_token_valid", &[("name", "{name}"), ("id", "{id}")]),
        profile_partial: text_with("cbd_profile_partial", &[("details", "{details}")]),
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "identity", &page).await)
}
