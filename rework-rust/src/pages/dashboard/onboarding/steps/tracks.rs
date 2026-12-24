//! The first screen: what the bot guessed of the server, and what to set up. The steps
//! `kind` and `tracks` share it, so that switching between them keeps what is picked.
use runique::prelude::*;

use crate::{
    common::response::Failure,
    guild::{language, timezone},
    pages::dashboard::{
        layout::page_frame,
        onboarding::{
            ADDRESS, PATH,
            preview_text::example_pieces,
            screen_frame::Frame,
            track_list::{GROUPS, TRACKS, Track},
        },
        shared::{
            discord_text::Piece,
            member_visit::Visit,
            page_links::link_to,
            route_answers::read_answer,
            translated_texts::{Texts, text, text_with, texts},
        },
    },
    settings::SETTINGS,
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/tracks.html";
const USUAL_LANGUAGE: &str = "fr";
const USUAL_TIMEZONE: &str = "Europe/Paris";
/// What the bot is invited with to repair its rights.
const ADMINISTRATOR: &str = "8";
/// What the express setup lays out.
const EXPRESS: [&str; 3] = ["structure", "moderation", "greeting"];
/// The tracks whose example ends with a button.
const WITH_BUTTON: [&str; 2] = ["tickets", "animation"];

/// Languages and cities carry their own name.
const LANGUAGES: [(&str, &str); 2] = [("fr", "Français"), ("en", "English")];
const CASABLANCA: (&str, &str) = ("Africa/Casablanca", "Casablanca, Rabat");
const TIMEZONES: [(&str, &str); 5] = [
    ("Europe/Paris", "obp_tz_paris"),
    ("Europe/London", "obp_tz_london"),
    ("Indian/Reunion", "obp_tz_reunion"),
    ("America/Montreal", "obp_tz_montreal"),
    ("UTC", "obp_tz_utc"),
];
/// Where `CASABLANCA` goes among them.
const CASABLANCA_RANK: usize = 2;

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_creating",
    "obx_kd_existing_pitch",
    "obx_kd_new_pitch",
    "obx_kd_title",
    "obx_wc_check_status",
    "obx_wc_grant_admin",
    "obx_wc_restricted_desc",
    "obx_wc_restricted_title",
    "onb_start_choose",
    "onb_start_express_cta",
    "onb_start_express_footer",
    "onb_start_express_title",
    "onb_start_language",
    "onb_start_lead",
    "onb_start_server",
    "onb_start_takeover_hint",
    "onb_tracks_essentials",
    "onb_tracks_group_hint",
    "onb_tracks_title",
    "us_timezone",
];

/// What `steps/tracks.js` says.
const SAID: &[&str] = &[
    "obx_wc_perms_refresh_failed",
    "obx_wc_perms_refreshed",
    "onb_identity_save_failed",
    "onb_tracks_count",
    "onb_tracks_estimate",
    "onb_tracks_screens",
];

#[derive(Serialize)]
struct TracksScreen {
    address: String,
    frame: Frame,
    title: String,
    /// Empty without an id to invite the bot with.
    invite: String,
    kinds: Vec<Choice>,
    languages: Vec<Choice>,
    language: String,
    timezones: Vec<Timezone>,
    timezone: String,
    saved: Saved,
    express: Vec<TrackCard>,
    groups: Vec<TrackGroup>,
    said: Texts,
    text: Texts,
}

/// What the server has, empty when it couldn't be read: nothing is written then.
#[derive(Serialize)]
struct Saved {
    language: String,
    timezone: String,
}

/// An option of `segmented`.
#[derive(Serialize)]
struct Choice {
    value: &'static str,
    label: String,
}

/// An option of `searchable_select`.
#[derive(Serialize)]
struct Timezone {
    id: String,
    name: String,
}

#[derive(Serialize)]
struct TrackGroup {
    label: String,
    hint: String,
    tracks: Vec<TrackCard>,
}

#[derive(Serialize)]
struct TrackCard {
    key: &'static str,
    label: String,
    pitch: String,
    outcome: String,
    icon: &'static str,
    /// The name of its information button.
    about: String,
    example: Example,
}

/// The message the track brings to the server.
#[derive(Serialize)]
struct Example {
    channel: String,
    title: String,
    body: Vec<Piece>,
    buttons: Vec<String>,
}

