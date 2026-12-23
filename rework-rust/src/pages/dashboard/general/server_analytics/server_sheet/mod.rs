//! `/dashboard/{guild_id}/analytics/servers/{server_id}/{tab}`: the sheet of a
//! server, this one or another, as `ServerDetailsModal.svelte`. It has an address
//! of its own in place of a window over the page; the servers and the tags lead to
//! it.
mod answer;
mod members;
mod moderation;
mod overview;
mod texts;

use chrono_tz::Tz;
use runique::{axum::extract::rejection::PathRejection, prelude::*};

use self::{
    answer::{Answer, Asset, Holder, Insights},
    members::MembersTab,
    moderation::ModerationTab,
    overview::OverviewTab,
};
use super::{
    PATH,
    chart_card::{SERIES, day_and_month, written_number},
    sheet_parts::{Badge, CardFact, Picture},
};
use crate::{
    common::{format::is_discord_id, response::Failure},
    pages::dashboard::{
        layout::page_frame,
        shared::{
            charts::{Chart, Kind, Plot, Series},
            initial_avatars::{DISCORD_IMAGES, color_of, initial_of},
            local_dates::{LocalDate, Written},
            measures::PageTab,
            member_visit::Visit,
            page_links::link_to,
            shown_members::{MemberFiles, ShownMember},
            translated_texts::{Texts, number, text, text_with, texts},
        },
    },
};

const TEMPLATE: &str = "pages/dashboard/general/server_sheet.html";
const TAGS_AUTOMOD: &str = "/security/filters/tags";
const TAGS_MODULE: &str = "raid_protection";
const OVERVIEW: &str = "overview";
const MEMBERS: &str = "members";
const MODERATION: &str = "moderation";
const ASSETS: &str = "assets";
const TABS: [(&str, &str); 4] = [
    (OVERVIEW, "svd_tab_overview"),
    (MEMBERS, "svd_tab_members"),
    (MODERATION, "svdx_tab_moderation"),
    (ASSETS, "fiche_tab_assets"),
];
/// The members pictured beside the server.
const PICTURES: usize = 3;

#[derive(Deserialize)]
pub struct InPath {
    server_id: String,
    tab: Option<String>,
}

/// What `pages/dashboard/general/server_sheet.html` shows.
#[derive(Serialize)]
struct ServerPage {
    name: String,
    /// `None` when the bot didn't answer, or nobody here is linked to that server.
    sheet: Option<Sheet>,
    /// Why there is no sheet.
    refusal: Option<String>,
    text: Texts,
}

#[derive(Serialize)]
struct Sheet {
    rail: Rail,
    tabs: Vec<PageTab>,
    tab: &'static str,
    /// To allow its tag or to block it, for who may.
    rules: Option<Rules>,
    invite: Option<String>,
    overview: Option<OverviewTab>,
    members: Option<MembersTab>,
    moderation: Option<ModerationTab>,
    /// Why the tab has nothing.
    refusal: Option<String>,
    assets: Option<AssetsTab>,
}

/// As `components/data/identity_card.html` takes it.
#[derive(Serialize)]
struct Rail {
    subtitle: String,
    banner_url: String,
    pictures: Vec<Picture>,
    tag: Option<Tag>,
    badge: Badge,
    facts: Vec<CardFact>,
}

#[derive(Serialize)]
struct Tag {
    text: String,
    badge_url: String,
}

#[derive(Serialize)]
struct Rules {
    allow: String,
    block: String,
    all: String,
}

#[derive(Serialize)]
struct AssetsTab {
    emojis_title: String,
    emojis: Vec<ShownAsset>,
    stickers_title: String,
    stickers: Vec<ShownAsset>,
}

#[derive(Serialize)]
struct ShownAsset {
    name: String,
    image_url: String,
    uses: String,
}

/// A member who wears the tag of the server.
#[derive(Serialize)]
struct Wearer {
    member: ShownMember,
    account: String,
    /// When they took it.
    since: Option<LocalDate>,
    tag: Tag,
}

