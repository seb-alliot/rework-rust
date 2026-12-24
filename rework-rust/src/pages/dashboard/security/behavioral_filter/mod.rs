//! `/dashboard/{guild_id}/security/filters/behavioral`: the behavioral detection
//! of spam (`/raid-protection/spam`), as `AntiSpamPanel.svelte`: its settings,
//! what its thresholds would have done over 14 days, and the detections to judge.
mod review;
mod texts;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use self::review::{Review, Sample};
use super::{
    answers::{blank, done, from_bot},
    filter_tabs::{FILTERS, filter_page, filter_tabs},
    settings_cards::{
        self, Card, Config, Field, Row, chips, fields, number, place, read_sent, switch, when,
    },
};
use crate::common::response::Failure;
use crate::formulaires::security::{CardSettings, Kind, Setting};
use crate::guild::access::Own;
use crate::guild::raid_protection::spam_samples;
use crate::guild::raid_protection::spam_settings;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, keeping},
        htmx_forms::{check_action, is_from_htmx, refused, saved, saying},
        measures::PageTab,
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/behavioral_filter.html";
/// What is under the tabs of the page, which its forms bring back.
const PARTS: &str = "pages/dashboard/security/_behavioral_filter.html";
const TAB: &str = "behavioral";
const MODULE: &str = "raid_protection";
/// The days the thresholds are measured on.
const DAYS: u32 = 14;
/// Never reached: a score goes up to 100.
const HIGHEST_THRESHOLD: i64 = 101;

/// `?shown=1` with no `pending`: every detection, not only those to judge.
#[derive(Deserialize, Default)]
pub struct Asked {
    pending: Option<String>,
    shown: Option<String>,
}

impl Asked {
    fn is_pending_only(&self) -> bool {
        self.shown.is_none() || self.pending.is_some()
    }
}

/// The same for a form of the page, sent with the filter of the detections.
fn is_pending_only(request: &Page) -> bool {
    let sent = |name| {
        let sent = request.prisme.checked_data();
        sent.is_some_and(|sent| sent.contains_key(name))
    };
    !sent("shown") || sent("pending")
}

/// `/raid-protection/spam?days=14`.
#[derive(Deserialize)]
struct Answer {
    /// `None` until they are saved.
    config: Option<Config>,
    stats: Option<Stats>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    #[serde(default)]
    total: u64,
    #[serde(default)]
    histogram: Vec<Band>,
    #[serde(default)]
    signals: Vec<SignalUse>,
    #[serde(default)]
    labels_needed: u64,
}

#[derive(Deserialize)]
struct Band {
    from: i64,
    to: i64,
    count: u64,
}

#[derive(Deserialize)]
struct SignalUse {
    #[serde(rename = "type")]
    kind: String,
    count: u64,
    weight: f64,
}

/// `/raid-protection/spam/samples`.
#[derive(Deserialize)]
struct Samples {
    #[serde(default)]
    samples: Vec<Sample>,
}

/// What `pages/dashboard/security/behavioral_filter.html` shows.
#[derive(Serialize)]
struct BehavioralPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// This page, where its forms are sent.
    here: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    activation: Card,
    tiers: Tiers,
    signals: Card,
    exemptions: Card,
    review: Review,
}

/// The thresholds, over what the last 14 days scored.
#[derive(Serialize)]
struct Tiers {
    /// Empty when nothing was scored.
    bands: Vec<ShownBand>,
    projection: Vec<Projected>,
    total: String,
    sliders: Vec<Slider>,
}

#[derive(Serialize)]
struct ShownBand {
    from: i64,
    count: u64,
    height: String,
    tooltip: String,
    /// The tier it falls in: `ban`, `timeout`, `delete`, `log` or `none`.
    tier: &'static str,
}

/// What the thresholds would have done; the page counts it again as they move.
#[derive(Serialize)]
struct Projected {
    tier: &'static str,
    label: String,
    count: u64,
}

#[derive(Serialize)]
struct Slider {
    name: &'static str,
    tier: &'static str,
    label: String,
    help: String,
    value: i64,
}

