//! `/dashboard/{guild_id}/custom-bot`, as `CustomBot.svelte`: the profile Kotbo
//! wears on this server, or that of the server's own bot; the way to that bot,
//! step by step, down to the switch; and the dashboard on the server's domain.
mod texts;

use runique::{
    axum::{extract::rejection::QueryRejection, http::Method},
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::DeserializeOwned,
    success,
};

use crate::bot::relay::Refusal;
use crate::common::response::Failure;
use crate::formulaires::custom_bot::{ACTIVITIES, BIO_MAX, BotProfile, BotToken, STATUSES};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::{
            check_action, is_from_htmx, leaving_for, refused, saying, saying_failed, why_refused,
        },
        member_visit::{Visit, render_page},
        page_links::link_to,
        refusal_texts,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/bot_identity.html";
/// All of it, for htmx. What changes neither the profile nor its form takes only
/// some parts of it, so that the edits stay.
const PART: &str = "pages/dashboard/configuration/_bot_identity_content.html";
const WHOLE: &str = "#custom-bot";
/// The part of the server's own bot, as htmx names it.
const OWN_BOT: &str = "cb-own-bot";
const PATH: &str = "/custom-bot";
const PORTAL: &str = "https://discord.com/developers/applications";

/// The bot takes a few seconds to connect, and writes its error only then: how
/// long to wait before each time it is read again.
const WAITS: [u8; 3] = [3, 5, 8];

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

/// What Discord says of a token.
#[derive(Deserialize)]
struct Tried {
    valid: bool,
    error: Option<String>,
    bot: Option<FoundBot>,
}

#[derive(Deserialize)]
struct FoundBot {
    id: String,
    username: String,
}

/// What the bot answers to a change.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Changed {
    /// The parts of the profile Discord refused.
    profile_errors: Vec<String>,
    dashboard_url: Option<String>,
    verified: bool,
    checks: Option<Checks>,
    config: Option<Config>,
}

