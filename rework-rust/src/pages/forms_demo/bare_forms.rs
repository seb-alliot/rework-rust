//! The forms `forms_demo.rs` doesn't show in the markup of their page: drawn
//! whole, as they open, one line for each.
use runique::{
    http::request::Request as Page,
    prelude::{RuniqueForm, Serialize},
};

use crate::formulaires::{
    absences::AbsenceSettings,
    administration::{
        AccessExtension, ActivationCode, BannedInstance, BroadcastPicture, BroadcastTemplate,
        FeaturePageChanges, GlobalWord, HiddenTemplate, InstanceChanges, NewFeaturePage,
        NewInstance, PlanGift, ReportDecision, SuspendedSite, WrappedLock,
    },
    analytics::{AlertRule, ReportSchedule, SavedView},
    automod::{AegisSettings, EmojiBan, TagAutomodSettings, TagRule},
    birthdays::BirthdaySettings,
    campaigns::{CampaignDetails, StatusChange},
    channels_management::{ChannelHealthSettings, NewThreadPanel, ResolvedAlert},
    clans::{ClanDetails, ClansSettings},
    community_site::{SiteReport, StaffCard},
    custom_forms::{self, FormCopy},
    doing_lists::{CardDetails, CardLink, ListDetails, ListStep},
    drops::{DropKindSettings, DropsSettings},
    economy::{
        AdventureEvent, ClanTowerSettings, Dungeon, DungeonSwitch, Fish, FishBookReward,
        FishSwitch, GameQuest, GameSettings, GivenItem, Item, Monster, MonsterSwitch, PlayerGuild,
        PlayerStatistics, PromoCode, RaidBoss, Recipe, ShopOffer, ShopSettings, Title, TowerReward,
        TowerSettings,
    },
    events::{MatchScore, NewEvent},
    fun::{EmojiRiddle, FunSettings},
    giveaways::{GiveawayTemplate, SavedConfiguration},
    leveling::RoleReward,
    lotteries::LotteryDetails,
    mcp_keys::NewKey,
    members::{DetectedAccount, GhostMembersSettings, LinkDecision},
    message_logs::RecordingSettings,
    moderation::{AppealSettings, EvidenceFile, RegulationArticle},
    nicknames::BannedWordSwitch,
    notifications::{NotificationChange, NotificationPreference},
    onboarding::VisitorStep,
    outgoing_webhooks::{WebhookDetails, WebhookSwitch},
    planning_reminders::NewReminder,
    preferences::{DashboardLooks, ImportedLayout, LayoutPreset},
    prestige::{RankingEvent, RankingSettings},
    quests::ServerQuest,
    recruitment::{self, FormChanges},
    reputation::ReputationSettings,
    security::FileRule,
    server_settings::GeneralSettings,
    simulation::{Scenario, SimulatorSettings},
    social_follows::HuggingFaceFollow,
    staff::{
        CallRights, ClearanceLevel, GradeChanges, MemberClearances, NewApiKey, NewGrade, PollVote,
        StaffSettings, TaskChanges,
    },
    staff_server::{LinkSettings, RoleMapping},
    tickets::{
        AskerReply, BlacklistedMember, DeletionLock, MacroDetails, Signature, TicketSettings,
        WebTicket,
    },
    tournaments::NewTournament,
    tutoring::{Objective, TutoringChanges, TutoringSettings},
    updates::PollAnswer,
    user::RankCard,
    welcome_experiments::{ExperimentDetails, ShippedVersion},
    wellbeing::{CaseTask, NoteExtension, ProfileNote, ProfileTags, ReporterReply},
    workflows::{WorkflowDetails, WorkflowSwitch},
};

/// `{% form.sample %}` reads `html` as it would on the form itself. `failure`:
/// why the form could not be drawn, empty when it was.
#[derive(Serialize)]
struct Drawn {
    name: &'static str,
    html: String,
    failure: String,
}

#[derive(Serialize)]
pub struct Theme {
    name: &'static str,
    forms: Vec<Drawn>,
}