/// What the bot takes when it has nothing saved.
fn defaults() -> Config {
    let Value::Object(defaults) = json!({
        "enabled": false,
        "shadowMode": true,
        "logThreshold": 30,
        "deleteThreshold": 55,
        "timeoutThreshold": 75,
        "banThreshold": 95,
        "timeoutMinutes": 60,
        "alertChannelId": null,
        "bypassRoleIds": [],
        "bypassChannelIds": [],
        "typingSignalEnabled": true,
        "pasteSignalEnabled": true,
        "crossChannelEnabled": true,
        "duplicateEnabled": true,
        "cadenceEnabled": true,
        "contentEnabled": true,
        "trustEnabled": true,
        "windowSeconds": 30,
        "crossChannelThreshold": 3,
        "duplicateSimilarity": 0.85,
    }) else {
        unreachable!()
    };
    defaults
}

/// The thresholds, the lowest first: the setting, its tier, its texts.
const THRESHOLDS: [(&str, &str, &str); 4] = [
    ("logThreshold", "log", "asp_tier_log"),
    ("deleteThreshold", "delete", "asp_tier_delete"),
    ("timeoutThreshold", "timeout", "asp_tier_timeout"),
    ("banThreshold", "ban", "asp_tier_ban"),
];

/// The switches of the signals, with the signal that tells how much each did.
const SIGNALS: [(&str, &str, &str); 7] = [
    ("typingSignalEnabled", "asp_toggle_typing", "no_typing"),
    ("pasteSignalEnabled", "asp_toggle_paste", "paste_burst"),
    (
        "crossChannelEnabled",
        "asp_toggle_cross_channel",
        "cross_channel_burst",
    ),
    ("duplicateEnabled", "asp_toggle_duplicate", "near_duplicate"),
    ("cadenceEnabled", "asp_toggle_cadence", "inhuman_rate"),
    ("contentEnabled", "asp_toggle_content", "mention_burst"),
    ("trustEnabled", "asp_toggle_trust", ""),
];

pub async fn behavioral_filter(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked.is_pending_only()).await
}

/// `POST /security/filters/behavioral`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    spam_settings::check_write(&engine.db, &visit.member).await?;
    let page = filter_page(visit.guild_id(), TAB);
    let written = write(&engine, &visit, &request).await;
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if is_from_htmx(&request.headers) {
        let pending_only = is_pending_only(&request);
        let parts = show(&engine, &visit, request, pending_only).await?;
        return Ok(saved(parts));
    }
    Ok(done(&request, Some("ba_config_saved"), &page).await)
}

async fn write(engine: &AEngine, visit: &Visit, request: &Page) -> Result<(), Failure> {
    // Any day will do: only the settings are read there.
    let Some(content) = Content::of(visit, true, false).await else {
        let why = text("asp_config_unavailable");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let sliders = THRESHOLDS.map(|(name, ..)| Setting {
        name: name.to_string(),
        kind: Kind::Whole {
            min: 0,
            max: HIGHEST_THRESHOLD,
        },
    });
    let cards = [&content.activation, &content.signals, &content.exemptions];
    let sent = read_sent(request, cards, sliders.into()).await?;
    spam_settings::change(engine, &visit.member, &sent).await
}

/// `POST /security/filters/behavioral/detections/{sample_id}`: spam or not. The
/// bot weighs its signals again, which it keeps in its memory.
pub async fn judge(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    spam_settings::check_write(&engine.db, &visit.member).await?;
    let page = filter_page(visit.guild_id(), TAB);
    let sent = request.prisme.checked_data();
    let is_spam = sent.is_some_and(|sent| sent.get("is_spam").is_some_and(|is| is == "true"));
    let sample = request.get_path("sample_id").unwrap_or_default();
    let path = format!(
        "/raid-protection/spam/samples/{}/decision",
        urlencoding::encode(sample)
    );
    let judged = match check_action(&request).await {
        Ok(()) => visit
            .send_to_bot(Method::POST, &path, &json!({ "truePositive": is_spam }))
            .await
            .map_err(from_bot),
        Err(why) => Err(why),
    };
    if let Err(why) = judged {
        return Ok(refused(&request, why, &page).await);
    }
    let said = if is_spam {
        "asp_marked_true_positive"
    } else {
        "asp_marked_false_positive"
    };
    if is_from_htmx(&request.headers) {
        let pending_only = is_pending_only(&request);
        let parts = show(&engine, &visit, request, pending_only).await?;
        return Ok(saying(parts, &text(said)));
    }
    Ok(done(&request, Some(said), &page).await)
}

/// The page, or its parts for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    pending_only: bool,
) -> Result<Response, Failure> {
    let (shell, content) = tokio::join!(
        page_frame::load(engine, &visit.member, FILTERS),
        Content::of(visit, pending_only, true),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let page = BehavioralPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        here: filter_page(id, TAB),
        may_manage,
        content,
        text: texts(texts::TEXTS),
    };
    let form = blank::<CardSettings>(&request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    let is_parts = is_from_htmx(&request.headers) && page.content.is_some();
    let (template, shell) = if is_parts {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "behavioral", &page))
}

