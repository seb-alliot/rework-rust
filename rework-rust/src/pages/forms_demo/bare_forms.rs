//! The forms `forms_demo.rs` doesn't show in the markup of their page: drawn
//! whole, as they open, one line for each.
use runique::{
    http::request::Request as Page,
    prelude::{RuniqueForm, Serialize},
};

use forms_administration::{
    AccessExtension, ActivationCode, BannedInstance, BroadcastPicture, BroadcastTemplate,
    FeaturePageChanges, GlobalWord, HiddenTemplate, InstanceChanges, NewFeaturePage, NewInstance,
    PlanGift, ReportDecision, SuspendedSite, WrappedLock,
};
use forms_channels_management::{ChannelHealthSettings, ResolvedAlert};
use forms_file_filters::FileRule;
use forms_nicknames::BannedWordSwitch;
use forms_notification_preference::NotificationPreference;
use forms_server_settings::GeneralSettings;
use forms_updates::PollAnswer;
use forms_user::RankCard;
use guild_absences::formulaires::AbsenceSettings;
use guild_analytics::formulaires::{AlertRule, ReportSchedule, SavedView};
use guild_automod::formulaires::{AegisSettings, EmojiBan, TagAutomodSettings, TagRule};
use guild_birthdays::formulaires::BirthdaySettings;
use guild_campaigns::formulaires::CampaignDetails;
use guild_clans::formulaires::{ClanDetails, ClansSettings};
use guild_community_site::formulaires::{SiteReport, StaffCard};
use guild_custom_forms::formulaires as custom_forms;
use guild_doing_lists::formulaires::{CardDetails, CardLink, ListDetails, ListStep};
use guild_economy::formulaires::{
    AdventureEvent, Dungeon, Fish, FishBookReward, GameQuest, GameSettings, GivenItem, Item,
    Monster, PlayerGuild, PlayerStatistics, PromoCode, RaidBoss, Recipe, Reset, ShopOffer,
    ShopSettings, Title, TowerReward, TowerSettings,
};
use guild_events::formulaires::{MatchScore, NewEvent};
use guild_fun::formulaires::{EmojiRiddle, FunSettings};
use guild_giveaways::formulaires::{GiveawayTemplate, SavedConfiguration};
use guild_leveling::formulaires::RoleReward;
use guild_lotteries::formulaires::LotteryDetails;
use guild_mcp_keys::formulaires::NewKey;
use guild_members::formulaires::GhostMembersSettings;
use guild_message_logs::formulaires::RecordingSettings;
use guild_moderation::formulaires::{AppealSettings, EvidenceFile, RegulationArticle};
use guild_onboarding::formulaires::VisitorStep;
use guild_outgoing_webhooks::formulaires::{WebhookDetails, WebhookSwitch};
use guild_planning_reminders::formulaires::NewReminder;
use guild_preferences::formulaires::{DashboardLooks, ImportedLayout, LayoutPreset};
use guild_prestige::formulaires::{RankingEvent, RankingSettings};
use guild_quests::formulaires::ServerQuest;
use guild_recruitment::{formulaires as recruitment, formulaires::FormChanges};
use guild_reputation::formulaires::ReputationSettings;
use guild_simulation::formulaires::{Scenario, SimulatorSettings};
use guild_social_follows::formulaires::HuggingFaceFollow;
use guild_staff::formulaires::{
    CallRights, ClearanceLevel, DisciplineSettings, MemberClearances, NewApiKey, StaffGrade,
    StaffPlaces,
};
use guild_staff_server::formulaires::{LinkSettings, RoleMapping};
use guild_tickets::formulaires::{
    AskerReply, BlacklistedMember, DeletionLock, MacroDetails, Signature, TicketSettings, WebTicket,
};
use guild_tournaments::formulaires::TournamentDetails;
use guild_tutoring::formulaires::{Objective, TutoringChanges, TutoringSettings};
use guild_welcome_experiments::formulaires::ExperimentDetails;
use guild_wellbeing::formulaires::{
    CaseTask, NoteExtension, ProfileNote, ProfileTags, ReporterReply,
};
use guild_workflows::formulaires::WorkflowDetails;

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
    ("campaigns", &[("CampaignDetails", draw::<CampaignDetails>)]),
    (
        "channels_management",
        &[
            ("ChannelHealthSettings", draw::<ChannelHealthSettings>),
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
        &[("custom_forms_NewForm", draw::<custom_forms::NewForm>)],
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
        "economy",
        &[
            ("AdventureEvent", draw::<AdventureEvent>),
            ("Dungeon", draw::<Dungeon>),
            ("Fish", draw::<Fish>),
            ("FishBookReward", draw::<FishBookReward>),
            ("GameQuest", draw::<GameQuest>),
            ("GameSettings", draw::<GameSettings>),
            ("GivenItem", draw::<GivenItem>),
            ("Item", draw::<Item>),
            ("Monster", draw::<Monster>),
            ("PlayerGuild", draw::<PlayerGuild>),
            ("PlayerStatistics", draw::<PlayerStatistics>),
            ("PromoCode", draw::<PromoCode>),
            ("RaidBoss", draw::<RaidBoss>),
            ("Recipe", draw::<Recipe>),
            ("Reset", draw::<Reset>),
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
        &[("GhostMembersSettings", draw::<GhostMembersSettings>)],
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
        &[("NotificationPreference", draw::<NotificationPreference>)],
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
            ("DisciplineSettings", draw::<DisciplineSettings>),
            ("MemberClearances", draw::<MemberClearances>),
            ("NewApiKey", draw::<NewApiKey>),
            ("StaffGrade", draw::<StaffGrade>),
            ("StaffPlaces", draw::<StaffPlaces>),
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
    (
        "tournaments",
        &[("TournamentDetails", draw::<TournamentDetails>)],
    ),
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
        &[("ExperimentDetails", draw::<ExperimentDetails>)],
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
    ("workflows", &[("WorkflowDetails", draw::<WorkflowDetails>)]),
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