/// The form is gone once drawn: only its HTML stays.
type Draw = fn(&Page, &'static str) -> Drawn;

fn draw<F: RuniqueForm>(page: &Page, name: &'static str) -> Drawn {
    let (html, failure) = match page.form::<F>(name).forms().render() {
        Ok(html) => (html, String::new()),
        Err(failure) => (String::new(), failure),
    };
    Drawn {
        name,
        html,
        failure,
    }
}

/// Each form by the name it has in the page, which no other has.
const FORMS: &[(&str, &[(&str, Draw)])] = &[
    ("absences", &[("AbsenceSettings", draw::<AbsenceSettings>)]),
    (
        "administration",
        &[
            ("AccessExtension", draw::<AccessExtension>),
            ("ActivationCode", draw::<ActivationCode>),
            ("BannedInstance", draw::<BannedInstance>),
            ("BroadcastPicture", draw::<BroadcastPicture>),
            ("BroadcastTemplate", draw::<BroadcastTemplate>),
            ("FeaturePageChanges", draw::<FeaturePageChanges>),
            ("GlobalWord", draw::<GlobalWord>),
            ("HiddenTemplate", draw::<HiddenTemplate>),
            ("InstanceChanges", draw::<InstanceChanges>),
            ("NewFeaturePage", draw::<NewFeaturePage>),
            ("NewInstance", draw::<NewInstance>),
            ("PlanGift", draw::<PlanGift>),
            ("ReportDecision", draw::<ReportDecision>),
            ("SuspendedSite", draw::<SuspendedSite>),
            ("WrappedLock", draw::<WrappedLock>),
        ],
    ),
    (
        "analytics",
        &[
            ("AlertRule", draw::<AlertRule>),
            ("ReportSchedule", draw::<ReportSchedule>),
            ("SavedView", draw::<SavedView>),
        ],
    ),
    (
        "automod",
        &[
            ("AegisSettings", draw::<AegisSettings>),
            ("EmojiBan", draw::<EmojiBan>),
            ("TagAutomodSettings", draw::<TagAutomodSettings>),
            ("TagRule", draw::<TagRule>),
        ],
    ),
    (
        "birthdays",
        &[("BirthdaySettings", draw::<BirthdaySettings>)],
    ),
    (
        "campaigns",
        &[
            ("CampaignDetails", draw::<CampaignDetails>),
            ("StatusChange", draw::<StatusChange>),
        ],
    ),
    (
        "channels_management",
        &[
            ("ChannelHealthSettings", draw::<ChannelHealthSettings>),
            ("NewThreadPanel", draw::<NewThreadPanel>),
            ("ResolvedAlert", draw::<ResolvedAlert>),
        ],
    ),
    (
        "clans",
        &[
            ("ClanDetails", draw::<ClanDetails>),
            ("ClansSettings", draw::<ClansSettings>),
        ],
    ),
    (
        "community_site",
        &[
            ("SiteReport", draw::<SiteReport>),
            ("StaffCard", draw::<StaffCard>),
        ],
    ),
    (
        "custom_forms",
        &[
            ("FormCopy", draw::<FormCopy>),
            ("custom_forms_NewForm", draw::<custom_forms::NewForm>),
        ],
    ),
    (
        "doing_lists",
        &[
            ("CardDetails", draw::<CardDetails>),
            ("CardLink", draw::<CardLink>),
            ("ListDetails", draw::<ListDetails>),
            ("ListStep", draw::<ListStep>),
        ],
    ),
    (
        "drops",
        &[
            ("DropKindSettings", draw::<DropKindSettings>),
            ("DropsSettings", draw::<DropsSettings>),
        ],
    ),
    (
        "economy",
        &[
            ("AdventureEvent", draw::<AdventureEvent>),
            ("ClanTowerSettings", draw::<ClanTowerSettings>),
            ("Dungeon", draw::<Dungeon>),
            ("DungeonSwitch", draw::<DungeonSwitch>),
            ("Fish", draw::<Fish>),
            ("FishBookReward", draw::<FishBookReward>),
            ("FishSwitch", draw::<FishSwitch>),
            ("GameQuest", draw::<GameQuest>),
            ("GameSettings", draw::<GameSettings>),
            ("GivenItem", draw::<GivenItem>),
            ("Item", draw::<Item>),
            ("Monster", draw::<Monster>),
            ("MonsterSwitch", draw::<MonsterSwitch>),
            ("PlayerGuild", draw::<PlayerGuild>),
            ("PlayerStatistics", draw::<PlayerStatistics>),
            ("PromoCode", draw::<PromoCode>),
            ("RaidBoss", draw::<RaidBoss>),
            ("Recipe", draw::<Recipe>),
            ("ShopOffer", draw::<ShopOffer>),
            ("ShopSettings", draw::<ShopSettings>),
            ("Title", draw::<Title>),
            ("TowerReward", draw::<TowerReward>),
            ("TowerSettings", draw::<TowerSettings>),
        ],
    ),
    (
        "events",
        &[
            ("MatchScore", draw::<MatchScore>),
            ("NewEvent", draw::<NewEvent>),
        ],
    ),
    (
        "fun",
        &[
            ("EmojiRiddle", draw::<EmojiRiddle>),
            ("FunSettings", draw::<FunSettings>),
        ],
    ),
    (
        "giveaways",
        &[
            ("GiveawayTemplate", draw::<GiveawayTemplate>),
            ("SavedConfiguration", draw::<SavedConfiguration>),
        ],
    ),
    ("leveling", &[("RoleReward", draw::<RoleReward>)]),
    ("lotteries", &[("LotteryDetails", draw::<LotteryDetails>)]),
    ("mcp_keys", &[("NewKey", draw::<NewKey>)]),
    (
        "members",
        &[
            ("DetectedAccount", draw::<DetectedAccount>),
            ("GhostMembersSettings", draw::<GhostMembersSettings>),
            ("LinkDecision", draw::<LinkDecision>),
        ],
    ),
    (
        "message_logs",
        &[("RecordingSettings", draw::<RecordingSettings>)],
    ),
    (
        "moderation",
        &[
            ("AppealSettings", draw::<AppealSettings>),
            ("EvidenceFile", draw::<EvidenceFile>),
            ("RegulationArticle", draw::<RegulationArticle>),
        ],
    ),
    (
        "nicknames",
        &[("BannedWordSwitch", draw::<BannedWordSwitch>)],
    ),
    (
        "notifications",
        &[
            ("NotificationChange", draw::<NotificationChange>),
            ("NotificationPreference", draw::<NotificationPreference>),
        ],
    ),
    ("onboarding", &[("VisitorStep", draw::<VisitorStep>)]),
    (
        "outgoing_webhooks",
        &[
            ("WebhookDetails", draw::<WebhookDetails>),
            ("WebhookSwitch", draw::<WebhookSwitch>),
        ],
    ),
    (
        "planning_reminders",
        &[("NewReminder", draw::<NewReminder>)],
    ),
    (
        "preferences",
        &[
            ("DashboardLooks", draw::<DashboardLooks>),
            ("ImportedLayout", draw::<ImportedLayout>),
            ("LayoutPreset", draw::<LayoutPreset>),
        ],
    ),
    (
        "prestige",
        &[
            ("RankingEvent", draw::<RankingEvent>),
            ("RankingSettings", draw::<RankingSettings>),
        ],
    ),
    ("quests", &[("ServerQuest", draw::<ServerQuest>)]),
    (
        "recruitment",
        &[
            ("FormChanges", draw::<FormChanges>),
            ("recruitment_NewForm", draw::<recruitment::NewForm>),
        ],
    ),
    (
        "reputation",
        &[("ReputationSettings", draw::<ReputationSettings>)],
    ),
    ("security", &[("FileRule", draw::<FileRule>)]),
    (
        "server_settings",
        &[("GeneralSettings", draw::<GeneralSettings>)],
    ),
    (
        "simulation",
        &[
            ("Scenario", draw::<Scenario>),
            ("SimulatorSettings", draw::<SimulatorSettings>),
        ],
    ),
    (
        "social_follows",
        &[("HuggingFaceFollow", draw::<HuggingFaceFollow>)],
    ),
    (
        "staff",
        &[
            ("CallRights", draw::<CallRights>),
            ("ClearanceLevel", draw::<ClearanceLevel>),
            ("GradeChanges", draw::<GradeChanges>),
            ("MemberClearances", draw::<MemberClearances>),
            ("NewApiKey", draw::<NewApiKey>),
            ("NewGrade", draw::<NewGrade>),
            ("PollVote", draw::<PollVote>),
            ("StaffSettings", draw::<StaffSettings>),
            ("TaskChanges", draw::<TaskChanges>),
        ],
    ),
    (
        "staff_server",
        &[
            ("LinkSettings", draw::<LinkSettings>),
            ("RoleMapping", draw::<RoleMapping>),
        ],
    ),
    (
        "tickets",
        &[
            ("AskerReply", draw::<AskerReply>),
            ("BlacklistedMember", draw::<BlacklistedMember>),
            ("DeletionLock", draw::<DeletionLock>),
            ("MacroDetails", draw::<MacroDetails>),
            ("Signature", draw::<Signature>),
            ("TicketSettings", draw::<TicketSettings>),
            ("WebTicket", draw::<WebTicket>),
        ],
    ),
    ("tournaments", &[("NewTournament", draw::<NewTournament>)]),
    (
        "tutoring",
        &[
            ("Objective", draw::<Objective>),
            ("TutoringChanges", draw::<TutoringChanges>),
            ("TutoringSettings", draw::<TutoringSettings>),
        ],
    ),
    ("updates", &[("PollAnswer", draw::<PollAnswer>)]),
    ("user", &[("RankCard", draw::<RankCard>)]),
    (
        "welcome_experiments",
        &[
            ("ExperimentDetails", draw::<ExperimentDetails>),
            ("ShippedVersion", draw::<ShippedVersion>),
        ],
    ),
    (
        "wellbeing",
        &[
            ("CaseTask", draw::<CaseTask>),
            ("NoteExtension", draw::<NoteExtension>),
            ("ProfileNote", draw::<ProfileNote>),
            ("ProfileTags", draw::<ProfileTags>),
            ("ReporterReply", draw::<ReporterReply>),
        ],
    ),
    (
        "workflows",
        &[
            ("WorkflowDetails", draw::<WorkflowDetails>),
            ("WorkflowSwitch", draw::<WorkflowSwitch>),
        ],
    ),
];

/// Every form, by theme. Drawn one after the other through `FORMS`: the stack
/// holds a single form, and the page only their HTML.
pub fn by_theme(page: &Page) -> Vec<Theme> {
    FORMS
        .iter()
        .map(|&(name, forms)| Theme {
            name,
            forms: forms.iter().map(|&(name, draw)| draw(page, name)).collect(),
        })
        .collect()
}