/// What each tab is made from.
struct Opened<'a> {
    visit: &'a Visit,
    files: &'a MemberFiles<'a>,
    zone: &'a Tz,
    answer: &'a Answer,
    id: &'a str,
    name: &'a str,
    /// `/dashboard/{guild_id}/analytics/servers/{server_id}`
    here: &'a str,
    sees_tags_automod: bool,
}

pub async fn server_sheet(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (id, wanted) = match in_path {
        Ok(Path(InPath { server_id, tab })) if is_discord_id(&server_id) => (server_id, tab),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let path = format!("/analytics/servers/{id}");
    let (shell, zone, answer) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
        visit.ask_bot_to_work_or_say::<Answer>(&path),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let name = answer
        .as_ref()
        .ok()
        .and_then(|answer| answer.server.name.clone())
        .unwrap_or_else(|| text_with("anx_tags_private_server", &[("id", &id)]));
    let here = link_to(visit.guild_id(), &path);
    let sheet = match &answer {
        Err(_) => None,
        Ok(answer) => {
            let files = MemberFiles::of(&visit, &state);
            let opened = Opened {
                visit: &visit,
                files: &files,
                zone: &zone,
                answer,
                id: &id,
                name: &name,
                here: &here,
                sees_tags_automod: visit.member.access.can_manage_settings()
                    || state.may_view(TAGS_MODULE),
            };
            Some(opened.sheet(wanted.as_deref()).await)
        }
    };
    let page = ServerPage {
        name,
        sheet,
        refusal: answer.err(),
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "page", &page).await)
}

impl Opened<'_> {
    fn at(&self, tab: &str) -> String {
        format!("{}/{tab}", self.here)
    }

    fn page(&self, path: &str) -> String {
        link_to(self.visit.guild_id(), path)
    }

    async fn insights(&self) -> Result<Insights, String> {
        let path = format!("/analytics/servers/{}/insights", self.id);
        self.visit.ask_bot_to_work_or_say(&path).await
    }

    async fn sheet(&self, wanted: Option<&str>) -> Sheet {
        let server = &self.answer.server;
        // Nothing to moderate about the members' own server.
        let shown = TABS
            .iter()
            .filter(|(id, _)| *id != MODERATION || !server.is_own_guild);
        let tab = shown
            .clone()
            .map(|(id, _)| *id)
            .find(|id| wanted == Some(*id))
            .unwrap_or(OVERVIEW);
        let mut sheet = Sheet {
            rail: self.rail(),
            tabs: shown
                .map(|(id, name)| PageTab {
                    label: text(name),
                    icon: "",
                    href: self.at(id),
                    active: *id == tab,
                })
                .collect(),
            tab,
            rules: (self.sees_tags_automod && !server.is_own_guild).then(|| self.rules()),
            invite: self
                .answer
                .profile
                .as_ref()
                .and_then(|profile| profile.default_invite.as_ref())
                .map(|invite| invite.url.clone()),
            overview: None,
            members: None,
            moderation: None,
            refusal: None,
            assets: None,
        };
        match tab {
            MEMBERS => {
                let insights = self.insights().await;
                sheet.members = Some(MembersTab::of(self, insights.as_ref().ok()));
            }
            MODERATION => match self.insights().await {
                Ok(insights) => {
                    sheet.moderation = Some(ModerationTab::of(self, &insights.moderation));
                }
                Err(refusal) => sheet.refusal = Some(refusal),
            },
            ASSETS => sheet.assets = Some(self.assets()),
            _ => sheet.overview = Some(OverviewTab::of(self)),
        }
        sheet
    }

    /// The assistant of the tags' automod, aimed at this server.
    fn rules(&self) -> Rules {
        let new_rule = |template: &str| {
            let id = self.id;
            self.page(&format!(
                "{TAGS_AUTOMOD}?rule=new&template={template}&server={id}"
            ))
        };
        Rules {
            allow: new_rule("friends"),
            block: new_rule("soft"),
            all: self.page(TAGS_AUTOMOD),
        }
    }

    fn rail(&self) -> Rail {
        let (server, holders) = (&self.answer.server, &self.answer.tag_holders);
        let counted = |name: &str, count: Option<i64>| {
            let count = count.filter(|count| *count > 0)?;
            Some(text_with(name, &[("count", &number(count))]))
        };
        let (kind, tone) = if server.is_own_guild {
            ("svd_badge_own", "primary")
        } else if server.bot_present {
            ("svd_badge_bot_present", "success")
        } else {
            ("svd_badge_external", "neutral")
        };
        let own_picture = Picture {
            src: discord_image(server.icon_url.as_deref()),
            alt: self.name.to_string(),
            href: None,
            initial: initial_of(self.name),
            color: color_of(self.id),
        };
        let wearers = holders.members.iter().take(PICTURES).map(|holder| {
            let avatar_url = holder.avatar_url.as_deref();
            Picture::of(self.files, &holder.user_id, &holder.name, avatar_url)
        });
        Rail {
            subtitle: [
                counted("svd_members_count", server.member_count),
                counted("svd_online_count", server.online_count),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
            banner_url: discord_image(server.banner_url.as_deref()).unwrap_or_default(),
            pictures: std::iter::once(own_picture).chain(wearers).collect(),
            tag: server
                .tag
                .as_deref()
                .filter(|tag| !tag.is_empty())
                .map(|tag| Tag::of(tag, server.badge_url.as_deref())),
            badge: Badge {
                label: text(kind),
                tone,
                icon: "",
            },
            facts: vec![
                CardFact::new("svd_kpi_holders", number(holders.count))
                    .leading_to(self.at(MEMBERS)),
                CardFact::new("chd_meta_id", self.id.to_string()),
            ],
        }
    }

    fn assets(&self) -> AssetsTab {
        let assets = &self.answer.assets;
        let counted =
            |name: &str, all: &[Asset]| text_with(name, &[("count", &all.len().to_string())]);
        let shown = |all: &[Asset], name: fn(&Asset) -> String| {
            all.iter()
                .map(|asset| ShownAsset {
                    name: name(asset),
                    image_url: discord_image(Some(&asset.image_url)).unwrap_or_default(),
                    uses: text_with("svd_assets_uses", &[("count", &written_number(asset.uses))]),
                })
                .collect()
        };
        AssetsTab {
            emojis_title: counted("svd_assets_emojis", &assets.emojis),
            emojis: shown(&assets.emojis, emoji_name),
            stickers_title: counted("svd_assets_stickers", &assets.stickers),
            stickers: shown(&assets.stickers, sticker_name),
        }
    }
}