/// Which records of the domain are there.
#[derive(Deserialize)]
struct Checks {
    txt: bool,
    pointing: bool,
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

#[derive(Default, Deserialize)]
pub struct Asked {
    /// How many times the bot being started was read again.
    waiting: Option<usize>,
    /// What the page shows of the bot: nothing is drawn while it is the same.
    seen: Option<String>,
    /// Whether the bot was invited.
    invited: Option<String>,
}

/// What a change adds to the page.
#[derive(Default)]
struct Just {
    /// The next time to read a bot that starts, in `WAITS`.
    waiting: Option<usize>,
    checks: Option<Checks>,
    /// The profile once sent, emptied: its images aren't there any more.
    profile_form: Option<BotProfile>,
}

/// What `pages/dashboard/configuration/bot_identity.html` shows.
#[derive(Serialize)]
struct IdentityPage {
    address: String,
    /// `Asked::seen`.
    seen: String,
    next_read: Option<NextRead>,
    /// Which records of the domain are there, once checked.
    is_pointing: Option<bool>,
    has_record: Option<bool>,
    token_form: BotToken,
    profile_form: BotProfile,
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
    bio_max: u32,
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
    unsaved: String,
    text: Texts,
}

#[derive(Serialize)]
struct NextRead {
    address: String,
    seconds: u8,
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
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let answer = visit.ask_bot::<Answer>(PATH).await;
    let mut just = Just::default();
    if is_from_htmx(&request.headers) {
        let same = || StatusCode::NO_CONTENT.into_response();
        let own = answer.as_ref().and_then(|answer| answer.own_bot.as_ref());
        let config = answer.as_ref().and_then(|answer| answer.config.as_ref());
        if asked.invited.is_some() {
            match own {
                None => {
                    let why = text("common_read_failed");
                    return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
                }
                Some(own) if !own.bot_in_guild => {
                    return Ok(saying_failed(same(), &text("cbd_invite_not_yet")));
                }
                Some(_) => {}
            }
        }
        if let Some(seen) = &asked.seen {
            let is_same = own
                .zip(config)
                .is_none_or(|(own, config)| *seen == seen_of(own, config));
            if is_same {
                return Ok(same());
            }
        }
        if let Some(read) = asked.waiting {
            let is_known =
                config.is_some_and(|config| config.is_running || config.last_error.is_some());
            just.waiting = (!is_known).then_some(read.saturating_add(1));
        }
    }
    show(&engine, &visit, request, answer, just).await
}

/// `POST /custom-bot/{change}`: the bot starts, stops and moves the other one.
pub async fn change_bot(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let change = request.get_path("change").unwrap_or_default().to_string();
    let (method, path, body) = match change.as_str() {
        "start" | "stop" | "switch" | "revert" => {
            (Method::POST, format!("{PATH}/{change}"), json!({}))
        }
        "verify-domain" => (Method::POST, format!("{PATH}/domain/verify"), json!({})),
        "own-bot-on" => (Method::PATCH, PATH.to_string(), json!({ "enabled": true })),
        "own-bot-off" => (Method::PATCH, PATH.to_string(), json!({ "enabled": false })),
        "domain-only-on" | "domain-only-off" => {
            let is_only = change == "domain-only-on";
            let body = json!({ "customDomainOnly": is_only });
            (Method::PATCH, PATH.to_string(), body)
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let changed: Changed = match send(&visit, method, &path, &body).await {
        Ok(changed) => changed,
        Err(refusal) => return Ok(refused_by_bot(&visit, &request, refusal).await),
    };
    let mut just = Just::default();
    let mut said = None;
    let mut failed = None;
    match change.as_str() {
        "start" => {
            just.waiting = Some(0);
            said = Some(text("cb_bot_starting"));
        }
        "stop" => said = Some(text("cb_bot_stopped")),
        "revert" => said = Some(text("cbd_reverted")),
        "switch" => {
            // The server is now served by its own bot: this dashboard no longer
            // sees it.
            success!(request.notices => text("cbd_switched"));
            let address = changed.dashboard_url.map_or_else(
                || link_to(visit.guild_id(), PATH),
                |dashboard| format!("{dashboard}/?guild={}", visit.guild_id()),
            );
            return Ok(leaving_for(&request, &address));
        }
        "verify-domain" if changed.verified => said = Some(text("cbd_domain_verified")),
        "verify-domain" => failed = Some(text("cbd_domain_not_ready")),
        "domain-only-on" | "domain-only-off" => said = Some(text("cb_config_saved")),
        _ => failed = partial(&changed),
    }
    just.checks = changed.checks;
    done(&engine, &visit, request, just, said, failed).await
}

/// `POST /custom-bot/token`: tried on Discord, then kept; the application's id is
/// that of its bot.
pub async fn connect_bot(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    let sent = request.form::<BotToken>(BotToken::NAME);
    let form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &back).await),
    };
    let token = form.token();
    let validate = format!("{PATH}/validate");
    let tried: Tried = match send(
        &visit,
        Method::POST,
        &validate,
        &json!({ "botToken": token }),
    )
    .await
    {
        Ok(tried) => tried,
        Err(refusal) => return Ok(refused_by_bot(&visit, &request, refusal).await),
    };
    let Some(found) = tried.bot.filter(|_| tried.valid) else {
        let why = tried.error.unwrap_or_else(|| text("cb_token_invalid"));
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
        return Ok(refused(&request, failure, &back).await);
    };
    let known = visit.ask_bot::<Answer>(PATH).await;
    let has_client = known
        .and_then(|answer| answer.config)
        .and_then(|config| config.bot_client_id)
        .is_some_and(|id| !id.is_empty());
    let mut body = json!({ "botToken": token });
    if !has_client {
        body["botClientId"] = found.id.as_str().into();
    }
    let changed: Changed = match send(&visit, Method::PATCH, PATH, &body).await {
        Ok(changed) => changed,
        Err(refusal) => return Ok(refused_by_bot(&visit, &request, refusal).await),
    };
    let mut just = Just::default();
    let mut failed = None;
    if changed.config.is_some_and(|config| config.is_running) {
        let start = format!("{PATH}/start");
        match send::<Value>(&visit, Method::POST, &start, &json!({})).await {
            Ok(_) => just.waiting = Some(0),
            Err(refusal) => failed = Some(refusal_texts::why(refusal)),
        }
    }
    let said = text_with(
        "cb_token_valid",
        &[("name", &found.username), ("id", &found.id)],
    );
    done(&engine, &visit, request, just, Some(said), failed).await
}