impl Content {
    /// `None` when the settings can't be read. `with_samples`: with the
    /// detections, that a write has no use for.
    async fn of(visit: &Visit, pending_only: bool, with_samples: bool) -> Option<Self> {
        let samples_path = if pending_only {
            "/raid-protection/spam/samples?pending=1"
        } else {
            "/raid-protection/spam/samples"
        };
        let settings_path = format!("/raid-protection/spam?days={DAYS}");
        let samples = async {
            if !with_samples {
                return None;
            }
            read_answer::<Samples>(async {
                spam_samples::read(
                    visit.engine(),
                    Own(visit.member.clone()),
                    query_in(samples_path)?,
                )
                .await
            })
            .await
        };
        let (answer, samples, channels, places, roles) = tokio::join!(
            read_answer::<Answer>(async {
                spam_settings::read(
                    visit.engine(),
                    Own(visit.member.clone()),
                    query_in(&settings_path)?,
                )
                .await
            }),
            samples,
            form_choices::text_channels(visit),
            form_choices::categories_and_channels(visit),
            form_choices::roles(visit),
        );
        let answer = answer?;
        let mut config = defaults();
        let config_saved = answer.config.unwrap_or_default().into_iter();
        config.extend(config_saved.filter(|(_, value)| !value.is_null()));
        let alert = config
            .get("alertChannelId")
            .and_then(Value::as_str)
            .map(str::to_string);
        let channels = keeping(channels.unwrap_or_default(), &[&alert], "");
        let stats = answer.stats;
        let mut activation = activation(&config, &channels);
        settings_cards::settle(std::slice::from_mut(&mut activation), &config);
        Some(Self {
            activation,
            tiers: tiers(&config, stats.as_ref()),
            signals: signals(&config, stats.as_ref()),
            exemptions: exemptions(
                &config,
                places.as_deref().unwrap_or_default(),
                roles.as_deref().unwrap_or_default(),
            ),
            review: Review::of(
                samples.map(|answer| answer.samples).unwrap_or_default(),
                pending_only,
                stats.as_ref().map_or(0, |stats| stats.labels_needed),
                &config,
                &channels,
            ),
        })
    }
}

fn whole(config: &Config, name: &str) -> i64 {
    settings_cards::whole(config, name).unwrap_or_default()
}

fn activation(config: &Config, channels: &[form_choices::Choice]) -> Card {
    let mut alert = place(config, "alertChannelId", "asp_alert_channel", channels, "");
    if let Field::Choice { options, .. } = &mut alert
        && let Some(first) = options.first_mut()
    {
        first.label = text("asp_alert_channel_default");
    }
    let shadow_off = format!(
        "{}{}",
        text("asp_shadow_off_label"),
        text("asp_shadow_off_desc")
    );
    Card::new(
        text("asp_activation_title"),
        "asp_activation_desc",
        "power",
        vec![
            switch(config, "enabled", "asp_engine", "asp_engine_desc"),
            switch(config, "shadowMode", "asp_shadow_mode", ""),
            Row::Note {
                text: text("asp_shadow_on"),
                level: "hint",
                when: when("shadowMode", "on"),
            },
            Row::Note {
                text: shadow_off,
                level: "warning",
                when: when("shadowMode", ""),
            },
            fields(
                2,
                vec![
                    alert,
                    number(
                        config,
                        "timeoutMinutes",
                        "asp_timeout_minutes",
                        1,
                        40320,
                        "",
                    ),
                ],
            ),
        ],
    )
}

