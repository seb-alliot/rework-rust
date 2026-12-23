//! `/dashboard/{guild_id}/security/anti-raid/{tab}`: what guards the server
//! against raids, as `AntiRaid.svelte`. Each tab saves its own settings; what
//! acts at once (Shield, the switches of emergency, the queues, Vision) is
//! written from its button.
mod queues;
mod settings;
mod shield;
mod texts;
mod vision;

use runique::prelude::serde_json::json;
use runique::{axum::extract::rejection::PathRejection, prelude::*};

use self::{
    queues::{InviteRequests, Jailed, Jails, LineageAnswer, Queues, Reports},
    settings::Places,
    shield::{Emergency, Shield, Waiting},
    vision::{Blocks, Images, Panel, UPLOAD_BATCH},
};
use super::settings_cards::{self, Card, Config};
use crate::common::{format::is_discord_id, response::Failure};
use crate::guild::access::Own;
use crate::guild::raid_protection;
use crate::guild::raid_protection::invite_lineage;
use crate::guild::raid_protection::invite_requests;
use crate::guild::raid_protection::jail;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, keeping},
        measures::CountedTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/anti_raid.html";
const PATH: &str = "/security/anti-raid";
const MODULE: &str = "raid_protection";

/// The first is at the address of the page itself.
const TABS: [(&str, &str, &str); 7] = [
    ("detection", "arx_tab_detection", "shield-alert"),
    ("captcha", "arx_tab_captcha", "user-check"),
    ("scams", "arx_tab_scams", "fish"),
    ("vision", "sec_tab_antiraid_vision", "image-off"),
    ("jail", "sec_tab_antiraid_jail", "lock"),
    ("invites", "arx_tab_invites", "link"),
    ("queues", "arx_tab_queues", "inbox"),
];

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// `queues`: the member whose invites are traced.
    user: Option<String>,
    /// `vision`: the list opened, `server` for the server's catalog.
    list: Option<String>,
}

/// `/raid-protection`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    config: Config,
    report_stats: Option<ReportStats>,
    #[serde(default)]
    pending_invites: i64,
    #[serde(default)]
    scam_image_count: i64,
}

#[derive(Deserialize)]
struct ReportStats {
    pending: i64,
}

/// What `pages/dashboard/security/anti_raid.html` shows.
#[derive(Serialize)]
struct AntiRaidPage {
    is_off: bool,
    modules: String,
    tabs: Vec<CountedTab>,
    tab: &'static str,
    /// The address of the tab, without its query.
    here: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    may_manage: bool,
    /// The settings of the tab, saved together.
    cards: Vec<Card>,
    shield: Option<Shield>,
    emergency: Option<Emergency>,
    queues: Option<Queues>,
    vision: Option<Panel>,
    vision_failed: bool,
    upload_batch: usize,
    /// `jail`: those in it, and what the button of the jail does.
    jailed: Vec<Jailed>,
    jail_body: String,
    jail_button: String,
    jail_says: String,
    simulator: String,
}

