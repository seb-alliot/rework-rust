//! `/dashboard/{guild_id}/security/anti-raid/{tab}`: what guards the server
//! against raids, as `AntiRaid.svelte`. Each tab saves its own settings; what
//! acts at once (Shield, the switches of emergency, the queues, Vision) is
//! written from its button (`actions.rs`, `vision_actions.rs`).
mod actions;
mod queues;
mod settings;
mod shield;
mod texts;
mod vision;
mod vision_actions;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

pub use self::actions::{
    create_shield_status, decide_invite, decide_report, provision_jail, publish_shield_panel,
    quarantine, set_shield_level, switch_emergency,
};
pub use self::vision_actions::{change_image, change_list, create_list, judge_image};

use self::{
    queues::{InviteRequests, Jailed, Jails, LineageAnswer, Queues, Reports},
    settings::Places,
    shield::{Emergency, Shield, Waiting},
    vision::{Blocks, Images, Panel, UPLOAD_BATCH},
};
use super::{
    answers::{blank, done},
    settings_cards::{self, Card, Config, read_sent, written},
};
use crate::common::{format::is_discord_id, response::Failure};
use crate::formulaires::security::{CardSettings, ShieldPanel};
use crate::guild::access::Own;
use crate::guild::raid_protection;
use crate::guild::raid_protection::invite_lineage;
use crate::guild::raid_protection::invite_requests;
use crate::guild::raid_protection::jail;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, keeping},
        htmx_forms::{is_from_htmx, refused, saved},
        measures::CountedTab,
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/anti_raid.html";
/// What is under the header of the page, which its tabs and its forms bring back.
const PARTS: &str = "pages/dashboard/security/_anti_raid.html";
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

#[derive(Clone, Default, Deserialize)]
pub struct Asked {
    /// `queues`: the member whose invites are traced.
    user: Option<String>,
    /// `vision`: the list opened, `server` for the server's catalog.
    list: Option<String>,
}

impl Asked {
    /// The same as a button of the page sends it back.
    fn sent(request: &Page) -> Self {
        let sent = |name: &str| {
            let sent = request.prisme.checked_data()?.get(name)?;
            Some(sent.clone()).filter(|value| !value.is_empty())
        };
        Self {
            user: sent("user"),
            list: sent("list"),
        }
        .checked()
    }

    /// Without what can't be a member or a list.
    fn checked(self) -> Self {
        let user = self.user.map(|user| user.trim().to_string());
        let may_be_id = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        Self {
            user: user.filter(|user| is_discord_id(user)),
            list: self.list.filter(|list| list.chars().all(may_be_id)),
        }
    }

    /// The address of `tab` with it.
    fn address(&self, guild_id: &str, tab: &str) -> String {
        let here = link_to(guild_id, &format!("{PATH}/{tab}"));
        match (&self.user, &self.list) {
            (Some(user), _) => format!("{here}?user={user}"),
            (_, Some(list)) => format!("{here}?list={list}"),
            _ => here,
        }
    }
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
    /// The page, where its buttons are sent, and the address of the tab.
    page: String,
    here: String,
    /// The same with what it was asked, where its settings are sent.
    address: String,
    guild_id: String,
    /// The part the buttons that act at once bring back.
    acting: &'static str,
    /// What the tab was asked, which its buttons send back.
    user: String,
    list: String,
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
    jail_button: String,
    simulator: String,
}

/// The settings, and the places their cards offer.
struct Saved {
    answer: Answer,
    /// The channels of the server.
    offered: Vec<Choice>,
    /// The same with those that are saved but gone from Discord, as the two below.
    channels: Vec<Choice>,
    voice_channels: Vec<Choice>,
    roles: Vec<Choice>,
}

impl Saved {
    /// `None` when the bot doesn't answer.
    async fn read(visit: &Visit) -> Option<Self> {
        let (answer, channels, voice_channels, roles) = tokio::join!(
            read_answer::<Answer>(raid_protection::settings::read(
                visit.engine(),
                Own(visit.member.clone())
            )),
            form_choices::text_channels(visit),
            form_choices::voice_channels(visit),
            form_choices::roles(visit),
        );
        let answer = answer?;
        let with_saved = |choices: Vec<Choice>, names: &[&str]| {
            let ids: Vec<Option<String>> = names
                .iter()
                .map(|name| Some(written(&answer.config, name)).filter(|id| !id.is_empty()))
                .collect();
            keeping(choices, &ids.iter().collect::<Vec<_>>(), "")
        };
        let offered = channels.unwrap_or_default();
        let channels = with_saved(
            offered.clone(),
            &[
                "antiRaidAlertChannelId",
                "accountAgeAlertChannelId",
                "captchaChannelId",
                "captchaLogChannelId",
                "scamFilterAlertChannelId",
                "reportsChannelId",
                "inviteAlertChannelId",
                "visionReviewChannelId",
                "jailChannelId",
            ],
        );
        let voice_channels = with_saved(
            voice_channels.unwrap_or_default(),
            &["captchaVoiceChannelId"],
        );
        let roles = with_saved(
            roles.unwrap_or_default(),
            &[
                "captchaUnverifiedRoleId",
                "captchaVerifiedRoleId",
                "jailRoleId",
            ],
        );
        Some(Self {
            answer,
            offered,
            channels,
            voice_channels,
            roles,
        })
    }

