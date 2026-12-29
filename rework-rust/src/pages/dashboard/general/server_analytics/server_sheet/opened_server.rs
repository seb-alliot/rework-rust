//! The server opened: the page and its side.
use runique::chrono_tz::Tz;
use runique::prelude::{serde_json::json, *};

use super::{
    ASSETS, MEMBERS, MODERATION, OVERVIEW, PICTURES, TAGS_AUTOMOD,
    assets::{AssetsTab, discord_image},
};
use crate::{
    answer::{Answer, Insights},
    members::MembersTab,
    moderation::ModerationTab,
    overview::OverviewTab,
};
use dashboard_frame::{
    people::{
        identity_card::{Badge, CardFact, Picture},
        shown_members::MemberFiles,
    },
    visit::member_visit::Visit,
};
use guild_analytics::tagged_servers::insights;
use tools::{
    answers::route_answers::{path_of, read_long_answer_or_say},
    figures::measures::PageTab,
    page::page_links::link_to,
    people::initial_avatars::{color_of, initial_of},
    writing::translated_texts::{number, text, text_with},
};

const TABS: [(&str, &str); 4] = [
    (OVERVIEW, "svd_tab_overview"),
    (MEMBERS, "svd_tab_members"),
    (MODERATION, "svdx_tab_moderation"),
    (ASSETS, "fiche_tab_assets"),
];

#[derive(Serialize)]
pub(super) struct Sheet {
    rail: Rail,
    tabs: Vec<PageTab>,
    tab: &'static str,
    /// To allow its tag or to block it, for who may.
    rules: Option<Rules>,
    invite: Option<String>,
    overview: Option<OverviewTab>,
    pub(super) members: Option<MembersTab>,
    moderation: Option<ModerationTab>,
    /// Why the tab has nothing.
    refusal: Option<String>,
    pub(super) assets: Option<AssetsTab>,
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
pub(super) struct Tag {
    text: String,
    pub(super) badge_url: String,
}

#[derive(Serialize)]
struct Rules {
    allow: String,
    block: String,
    all: String,
}

/// What each tab is made from.
pub(super) struct Opened<'a> {
    pub(super) visit: &'a Visit,
    pub(super) files: &'a MemberFiles<'a>,
    pub(super) zone: &'a Tz,
    pub(super) answer: &'a Answer,
    pub(super) id: &'a str,
    pub(super) name: &'a str,
    /// `/dashboard/{guild_id}/analytics/servers/{server_id}`
    pub(super) here: &'a str,
    pub(super) sees_tags_automod: bool,
}

impl Opened<'_> {
    pub(super) fn at(&self, tab: &str) -> String {
        format!("{}/{tab}", self.here)
    }

    pub(super) fn page(&self, path: &str) -> String {
        link_to(self.visit.guild_id(), path)
    }

    async fn insights(&self) -> Result<Insights, String> {
        read_long_answer_or_say::<Insights>(async {
            insights::read(
                self.visit.engine(),
                self.visit.member.clone(),
                path_of(json!([self.visit.guild_id(), self.id]))?,
            )
            .await
        })
        .await
    }

    pub(super) async fn sheet(&self, wanted: Option<&str>) -> Sheet {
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
}

impl Tag {
    pub(super) fn of(tag: &str, badge_url: Option<&str>) -> Self {
        Self {
            text: tag.to_string(),
            badge_url: discord_image(badge_url).unwrap_or_default(),
        }
    }
}