#[derive(Deserialize)]
struct ServerLanguage {
    locale: String,
}

#[derive(Deserialize)]
struct ServerTimezone {
    timezone: String,
}

pub async fn part(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let (shell, language, timezone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<ServerLanguage>(language::read(visit.engine(), visit.member.clone())),
        read_answer::<ServerTimezone>(timezone::read(visit.engine(), visit.member.clone())),
    );
    let server = shell?.map_or_else(
        || text("obx_rc_your_server"),
        |(shell, _)| shell.server_name().to_owned(),
    );
    let saved = Saved {
        language: language.map(|read| read.locale).unwrap_or_default(),
        timezone: timezone.map(|read| read.timezone).unwrap_or_default(),
    };
    let or_usual = |saved: &str, usual: &str| match saved {
        "" => usual.to_owned(),
        _ => saved.to_owned(),
    };
    let timezone = or_usual(&saved.timezone, USUAL_TIMEZONE);
    let screen = TracksScreen {
        address: link_to(visit.guild_id(), ADDRESS),
        frame: Frame::shared_by(&["tracks", "kind"]),
        title: text_with("obx_wc_title", &[("server", &server)]),
        invite: invite_url(visit.guild_id()),
        kinds: vec![
            Choice {
                value: "new",
                label: text("obx_kd_new"),
            },
            Choice {
                value: "existing",
                label: text("obx_kd_existing"),
            },
        ],
        languages: LANGUAGES
            .into_iter()
            .map(|(value, label)| Choice {
                value,
                label: label.to_owned(),
            })
            .collect(),
        language: or_usual(&saved.language, USUAL_LANGUAGE),
        timezones: timezones(&timezone),
        timezone,
        saved,
        express: TRACKS
            .iter()
            .filter(|track| EXPRESS.contains(&track.key))
            .map(TrackCard::of)
            .collect(),
        groups: GROUPS.into_iter().map(TrackGroup::of).collect(),
        said: texts(SAID),
        text: texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

/// The usual ones, and the server's when it isn't among them.
fn timezones(current: &str) -> Vec<Timezone> {
    let mut offered: Vec<Timezone> = TIMEZONES
        .into_iter()
        .map(|(id, name)| Timezone {
            id: id.to_owned(),
            name: text(name),
        })
        .collect();
    let (id, name) = CASABLANCA;
    offered.insert(
        CASABLANCA_RANK,
        Timezone {
            id: id.to_owned(),
            name: name.to_owned(),
        },
    );
    if offered.iter().all(|timezone| timezone.id != current) {
        offered.push(Timezone {
            id: current.to_owned(),
            name: current.to_owned(),
        });
    }
    offered
}

fn invite_url(guild_id: &str) -> String {
    let client_id = SETTINGS.discord_client_id.as_str();
    if client_id.is_empty() {
        return String::new();
    }
    format!(
        "https://discord.com/oauth2/authorize?client_id={client_id}&permissions={ADMINISTRATOR}&scope=bot+applications.commands&guild_id={guild_id}&disable_guild_select=true"
    )
}

impl TrackGroup {
    fn of(group: &str) -> Self {
        Self {
            label: text(&format!("onb_track_group_{group}")),
            hint: text(&format!("onb_track_group_{group}_hint")),
            tracks: TRACKS
                .iter()
                .filter(|track| track.group == group)
                .map(TrackCard::of)
                .collect(),
        }
    }
}

impl TrackCard {
    fn of(track: &Track) -> Self {
        let key = track.key;
        let label = text(&format!("onb_track_{key}"));
        Self {
            key,
            pitch: text(&format!("onb_track_{key}_pitch")),
            outcome: text(&format!("onb_track_{key}_outcome")),
            icon: track.icon,
            about: text_with("onb_info_aria", &[("name", &label)]),
            example: Example::of(key),
            label,
        }
    }
}

impl Example {
    fn of(track: &str) -> Self {
        let said = |part: &str| text(&format!("onb_info_{track}_{part}"));
        Self {
            channel: said("channel"),
            title: said("title"),
            body: example_pieces(&said("body")),
            buttons: WITH_BUTTON
                .contains(&track)
                .then(|| said("button"))
                .into_iter()
                .collect(),
        }
    }
}
