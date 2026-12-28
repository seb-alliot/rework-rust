//! The state as the dashboard reads it, made of what was read.
use std::borrow::Cow;

use runique::{prelude::*, translation::tf};

use base_discord::server_content::server::{Member, Server};
use base_settings::SETTINGS;
use base_writing::format::IsoDate;
use entities_settings::dashboard_settings;
use guild_core::{
    access::InGuild,
    features::rights::RightsMap,
    journal,
    modules::{plan, states::States},
};

use crate::{
    catalog::{self, ListedModule},
    discord,
    preferences::Preferences,
    server_row::ServerRow,
    settings::{Channels, OwnSettings, Switches},
    trends::{self, Analytics, Day},
};

/// What the state lists of the other modules, as the dashboard reads it.
#[derive(Default)]
pub struct ModuleLists<Moderation, Article> {
    /// Its lists, under the names of [`NoModeration`].
    pub moderation: Moderation,
    /// How many sanctions are in it.
    pub sanctions_count: usize,
    pub regulation: Vec<Article>,
    pub staff_roles: Vec<String>,
}

/// The lists of the moderation for who may not read them.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoModeration {
    sanctions: [(); 0],
    sanction_reports: [(); 0],
    sanction_tables: [(); 0],
}

#[derive(Serialize)]
#[serde(untagged)]
enum ReadModeration<'a, Moderation> {
    Open(&'a Moderation),
    Closed(NoModeration),
}

/// Each page reads its part of the state, sent whole.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State<'a, Moderation, Article> {
    #[serde(flatten)]
    own_settings: &'a OwnSettings,
    #[serde(flatten)]
    channels: Channels<'a>,
    #[serde(flatten)]
    switches: Switches<'a>,
    #[serde(flatten)]
    preferences: Preferences<'a>,
    #[serde(flatten)]
    discord: discord::Lists<'a>,
    #[serde(flatten)]
    moderation: ReadModeration<'a, Moderation>,
    guild_name: Cow<'a, str>,
    plan: &'static str,
    trial_ends_at: Option<IsoDate>,
    onboarding_required: bool,
    onboarding_can_finish_without_payment: bool,
    modules: Vec<ListedModule>,
    module_states: &'a States,
    staff_role_ids: &'a [String],
    /// The bot alone knows its commands: they come with their own block.
    command_catalog: [(); 0],
    access: ShownAccess,
    feature_access: &'a RightsMap,
    audit_trail: Vec<&'a journal::Written>,
    regulation_rules: &'a [Article],
    analytics: Analytics,
    member: Option<discord::ShownMember<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownAccess {
    level: &'static str,
    can_moderate_content: bool,
    can_manage_settings: bool,
}

/// All that was read of a server, for a member.
pub struct Known<'a, Moderation, Article> {
    pub member: &'a InGuild,
    pub overview: bool,
    pub guild: &'a ServerRow,
    pub running: &'a States,
    pub server: Option<&'a Server>,
    pub me: Option<&'a Member>,
    pub rights: &'a RightsMap,
    pub runtime: &'a dashboard_settings::Model,
    pub journal: &'a [journal::Written],
    pub lists: &'a ModuleLists<Moderation, Article>,
    pub days: &'a [String],
    pub stats: &'a [Day],
    pub own_settings: &'a OwnSettings,
}

impl<'a, Moderation, Article> Known<'a, Moderation, Article> {
    /// A section closed to the member must not be in the state at all.
    fn may_read(&self, section: &str) -> bool {
        self.member.access.can_manage_settings()
            || self
                .rights
                .get(section)
                .is_none_or(|rights| rights.can_view)
    }

    pub fn state(&self) -> State<'a, Moderation, Article> {
        let Self {
            guild,
            running,
            server,
            lists,
            ..
        } = *self;
        let access = self.member.access;
        let plan = plan::opened_plan(&guild.modules.plan);
        let interactions = |module: &str| match module {
            "sanctions" => lists.sanctions_count,
            "activity" => self.journal.len(),
            _ => 0,
        };
        let automations = lists.sanctions_count + self.journal.len();
        State {
            own_settings: self.own_settings,
            channels: Channels::of(guild),
            switches: Switches::of(guild, running),
            preferences: Preferences::of(guild, self.runtime),
            discord: server
                .filter(|_| !self.overview)
                .map(discord::Lists::of)
                .unwrap_or_default(),
            moderation: if self.may_read("sanctions") {
                ReadModeration::Open(&lists.moderation)
            } else {
                ReadModeration::Closed(NoModeration::default())
            },
            guild_name: server.map_or_else(
                || tf("api.unnamed_server", &[&self.member.guild_id]).into(),
                |server| server.name.as_str().into(),
            ),
            plan,
            trial_ends_at: guild
                .stripe_current_period_end
                .filter(|_| guild.stripe_subscription_status.as_deref() == Some("trialing"))
                .map(IsoDate),
            onboarding_required: SETTINGS.onboarding
                && guild.modules.onboarding_completed_at.is_none(),
            onboarding_can_finish_without_payment: !SETTINGS.sells_plans || is_served(guild),
            modules: catalog::modules_of(IsoDate(guild.updated_at), plan, running, interactions),
            module_states: running,
            staff_role_ids: &lists.staff_roles,
            command_catalog: [],
            access: ShownAccess {
                level: access.level(),
                can_moderate_content: access.can_moderate(),
                can_manage_settings: access.can_manage_settings(),
            },
            feature_access: self.rights,
            audit_trail: self
                .journal
                .iter()
                .filter(|entry| self.may_read(entry.section()))
                .collect(),
            regulation_rules: &lists.regulation,
            analytics: trends::analytics(
                self.days,
                self.stats,
                automations,
                self.may_read("analytics"),
            ),
            member: server
                .zip(self.me)
                .map(|(server, me)| discord::ShownMember::of(server, me)),
        }
    }
}

/// Whether the server already has what a subscription opens.
fn is_served(guild: &ServerRow) -> bool {
    plan::is_served_by(
        &guild.modules.plan,
        guild.stripe_subscription_id.as_deref(),
        &guild.access_type,
        guild.activation_code.as_deref(),
    )
}