fn tiers(config: &Config, stats: Option<&Stats>) -> Tiers {
    let threshold = |name: &str| whole(config, name);
    let tier_of = |from: i64| match from {
        from if from >= threshold("banThreshold") => "ban",
        from if from >= threshold("timeoutThreshold") => "timeout",
        from if from >= threshold("deleteThreshold") => "delete",
        from if from >= threshold("logThreshold") => "log",
        _ => "none",
    };
    let scored = stats.filter(|stats| stats.total > 0);
    let bands = scored.map_or_else(Vec::new, |stats| {
        let most = stats
            .histogram
            .iter()
            .map(|band| band.count)
            .max()
            .unwrap_or(1)
            .max(1);
        stats
            .histogram
            .iter()
            .map(|band| ShownBand {
                from: band.from,
                count: band.count,
                height: format!(
                    "height: {:.1}px",
                    (band.count as f64 / most as f64 * 76.0).max(2.0)
                ),
                tooltip: text_with(
                    "asp_band_tooltip",
                    &[
                        ("count", &band.count.to_string()),
                        ("from", &band.from.to_string()),
                        ("to", &band.to.to_string()),
                    ],
                ),
                tier: tier_of(band.from),
            })
            .collect()
    });
    let counted = |tier: &str| {
        bands
            .iter()
            .filter(|band| band.tier == tier)
            .map(|band| band.count)
            .sum()
    };
    let projection = [
        ("log", "asp_proj_logged"),
        ("delete", "asp_proj_deleted"),
        ("timeout", "asp_proj_timed_out"),
        ("ban", "asp_proj_banned"),
    ]
    .into_iter()
    .map(|(tier, label)| Projected {
        tier,
        label: text(label),
        count: counted(tier),
    })
    .collect();
    Tiers {
        projection,
        total: scored.map_or_else(String::new, |stats| {
            text_with("asp_projection", &[("total", &stats.total.to_string())])
        }),
        bands,
        sliders: THRESHOLDS
            .into_iter()
            .map(|(name, tier, label)| Slider {
                name,
                tier,
                label: text(label),
                help: text(&format!("{label}_help")),
                value: threshold(name),
            })
            .collect(),
    }
}

fn signals(config: &Config, stats: Option<&Stats>) -> Card {
    let mut rows: Vec<Row> = SIGNALS
        .into_iter()
        .map(|(name, label, signal)| {
            let mut row = switch(config, name, label, &format!("{label}_help"));
            let used = stats.and_then(|stats| {
                stats
                    .signals
                    .iter()
                    .find(|used| !signal.is_empty() && used.kind == signal)
            });
            if let (Row::Switch { badge, .. }, Some(used)) = (&mut row, used) {
                *badge = text_with(
                    "asp_signal_usage",
                    &[
                        ("count", &used.count.to_string()),
                        ("weight", &format!("{:.2}", used.weight)),
                    ],
                );
            }
            row
        })
        .collect();
    let similarity = config.get("duplicateSimilarity").and_then(Value::as_f64);
    rows.push(fields(
        3,
        vec![
            number(config, "windowSeconds", "asp_window_seconds", 5, 300, ""),
            number(
                config,
                "crossChannelThreshold",
                "asp_cross_channel_threshold",
                2,
                20,
                "",
            ),
            Field::Decimal {
                name: "duplicateSimilarity",
                label: text("asp_duplicate_similarity"),
                value: similarity,
                min: 0.5,
                max: 1.0,
                step: 0.01,
                help: String::new(),
            },
        ],
    ));
    Card::new(text("asp_signals_title"), "asp_signals_desc", "radar", rows)
}

fn exemptions(
    config: &Config,
    places: &[form_choices::Choice],
    roles: &[form_choices::Choice],
) -> Card {
    let title = |label: &str, name: &str| {
        let ticked = settings_cards::listed(config, name).len();
        let label = text(label);
        if ticked > 0 {
            format!("{label} ({ticked})")
        } else {
            label
        }
    };
    let chips_of = |name: &'static str, label: &str, list: &[form_choices::Choice]| Row::Chips {
        name,
        labels: vec![settings_cards::Label {
            text: title(label, name),
            when: None,
        }],
        chips: chips(config, name, list),
        warning: None,
        when: None,
    };
    Card::new(
        text("asp_exemptions_title"),
        "asp_exemptions_desc",
        "lock",
        vec![
            chips_of("bypassRoleIds", "asp_exempt_roles", roles),
            chips_of("bypassChannelIds", "asp_exempt_channels", places),
            Row::Note {
                text: text("asp_exempt_channels_help"),
                level: "hint",
                when: None,
            },
        ],
    )
}
