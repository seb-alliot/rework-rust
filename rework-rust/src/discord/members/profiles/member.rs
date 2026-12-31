//! `/profile`: what a server knows of a member, on a card or in words
//! (`apps/bot/src/commands/profile/profile.ts`).
use runique::{chrono::Datelike, prelude::*, translation::Lang};
use twilight_model::user::User;

use super::{is_in_staff, refuse_outside_servers};
use base_bot::told::leveling::{DrawnStanding, ProfileCard, profile_card_picture};
use base_database::{data_server::data_server, db::now};
use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{
            Message,
            components::{Accessory, Button, Component, Text},
        },
    },
    server_content::{emojis::Emojis, server},
};
use base_scheduling::written_dates::long_day;
use base_settings::SETTINGS;
use base_writing::{
    format::{created_at_of_id, grouped_number},
    sent_values::{Filled, date_in, shortened},
};
use discord_leveling::{Standing, drawn_curve};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        account_picture::AccountPicture,
        panels::{PRIMARY, WARNING},
    },
    sending::calls::CommandCall,
};
use entities_measures::member_invite as invite;
use entities_servers::member_profile as profile;
use guild_core::user::public_profile::{
    Played, last_events, last_invite,
    roles::{NamedRole, roles_of},
};
use guild_members::member_file::case::boosts::{self, Boosts};
use guild_progression::levels::LevelSettings;

const CARD: &str = "profile.png";
/// The roles the card may show.
const ROLES_ON_CARD: usize = 10;
const EVENTS_LISTED: u64 = 5;
/// The longest list of roles, or of events.
const LONGEST_LIST: usize = 900;

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse_outside_servers(call, "x1_profile_guild_only").await;
    };
    call.answer_later().await?;

    let target = call.member("membre");
    let user = target.map_or(&call.user, |target| target.user);
    let user_id = user.id.to_string();
    let db = &call.engine.db;
    let data_id = data_server(db, guild_id).await;
    let kept = search!(profile::Entity => GuildId eq data_id.as_str(), UserId eq user_id.as_str())
        .first(db)
        .await?;
    let sheet = Sheet {
        call,
        guild_id,
        user,
        user_id: &user_id,
        kept: kept.as_ref(),
        emojis: Emojis::of_discord().await,
    };
    let is_private = kept.as_ref().is_some_and(|kept| kept.is_profile_private);
    if is_private && user_id != call.user_id && !is_in_staff(db, guild_id, &call.user_id).await? {
        return call.edit_answer(&sheet.closed()).await;
    }

    let (member, server) =
        tokio::join!(server::member(guild_id, &user_id), server::server(guild_id),);
    let member = member.ok();
    let member = member.as_deref().and_then(Option::as_ref);
    let boosting_since = member.and_then(|member| member.premium_since.as_deref());
    let boosting_since = boosting_since.and_then(date_in);
    let roles = match server.as_deref() {
        Ok(Some(server)) => roles_of(server, sheet.kept_roles()),
        _ => Vec::new(),
    };
    let message = if call.text("style") == Some("detail") {
        sheet.in_words(&roles, boosting_since).await?
    } else {
        sheet.on_card(&roles, boosting_since).await?
    };
    call.edit_answer(&message).await
}

struct Sheet<'a> {
    call: &'a CommandCall,
    guild_id: &'a str,
    user: &'a User,
    user_id: &'a str,
    /// `None` for who the bot never saw on the server.
    kept: Option<&'a profile::Model>,
    emojis: Emojis,
}

impl<'a> Sheet<'a> {
    fn lang(&self) -> Lang {
        self.call.lang
    }

    fn said(&self, name: &str) -> String {
        said(self.lang(), &format!("x1_profile_{name}"))
    }