    /// The settings `tab` saves.
    fn cards(&self, tab: &str) -> Vec<Card> {
        let config = &self.answer.config;
        let places = Places {
            channels: &self.channels,
            voice_channels: &self.voice_channels,
            roles: &self.roles,
        };
        let mut cards = match tab {
            "captcha" => settings::captcha(config, &places),
            "scams" => settings::scams(config, &places),
            "vision" => settings::vision(config, &places),
            "jail" => vec![settings::jail(config, &places)],
            "invites" => settings::invites(config, &places),
            "queues" => Vec::new(),
            _ => settings::detection(config, &places),
        };
        settings_cards::settle(&mut cards, config);
        cards
    }
}

/// The tab the address names, the first one for a name it doesn't know.
fn tab_of(request: &Page) -> &'static str {
    let asked = request.get_path("tab").unwrap_or_default();
    TABS.iter()
        .map(|(tab, ..)| *tab)
        .find(|tab| *tab == asked)
        .unwrap_or("detection")
}

pub async fn anti_raid(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let tab = tab_of(&request);
    show(&engine, &visit, request, tab, asked.checked(), None).await
}

/// `POST` on a tab: its settings.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    raid_protection::settings::check_write(&engine.db, &visit.member).await?;
    let Query(asked) = asked.unwrap_or_default();
    let asked = asked.checked();
    let tab = tab_of(&request);
    let page = asked.address(visit.guild_id(), tab);
    if let Err(why) = write(&engine, &visit, &request, tab).await {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(done(&request, Some("ba_config_saved"), &page).await);
    }
    let parts = show(&engine, &visit, request, tab, asked, None).await?;
    Ok(saved(parts))
}

async fn write(engine: &AEngine, visit: &Visit, request: &Page, tab: &str) -> Result<(), Failure> {
    let Some(settings) = Saved::read(visit).await else {
        let why = text("arx_config_unavailable");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let sent = read_sent(request, &settings.cards(tab), Vec::new()).await?;
    raid_protection::settings::change(engine, &visit.member, sent).await?;
    Ok(())
}

/// The page, or its parts for htmx. `touched`: how many members the quarantine
/// just simulated would touch.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: &'static str,
    asked: Asked,
    touched: Option<usize>,
) -> Result<Response, Failure> {
    let address = asked.address(visit.guild_id(), tab);
    let user = asked.user.unwrap_or_default();
    let list = asked.list;
    let images_path = list
        .as_ref()
        .map(|list| format!("/raid-protection/vision/images?list={list}"));
    let is_vision = tab == "vision";
    let (shell, zone, settings, reports, requests, jails) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        Saved::read(visit),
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
        form_choices::members(visit, &ids).await
    };
    let jailed_count = jails.len();
    let queues = Queues::of(
        reports.map(|answer| answer.reports).unwrap_or_default(),
        requests.map(|answer| answer.requests).unwrap_or_default(),
        user.clone(),
        lineage,
        touched,
        settings
            .as_ref()
            .map_or(&[][..], |settings| settings.offered.as_slice()),
    );
    let waiting = queues.waiting();

    let content = settings.map(|settings| {
        let cards = settings.cards(tab);
        let config = &settings.answer.config;
        let is_detection = tab == "detection";
        let stats = settings.answer.report_stats.as_ref();
        let waiting = Waiting {
            reports: stats.map_or(0, |stats| stats.pending),
            invites: settings.answer.pending_invites,
            scam_images: settings.answer.scam_image_count,
        };
        let jailed = if tab == "jail" {
            let jails = jails.into_iter().map(|jail| {
                let name = names.get(&jail.user_id).map_or_else(
                    || jail.user_id.clone(),
                    |member| member.display_name.clone(),
                );
                Jailed::of(jail, name, &zone)
            });
            jails.collect()
        } else {
            Vec::new()
        };
        Content {
            may_manage,
            cards,
            shield: is_detection.then(|| Shield::of(config, &settings.channels)),
            emergency: is_detection.then(|| Emergency::of(config, waiting)),
            queues: (tab == "queues").then_some(queues),
            vision_failed: is_vision && overview.is_none(),
            vision: overview.map(|overview| {
                let opened = list.clone().map(|list| (list, images));
                Panel::of(overview, blocks, opened, &here, &settings.offered)
            }),
            upload_batch: UPLOAD_BATCH,
            jailed,
            jail_button: text(if written(config, "jailRoleId").is_empty() {
                "arx_jail_create"
            } else {
                "arx_jail_repair"
            }),
            simulator: format!("{}?rule=scam", link_to(id, "/security/filters/simulator")),
        }
    });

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
        page: link_to(id, PATH),
        here,
        address,
        guild_id: id.to_string(),
        acting: match tab {
            "detection" => "#raid-now",
            "vision" => "#raid-vision",
            _ => "#anti-raid",
        },
        user,
        list: list.unwrap_or_default(),
        content,
        text: texts(texts::TEXTS),
    };
    let cards_form = blank::<CardSettings>(&request, CardSettings::NAME);
    let shield_form = blank::<ShieldPanel>(&request, ShieldPanel::NAME);
    request.context.insert("cards_form", &cards_form);
    request.context.insert("shield_form", &shield_form);
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "raid", &page))
}