impl Tag {
    fn of(tag: &str, badge_url: Option<&str>) -> Self {
        Self {
            text: tag.to_string(),
            badge_url: discord_image(badge_url).unwrap_or_default(),
        }
    }
}

impl Wearer {
    fn of(opened: &Opened<'_>, holder: &Holder) -> Self {
        let account = holder.username.as_deref();
        Self {
            member: opened.files.show(
                &holder.user_id,
                Some(&holder.name),
                holder.avatar_url.as_deref(),
            ),
            account: account
                .filter(|account| !account.is_empty())
                .map(|account| format!("@{account}"))
                .unwrap_or_default(),
            since: holder
                .updated_at
                .as_ref()
                .map(|date| LocalDate::of(date, Written::ShortDay, opened.zone)),
            tag: Tag::of(&holder.tag, holder.badge_url.as_deref()),
        }
    }
}

fn emoji_name(emoji: &Asset) -> String {
    format!(":{}:", emoji.name.as_deref().unwrap_or("emoji"))
}

fn sticker_name(sticker: &Asset) -> String {
    let name = sticker.name.clone();
    name.unwrap_or_else(|| "Sticker".to_string())
}

/// The page's policy refuses the images of anyone else.
fn discord_image(url: Option<&str>) -> Option<String> {
    url.filter(|url| url.starts_with(DISCORD_IMAGES))
        .map(str::to_string)
}

/// A bar a day. `label`: what is counted.
fn day_bars(label: &str, days: impl Iterator<Item = (String, f64)>) -> Chart {
    let (names, values): (Vec<String>, Vec<Option<f64>>) = days
        .map(|(date, count)| (day_and_month(&date), Some(count)))
        .unzip();
    Plot {
        color: SERIES[0],
        names,
        series: vec![Series {
            label: text(label),
            kind: Kind::Main,
            values,
        }],
        range: None,
        has_bars: true,
        written: &written_number,
    }
    .draw()
}