/// `POST /custom-bot/profile`: what the bot is called, looks like and does, and
/// the domain of its dashboard. What Discord refuses of it is said.
pub async fn save_profile(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = request.form::<BotProfile>(BotProfile::NAME);
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let back = link_to(visit.guild_id(), PATH);
            return Ok(refused(&request, why_refused(form.forms()), &back).await);
        }
    };
    let body = form.body(request.prisme.checked_data().unwrap_or(&StrMap::new()));
    let changed: Changed = match send(&visit, Method::PATCH, PATH, &body).await {
        Ok(changed) => changed,
        Err(refusal) => return Ok(refused_by_bot(&visit, &request, refusal).await),
    };
    form.forms_mut().clear_values();
    let just = Just {
        profile_form: Some(form),
        ..Just::default()
    };
    let said = Some(text("cb_config_saved"));
    done(&engine, &visit, request, just, said, partial(&changed)).await
}

async fn send<T: DeserializeOwned>(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<T, Refusal> {
    let answer = visit.send_to_bot(method, path, body).await?;
    Ok(serde_json::from_value(answer).map_err(|_| StatusCode::BAD_GATEWAY)?)
}

async fn refused_by_bot(visit: &Visit, request: &Page, refusal: Refusal) -> Response {
    let failure = Failure::refused(refusal.status, &refusal_texts::why(refusal));
    refused(request, failure, &link_to(visit.guild_id(), PATH)).await
}

/// What Discord refused of the profile, if anything.
fn partial(changed: &Changed) -> Option<String> {
    let details = changed.profile_errors.join(" · ");
    (!details.is_empty()).then(|| text_with("cbd_profile_partial", &[("details", &details)]))
}

/// What `Asked::seen` compares.
fn seen_of(own: &OwnBot, config: &Config) -> String {
    format!("{}-{}", own.bot_in_guild, config.is_running)
}

/// The page as it is after a change, with what there is to say; what failed goes
/// first.
async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    just: Just,
    said: Option<String>,
    failed: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        if let Some(said) = failed.or(said) {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    let answer = visit.ask_bot::<Answer>(PATH).await;
    let part = show(engine, visit, request, answer, just).await?;
    Ok(match (failed, said) {
        (Some(failed), _) => saying_failed(part, &failed),
        (None, Some(said)) => saying(part, &said),
        (None, None) => part,
    })
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    answer: Option<Answer>,
    mut just: Just,
) -> Result<Response, Failure> {
    let token_form = request.form::<BotToken>(BotToken::NAME);
    let profile_form = just
        .profile_form
        .take()
        .unwrap_or_else(|| request.form::<BotProfile>(BotProfile::NAME));
    let page = page_of(visit.guild_id(), answer, just, token_form, profile_form);
    if is_from_htmx(&request.headers) {
        let asks_own_bot = request
            .headers
            .get("hx-target")
            .is_some_and(|target| target.as_bytes() == OWN_BOT.as_bytes());
        // That part isn't in the page any more: all of it is replaced.
        let is_gone = asks_own_bot && (page.is_missing || !page.allowed);
        let mut part = render_page(request, PART, None, "identity", &page);
        if is_gone {
            for name in ["hx-retarget", "hx-reselect"] {
                let whole = HeaderValue::from_static(WHOLE);
                part.headers_mut().insert(name, whole);
            }
        }
        return Ok(part);
    }
    let Some((shell, _)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "identity",
        &page,
    ))
}

fn page_of(
    id: &str,
    answer: Option<Answer>,
    just: Just,
    token_form: BotToken,
    profile_form: BotProfile,
) -> IdentityPage {
    let is_missing = answer.is_none();
    let answer = answer.unwrap_or_default();
    let allowed = answer.allowed != Some(false);
    let config = answer.config.unwrap_or_default();
    let own = answer.own_bot.unwrap_or_default();
    let address = link_to(id, PATH);
    let next_read = just.waiting.and_then(|read| {
        Some(NextRead {
            address: format!("{address}?waiting={read}"),
            seconds: *WAITS.get(read)?,
        })
    });

    let seen = seen_of(&own, &config);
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
    IdentityPage {
        address,
        seen,
        next_read,
        is_pointing: just.checks.as_ref().map(|checks| checks.pointing),
        has_record: just.checks.as_ref().map(|checks| checks.txt),
        token_form,
        profile_form,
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
        unsaved: text_with("banner_unsaved_desc", &[("page", &text("cbx_title"))]),
        text: texts(texts::TEXTS),
    }
}
