//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Just, OWN_BOT, OwnBot, PART, PATH, PORTAL, TEMPLATE, WHOLE,
    bot_answers::{Answer, Config, Domain},
    profile_and_steps::{Choice, Profile, Step, invite_url, question, steps, switch_question},
    texts::TEXTS,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use forms_custom_bot::{ACTIVITIES, BIO_MAX, BotProfile, BotToken, STATUSES};
use tools::{
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// The bot takes a few seconds to connect, and writes its error only then: how
/// long to wait before each time it is read again.
const WAITS: [u8; 3] = [3, 5, 8];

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
    text: &'static Texts,
}

#[derive(Serialize)]
struct NextRead {
    address: String,
    seconds: u8,
}

/// What `Asked::seen` compares.
pub(super) fn identity_fingerprint(own: &OwnBot, config: &Config) -> String {
    format!("{}-{}", own.bot_in_guild, config.is_running)
}

/// The page, or its part for htmx.
pub(super) async fn show(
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

/// How far the domain of the server went.
fn domain_state(config: &Config, domain: &Domain) -> &'static str {
    let host = config.custom_dashboard_url.as_deref().unwrap_or_default();
    if host.is_empty() {
        "none"
    } else if config.custom_domain_verified_at.is_none() {
        "dns"
    } else if config.bot_client_id.is_none() || config.bot_client_secret.is_none() {
        "oauth"
    } else if domain.active {
        "active"
    } else {
        "syncing"
    }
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
    let mut config = answer.config.unwrap_or_default();
    let own = answer.own_bot.unwrap_or_default();
    let address = link_to(id, PATH);
    let next_read = just.waiting.and_then(|read| {
        Some(NextRead {
            address: format!("{address}?waiting={read}"),
            seconds: *WAITS.get(read)?,
        })
    });
    let seen = identity_fingerprint(&own, &config);
    let has_token = config.bot_token.is_some();
    let domain = config.domain.take().unwrap_or_default();
    let domain_state = domain_state(&config, &domain);
    let steps = steps(&config, &own, domain_state);
    let profile = Profile::of(&mut config);
    let checks = just.checks.as_ref();
    IdentityPage {
        address,
        seen,
        next_read,
        is_pointing: checks.map(|checks| checks.pointing),
        has_record: checks.map(|checks| checks.txt),
        token_form,
        profile_form,
        billing: link_to(id, "/billing"),
        is_missing,
        allowed,
        running_without_plan: !allowed && answer.is_running,
        own_on: config.enabled,
        has_token,
        is_running: config.is_running,
        switched: own.switched,
        kotbo_in_guild: own.kotbo_in_guild,
        bot_in_guild: own.bot_in_guild,
        last_error: config.last_error.filter(|error| !error.is_empty()),
        secrets_unreadable: config.secrets_unreadable,
        token: config.bot_token.unwrap_or_default(),
        portal: PORTAL.into(),
        error_portal: if profile.client_id.is_empty() {
            PORTAL.into()
        } else {
            format!("{PORTAL}/{}/bot", profile.client_id)
        },
        statuses: STATUSES
            .iter()
            .map(|(value, label, dot)| Choice::of(value, label, dot, &profile.status))
            .collect(),
        activities: ACTIVITIES
            .iter()
            .map(|(value, label)| Choice::of(value, label, "", &profile.activity_type))
            .collect(),
        avatar_link: text_with("imgp_link_label", &[("label", &text("cbx_avatar"))]),
        banner_link: text_with("imgp_link_label", &[("label", &text("cbx_banner"))]),
        bio_max: BIO_MAX,
        bio_count: text_with("cbx_bio_count", &[("max", &BIO_MAX.to_string())]),
        steps,
        may_switch: has_token && config.is_running && own.bot_in_guild,
        own_invite: invite_url(&profile.client_id, &own.invite_permissions, id),
        kotbo_invite: invite_url(&own.kotbo_client_id, &own.invite_permissions, id),
        own_off_confirm: question("cbd_own_off_confirm", "cbd_own_off_desc", &[]),
        switch_confirm: switch_question(domain_state, &profile.host),
        revert_confirm: question("cbd_revert_confirm", "cbd_revert_confirm_desc", &[]),
        domain,
        domain_state,
        domain_verified: config.custom_domain_verified_at.is_some(),
        domain_only: config.custom_domain_only,
        active_title: text_with("cbd_state_active", &[("host", &profile.host)]),
        open_dashboard: format!("https://{}", profile.host),
        secret_placeholder: match &config.bot_client_secret {
            Some(secret) => text_with("cbx_secret_set", &[("value", secret)]),
            None => text("cbx_secret_ph"),
        },
        saved_host: profile.host.clone(),
        profile,
        unsaved: text_with("banner_unsaved_desc", &[("page", &text("cbx_title"))]),
        text: kept_texts(TEXTS),
    }
}