    fn said_with(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.lang(), &format!("x1_profile_{name}"), values)
    }

    /// What the server kept, when there is some.
    fn text_of(
        &self,
        read: impl FnOnce(&'a profile::Model) -> &'a Option<String>,
    ) -> Option<&'a str> {
        self.kept.and_then(|kept| read(kept).filled())
    }

    fn name(&self) -> &'a str {
        self.text_of(|kept| &kept.display_name)
            .or_else(|| self.text_of(|kept| &kept.global_name))
            .or_else(|| self.text_of(|kept| &kept.username))
            .or(self.user.global_name.as_deref())
            .unwrap_or(&self.user.name)
    }

    fn account_name(&self) -> &'a str {
        self.text_of(|kept| &kept.username)
            .unwrap_or(&self.user.name)
    }

    fn picture(&self) -> String {
        let kept = self.text_of(|kept| &kept.avatar_url);
        kept.map_or_else(|| self.user.picture(), str::to_owned)
    }

    /// Their identifiers.
    fn kept_roles(&self) -> &'a [String] {
        let roles = self.kept.and_then(|kept| kept.roles_snapshot.as_deref());
        roles.unwrap_or_default()
    }

    fn message_count(&self) -> i32 {
        self.kept.map_or(0, |kept| kept.message_count)
    }

    fn voice_time(&self) -> String {
        in_voice(self.kept.map_or(0, |kept| kept.voice_time_seconds))
    }

    fn joined_at(&self) -> String {
        self.day(self.kept.and_then(|kept| kept.guild_joined_at))
    }

    /// `05 décembre 2026`, or a dash.
    fn day(&self, date: Option<NaiveDateTime>) -> String {
        date.map_or_else(
            || "-".to_string(),
            |date| long_day(date.date(), self.lang().code()),
        )
    }

    /// A button to their page of the dashboard.
    fn page_button(&self, label: &str) -> Component {
        let page = format!("{}/profile/{}", SETTINGS.dashboard_url, self.user_id);
        Component::buttons(vec![Button::link(page, self.said(label))])
    }

    /// The name of the member beside their picture, behind the emoji `sign`.
    fn heading(&self, title: &str) -> Component {
        let title = Text::new(self.emojis.draw(&format!("### {title}")));
        Component::section(vec![title], Accessory::thumbnail(self.picture()))
    }

    /// What is said of a private profile to who may not read it.
    fn closed(&self) -> Message {
        let title = self.said_with("private_title", &[("name", self.name())]);
        let arrow = self.emojis.draw(":arrow:");
        let fields = [("username", self.account_name()), ("arrow", &arrow)];
        let fields = self.said_with("private_fields", &fields);
        let sign = self.emojis.draw(":info:");
        let footer = self.said("private_footer");
        let parts = vec![
            self.heading(&format!(":lock: {title}")),
            Component::separator(true),
            Component::text(self.said("private_desc")),
            Component::text(format!("{arrow} {fields}")),
            Component::separator(false),
            Component::text(format!("-# {sign} {footer}")),
        ];
        Message::components(vec![Component::container(Some(WARNING), parts)])
    }

    async fn on_card(
        &self,
        roles: &[NamedRole],
        boosting_since: Option<NaiveDateTime>,
    ) -> Result<Message, Failed> {
        let db = &self.call.engine.db;
        let curve = LevelSettings::read(db, self.guild_id).await?.curve;
        let standing = Standing::read(db, self.guild_id, self.user_id, &curve).await;
        // The card is worth showing without it.
        let standing = standing
            .inspect_err(|error| tracing::warn!(%error, "carte de profil sans niveau"))
            .ok();
        let picture = match self.text_of(|kept| &kept.avatar_url) {
            Some(kept) => kept.to_owned(),
            None => self.user.still_picture(256),
        };
        let asked = ProfileCard {
            guild_id: self.guild_id,
            display_name: self.name(),
            username: self.account_name(),
            avatar_url: &picture,
            bio: self.text_of(|kept| &kept.bio),
            message_count: self.message_count(),
            voice_time: self.voice_time(),
            standing: standing.map(|standing| DrawnStanding {
                level: standing.level,
                xp: standing.xp,
                rank: standing.rank,
            }),
            joined_at: self.joined_at(),
            roles: roles
                .iter()
                .take(ROLES_ON_CARD)
                .map(|role| role.name.as_str())
                .collect(),
            booster: boosting_since.map(|since| {
                let duration = self.boosting_for(since);
                self.said_with("booster", &[("duration", &duration)])
            }),
            curve: drawn_curve(&curve),
            locale: self.lang().code(),
        };
        let picture = profile_card_picture(&asked).await.map_err(|error| {
            tracing::error!(error, self.guild_id, "carte de profil non dessinée");
            Failed::Undelivered("carte de profil non dessinée")
        })?;
        let parts = vec![
            Component::gallery([format!("attachment://{CARD}")]),
            self.page_button("btn_full"),
        ];
        Ok(Message {
            files: vec![AttachedFile {
                name: CARD.to_string(),
                content: picture.into(),
            }],
            ..Message::components(vec![Component::container(Some(PRIMARY), parts)])
        })
    }

    async fn in_words(
        &self,
        roles: &[NamedRole],
        boosting_since: Option<NaiveDateTime>,
    ) -> Result<Message, Failed> {
        let db = &self.call.engine.db;
        let of_profile = async {
            match self.kept {
                Some(kept) => {
                    tokio::try_join!(last_invite(db, kept), last_events(db, kept, EVENTS_LISTED))
                }
                None => Ok((None, Vec::new())),
            }
        };
        let boosts = async {
            boosts::read(db, self.guild_id, self.user_id)
                .await
                .inspect_err(|error| tracing::warn!(%error, "profil sans ses boosts passés"))
                .ok()
        };
        let (of_profile, boosts) = tokio::join!(of_profile, boosts);
        let (came_by, played) = of_profile?;
        let boosts = boosts.map(|events| boosts::shown(events, boosting_since));

        let text = |lines: Vec<String>| Component::text(self.emojis.draw(&lines.join("\n")));
        let bio = self.text_of(|kept| &kept.bio).map(str::trim);
        let bio = bio.filter(|bio| !bio.is_empty());
        let mut parts = vec![
            self.heading(&format!(":profile: {}", self.name())),
            Component::text(bio.map_or_else(|| self.said("no_bio"), str::to_owned)),
            Component::separator(true),
            text(self.overview()),
            text(self.activity()),
            text(self.arrival(came_by.as_ref())),
            text(self.boosts(boosts, boosting_since)),
            Component::separator(true),
            text(self.roles(roles)),
            text(self.events(&played)),
        ];
        if let Some(left_at) = self.kept.and_then(|kept| kept.guild_left_at) {
            let left = self.said_with("left", &[("value", &self.day(Some(left_at)))]);
            parts.push(text(vec![format!(":warning: {left}")]));
        }
        parts.push(Component::separator(false));
        parts.push(self.page_button("btn_view_full"));
        Ok(Message::components(vec![Component::container(
            Some(PRIMARY),
            parts,
        )]))
    }

    fn line(&self, name: &str, value: (&str, &str)) -> String {
        format!(":dot: {}", self.said_with(name, &[value]))
    }

    fn overview(&self) -> Vec<String> {
        let count = self.kept_roles().len().to_string();
        vec![
            format!("**:stats:** {}", self.said("overview")),
            self.line("discord", ("id", self.user_id)),
            self.line("roles_count", ("n", &count)),
        ]
    }

    fn activity(&self) -> Vec<String> {
        let count = grouped_number(self.message_count().into(), self.lang().code());
        vec![
            format!("**:xp:** {}", self.said("activity")),
            self.line("messages", ("n", &count)),
            self.line("voice", ("value", &self.voice_time())),
        ]
    }

    fn arrival(&self, came_by: Option<&invite::Model>) -> Vec<String> {
        let created = self.kept.map_or_else(
            || created_at_of_id(self.user_id),
            |kept| kept.account_created_at,
        );
        let seen = self.kept.map_or_else(now, |kept| kept.last_seen_at);
        let came_by = came_by.map_or_else(
            || self.said("no_invite"),
            |came_by| {
                let inviter = came_by.inviter_tag.clone().or(came_by.inviter_id.clone());
                let inviter = inviter.unwrap_or_else(|| self.said("unknown"));
                let code = came_by.invite_code.as_deref().unwrap_or("-");
                self.said_with("invite_code", &[("inviter", &inviter), ("code", code)])
            },
        );
        vec![
            format!("**:calendar:** {}", self.said("arrival")),
            self.line("server", ("value", &self.joined_at())),
            self.line("account", ("value", &self.day(created))),
            self.line("last_seen", ("value", &self.day(Some(seen)))),
            format!(":dot: {came_by}"),
        ]
    }

    fn boosts(&self, boosts: Option<Boosts>, since: Option<NaiveDateTime>) -> Vec<String> {
        let now_boosting = match since {
            Some(since) => {
                let values = [
                    ("date", &*self.day(Some(since))),
                    ("duration", &self.boosting_for(since)),
                ];
                self.said_with("boost_since", &values)
            }
            None => self.said("boost_no"),
        };
        let mut lines = vec!["**💎 Boost**".to_string(), format!(":dot: {now_boosting}")];
        if let Some(boosts) = boosts.filter(|boosts| boosts.period_count > 0) {
            let values = [
                ("days", &*boosts.total_days.to_string()),
                ("count", &boosts.period_count.to_string()),
                ("plural", if boosts.period_count > 1 { "s" } else { "" }),
            ];
            lines.push(format!(":dot: {}", self.said_with("boost_total", &values)));
        }
        lines
    }

    fn roles(&self, roles: &[NamedRole]) -> Vec<String> {
        let names = Vec::from_iter(roles.iter().map(|role| format!("`{}`", role.name)));
        vec![
            format!("**:shield:** {}", self.said("roles")),
            if names.is_empty() {
                self.said("no_roles")
            } else {
                shortened(&names.join(" "), LONGEST_LIST)
            },
        ]
    }

    fn events(&self, played: &[Played]) -> Vec<String> {
        let lines = played.iter().map(|(played, event)| {
            let kind = match event.kind.db_value() {
                "QUIZ" => "Quiz",
                other => other,
            };
            let day = self.day(Some(played.created_at));
            format!(":arrow: {day} - {kind} · {}", event.title)
        });
        let lines = Vec::from_iter(lines);
        vec![
            format!("**:calendar:** {}", self.said("events")),
            if lines.is_empty() {
                self.said("no_events")
            } else {
                shortened(&lines.join("\n"), LONGEST_LIST)
            },
        ]
    }

    /// `3 mois`, or `12 j` before the first month ends.
    fn boosting_for(&self, since: NaiveDateTime) -> String {
        let now = now();
        match whole_months(since, now) {
            0 => {
                let unit = if self.lang().code() == "fr" { "j" } else { "d" };
                format!("{} {unit}", Ord::max(1, (now - since).num_days()))
            }
            months => self.said_with("months", &[("n", &months.to_string())]),
        }
    }
}

/// The months of the calendar gone by.
fn whole_months(since: NaiveDateTime, now: NaiveDateTime) -> i32 {
    let place = |date: NaiveDateTime| date.year() * 12 + date.month0() as i32;
    let months = place(now) - place(since) - i32::from(now.day() < since.day());
    Ord::max(0, months)
}

/// `2j 4h`, `4h 10m`, or `10m`.
fn in_voice(seconds: i32) -> String {
    let minutes = Ord::max(0, seconds) / 60;
    let (hours, minutes) = (minutes / 60, minutes % 60);
    if hours >= 24 {
        format!("{}j {}h", hours / 24, hours % 24)
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}