pub async fn anti_raid(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Result<Response, Failure> {
    let asked_tab = in_path
        .ok()
        .and_then(|Path(InPath { tab })| tab)
        .unwrap_or_default();
    let tab = TABS
        .iter()
        .map(|(tab, ..)| *tab)
        .find(|tab| *tab == asked_tab)
        .unwrap_or("detection");
    let user = asked
        .user
        .map(|user| user.trim().to_string())
        .filter(|user| is_discord_id(user))
        .unwrap_or_default();
    let list = asked.list.filter(|list| {
        list == "server"
            || list
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    });
    let images_path = list
        .as_ref()
        .map(|list| format!("/raid-protection/vision/images?list={list}"));
    let is_vision = tab == "vision";
    let (shell, zone, answer, places, voice_channels, roles, reports, requests, jails) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
        read_answer::<Answer>(raid_protection::settings::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        form_choices::text_channels(&visit),
        form_choices::voice_channels(&visit),
        form_choices::roles(&visit),
        read_answer::<Reports>(async {
            raid_protection::reports::read(
                visit.engine(),
                Own(visit.member.clone()),
                query_in("/raid-protection/reports?status=PENDING")?,
            )
            .await
        }),
        read_answer::<InviteRequests>(invite_requests::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        read_answer::<Jails>(jail::read_members(
            visit.engine(),
            Own(visit.member.clone())
        )),
    );
    let (lineage, overview, blocks, images) = tokio::join!(
        async {
            if tab == "queues" && !user.is_empty() {
                read_answer::<LineageAnswer>(async {
                    invite_lineage::read(
                        visit.engine(),
                        Own(visit.member.clone()),
                        path_with("user_id", &user)?,
                    )
                    .await
                })
                .await
            } else {
                None
            }
        },
        async {
            if is_vision {
                read_answer::<vision::Overview>(raid_protection::vision::read(
                    visit.engine(),
                    Own(visit.member.clone()),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if is_vision {
                read_answer::<Blocks>(async {
                    raid_protection::vision::read_blocks(
                        visit.engine(),
                        Own(visit.member.clone()),
                        query_in("/raid-protection/vision/blocks")?,
                    )
                    .await
                })
                .await
            } else {
                None
            }
        },
        async {
            match (&images_path, is_vision) {
                (Some(path), true) => {
                    read_answer::<Images>(async {
                        raid_protection::vision::read_images(
                            visit.engine(),
                            Own(visit.member.clone()),
                            query_in(path)?,
                        )
                        .await
                    })
                    .await
                }
                _ => None,
            }
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let here = link_to(id, &format!("{PATH}/{tab}"));
    let may_manage = visit.member.access.can_manage_settings();

    let jails = jails.map(|jails| jails.jails).unwrap_or_default();
    let names = {
        let ids: Vec<&str> = jails.iter().map(|jail| jail.user_id.as_str()).collect();
        form_choices::members(&visit, &ids).await
    };
    let jailed_count = jails.len();
    let queues = Queues::of(
        reports.map(|answer| answer.reports).unwrap_or_default(),
        requests.map(|answer| answer.requests).unwrap_or_default(),
        user,
        lineage,
        places.as_deref().unwrap_or_default(),
    );
    let waiting = queues.waiting();

    let content = answer.map(|answer| {
        let config = answer.config;
        let saved = |name: &str| {
            config
                .get(name)
                .and_then(|value| value.as_str())
                .map(str::to_string)
        };
        let channel_ids: Vec<Option<String>> = [
            "antiRaidAlertChannelId",
            "accountAgeAlertChannelId",
            "captchaChannelId",
            "captchaLogChannelId",
            "scamFilterAlertChannelId",
            "reportsChannelId",
            "inviteAlertChannelId",
            "visionReviewChannelId",
            "jailChannelId",
        ]
        .into_iter()
        .map(saved)
        .collect();
        let role_ids: Vec<Option<String>> = [
            "captchaUnverifiedRoleId",
            "captchaVerifiedRoleId",
            "jailRoleId",
        ]
        .into_iter()
        .map(saved)
        .collect();
        let channels = keeping(
            places.clone().unwrap_or_default(),
            &channel_ids.iter().collect::<Vec<_>>(),
            "",
        );
        let voice = keeping(
            voice_channels.clone().unwrap_or_default(),
            &[&saved("captchaVoiceChannelId")],
            "",
        );
        let roles = keeping(
            roles.clone().unwrap_or_default(),
            &role_ids.iter().collect::<Vec<_>>(),
            "",
        );
        let places = Places {
            channels: &channels,
            voice_channels: &voice,
            roles: &roles,
        };
        let has_jail_role = config
            .get("jailRoleId")
            .and_then(|value| value.as_str())
            .is_some_and(|role| !role.is_empty());
        let has_jail_channel = config
            .get("jailChannelId")
            .and_then(|value| value.as_str())
            .is_some_and(|channel| !channel.is_empty());
        let mut cards = match tab {
            "captcha" => settings::captcha(&config, &places),
            "scams" => settings::scams(&config, &places),
            "vision" => settings::vision(&config, &places),
            "jail" => vec![settings::jail(&config, &places)],
            "invites" => settings::invites(&config, &places),
            "queues" => Vec::new(),
            _ => settings::detection(&config, &places),
        };
        settings_cards::settle(&mut cards, &config);
        let is_detection = tab == "detection";
        Content {
            may_manage,
            cards,
            shield: is_detection.then(|| Shield::of(&config, &channels)),
            emergency: is_detection.then(|| {
                Emergency::of(
                    &config,
                    Waiting {
                        reports: answer.report_stats.map_or(0, |stats| stats.pending),
                        invites: answer.pending_invites,
                        scam_images: answer.scam_image_count,
                    },
                )
            }),
            queues: None,
            vision_failed: is_vision && overview.is_none(),
            vision: None,
            upload_batch: UPLOAD_BATCH,
            jailed: Vec::new(),
            jail_body: json!({ "createChannel": !has_jail_channel }).to_string(),
            jail_button: text(if has_jail_role {
                "arx_jail_repair"
            } else {
                "arx_jail_create"
            }),
            jail_says: text_with("ar_jail_role_ready", &[("count", "{channelsUpdated}")]),
            simulator: format!("{}?rule=scam", link_to(id, "/security/filters/simulator")),
        }
    });
    let mut content = content.map(|mut content| {
        if tab == "jail" {
            content.jailed = jails
                .into_iter()
                .map(|jail| {
                    let name = names.get(&jail.user_id).map_or_else(
                        || jail.user_id.clone(),
                        |member| member.display_name.clone(),
                    );
                    Jailed::of(jail, name, &zone)
                })
                .collect();
        }
        content
    });
    if let Some(content) = content.as_mut() {
        if tab == "queues" {
            content.queues = Some(queues);
        }
        if let Some(overview) = overview {
            content.vision = Some(Panel::of(
                overview,
                blocks,
                list.map(|list| (list, images)),
                &here,
                places.as_deref().unwrap_or_default(),
            ));
        }
    }

    let page = AntiRaidPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: TABS
            .iter()
            .map(|&(name, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: link_to(id, &format!("{PATH}/{name}")),
                active: name == tab,
                count: match name {
                    "jail" if jailed_count > 0 => Some(jailed_count.to_string()),
                    "queues" if waiting > 0 => Some(if waiting > 99 {
                        "99+".to_string()
                    } else {
                        waiting.to_string()
                    }),
                    _ => None,
                },
            })
            .collect(),
        tab,
        here,
        content,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "raid", &page).await)
}
