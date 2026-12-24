//! `/dashboard/{guild_id}/management`: the settings the whole server shares. An
//! overview, the channels and roles, who may use what, and the member's file,
//! one address each.
mod access_rights;
mod answer;
mod channels_and_roles;
mod feature_groups;
mod member_file_tabs;
mod member_file_writes;
pub mod overview;
pub mod saved_settings;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
    success,
};

pub use self::{
    member_file_writes::change_member_file,
    writes::{
        apply_preset, save_language, save_rights, save_section, save_settings, save_timezone,
    },
};

use self::{
    access_rights::AccessRights,
    answer::{Features, McpKey, Roles},
    channels_and_roles::ChannelsAndRoles,
    member_file_tabs::{Layouts, MemberFileTabs},
    overview::Overview,
};
use crate::common::response::Failure;
use crate::formulaires::{
    management_center::{AccessRules, MemberFileRule, SectionLine, SharedSettings},
    server_modules::AppliedModules,
    server_settings::{BotLanguage, TimeZone},
};
use crate::guild::access::Own;
use crate::guild::mcp_keys;
use crate::guild::members::sheet_layout;
use crate::guild::notifications::feature_settings;
use crate::pages::dashboard::shared::route_answers::{read_answer, read_state};
use crate::pages::dashboard::{
    configuration::modules::{PresetButton, presets},
    layout::page_frame,
    shared::{
        htmx_forms::{is_from_htmx, moved_to, saved},
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/management_center.html";
/// The same without its title: what htmx swaps.
const PART: &str = "pages/dashboard/configuration/_management_center_content.html";
const PATH: &str = "/management";

/// Said once a form is saved.
const SAVED: &str = "nset_saved";

const TEXTS: &[&str] = &[
    "banner_unsaved_leave",
    "common_active",
    "common_inactive",
    "common_reason_no_permission",
    "common_save",
    "home_botlanguage",
    "home_timezone",
    "ma_copy_action",
    "ma_copy_targets",
    "ma_copy_title",
    "ma_desc",
    "ma_key_badge",
    "ma_remove_rule",
    "ma_reset_preset_label",
    "ma_role_no_rule",
    "ma_roles_empty",
    "ma_search_placeholder",
    "ma_state_open",
    "ma_state_restricted",
    "ma_title",
    "mgmt_preset_confirm_label",
    "mcl_add_rule",
    "mcl_admin_only",
    "mcl_desc",
    "mcl_preview_as",
    "mcl_preview_title",
    "mcl_rule_delete",
    "mcl_rule_name",
    "mcl_rule_roles",
    "mcl_rule_roles_hint",
    "mcl_rule_roles_placeholder",
    "mcl_rules_empty",
    "mcl_rules_hint",
    "mcl_rules_title",
    "mcl_tab_locked",
    "mcl_tabs_title",
    "mcl_title",
    "mcr_analytics_off_desc",
    "mcr_analytics_off_title",
    "mcr_col_main_channel",
    "mcr_col_notif_role",
    "mcr_discord_channels",
    "mcr_discord_roles",
    "mcr_global_settings_desc",
    "mcr_go_to_activation",
    "mcr_integrations",
    "mcr_none_placeholder",
    "mcr_per_feature_desc",
    "mcr_per_feature_title",
    "mgmt_features_status",
    "mgmt_incomplete_config",
    "mgmt_load_error",
    "mgmt_no_access_desc",
    "mgmt_no_access_title",
    "mgmt_page_desc",
    "mgmt_page_title",
    "mgmt_tab_channels_roles",
    "mn_absences_note",
    "mn_method_channel_desc",
    "mn_method_channel_label",
    "mn_method_dm_desc",
    "mn_method_dm_label",
    "mn_webhook_url_desc",
    "mn_webhook_url_label",
    SAVED,
    "server_locale_desc",
    "server_locale_title",
];

/// Named as the Svelte dashboard's addresses.
#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Section {
    /// Under the page's own address.
    #[default]
    Apercu,
    Salons,
    Acces,
    FicheMembre,
}

impl Section {
    /// Their name and icon.
    const ALL: [(Self, &str, &str); 4] = [
        (Self::Apercu, "mgmt_nav_overview", "layout-grid"),
        (Self::Salons, "mgmt_tab_channels_roles", "hash"),
        (Self::Acces, "mgmt_nav_access", "lock"),
        (Self::FicheMembre, "mcl_nav", "user"),
    ];

    fn address(self, guild_id: &str) -> String {
        link_to(
            guild_id,
            match self {
                Self::Apercu => PATH,
                Self::Salons => "/management/salons",
                Self::Acces => "/management/acces",
                Self::FicheMembre => "/management/fiche-membre",
            },
        )
    }

    /// The same with what it shows opened; the empty values are left out.
    fn opening(self, guild_id: &str, asked: &[(&str, &str)]) -> String {
        with_query(self.address(guild_id), asked)
    }
}

fn with_query(address: String, asked: &[(&str, &str)]) -> String {
    let asked: Vec<_> = asked
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| format!("{name}={}", urlencoding::encode(value)))
        .collect();
    if asked.is_empty() {
        address
    } else {
        format!("{address}?{}", asked.join("&"))
    }
}

/// The end of the address, absent from the page's own.
#[derive(Deserialize)]
pub struct Place {
    #[serde(default)]
    section: Section,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    q: String,
    /// The section of the dashboard whose settings or rights are opened.
    feature: Option<String>,
    /// The rights by role instead of by section, and whose are opened.
    view: String,
    holder: Option<String>,
    /// The rule of the member's file, and the role that previews it.
    rule: Option<String>,
    preview: Option<String>,
    /// The rule an arrow moves.
    moved: Option<usize>,
}

impl Asked {
    /// What keeps the page as it is, in an address.
    fn query(&self) -> [(&str, &str); 5] {
        fn of(value: &Option<String>) -> &str {
            value.as_deref().unwrap_or_default()
        }
        [
            ("view", &self.view),
            ("q", &self.q),
            ("feature", of(&self.feature)),
            ("holder", of(&self.holder)),
            ("rule", of(&self.rule)),
        ]
    }

    fn address(&self, section: Section, guild_id: &str) -> String {
        section.opening(guild_id, &self.query())
    }

    /// Where a form of the page is sent: `what`, under the page's own address.
    fn sent_to(&self, guild_id: &str, what: &str) -> String {
        with_query(format!("{}/{what}", link_to(guild_id, PATH)), &self.query())
    }

    fn opened_rule(&self) -> Option<usize> {
        self.rule.as_deref()?.parse().ok()
    }
}

/// What `pages/dashboard/configuration/management_center.html` shows: one
/// section at a time.
#[derive(Serialize)]
struct ManagementCenterPage {
    may_manage: bool,
    tabs: Vec<PageTab>,
    forms: PageForms,
    /// Asked before another form is sent, which draws this one again.
    unsaved: String,
    address: String,
    search: String,
    /// The bot didn't answer.
    is_unavailable: bool,
    overview: Option<Overview>,
    channels: Option<ChannelsAndRoles>,
    access: Option<AccessRights>,
    presets: Vec<PresetButton>,
    member_file: Option<MemberFileTabs>,
    /// The bot keeps its rules for the administrators.
    is_member_file_closed: bool,
    text: Texts,
}

/// The forms of all the sections, and where they are sent.
#[derive(Serialize)]
struct PageForms {
    language: BotLanguage,
    language_address: String,
    timezone: TimeZone,
    timezone_address: String,
    settings: SharedSettings,
    settings_address: String,
    section: SectionLine,
    section_address: String,
    rights: AccessRules,
    rights_address: String,
    preset: AppliedModules,
    preset_address: String,
    rule: MemberFileRule,
}

impl PageForms {
    fn of(request: &Page, guild_id: &str, asked: &Asked) -> Self {
        let to = |what: &str| asked.sent_to(guild_id, what);
        Self {
            language: request.form(BotLanguage::NAME),
            language_address: to("language"),
            timezone: request.form(TimeZone::NAME),
            timezone_address: to("timezone"),
            settings: request.form(SharedSettings::NAME),
            settings_address: to("settings"),
            section: request.form(SectionLine::NAME),
            section_address: to("section"),
            rights: request.form(AccessRules::NAME),
            rights_address: to("rights"),
            preset: request.form(AppliedModules::NAME),
            preset_address: to("preset"),
            rule: request.form(MemberFileRule::NAME),
        }
    }
}

pub async fn management_center(
    Extension(engine): Extension<AEngine>,
    place: Result<Path<Place>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let section = place.map_or(Section::default(), |Path(place)| place.section);
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, section, &asked).await
}

/// Why one of our routes refused, for a button.
fn refusal(why: String) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &why)
}

/// The page as it is once something was written.
async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    section: Section,
    asked: &Asked,
) -> Result<Response, Failure> {
    let address = asked.address(section, visit.guild_id());
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text(SAVED));
        return Ok(Redirect::to(&address).into_response());
    }
    let part = show(engine, visit, request, section, asked).await?;
    Ok(saved(moved_to(part, &address)))
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    section: Section,
    asked: &Asked,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = ManagementCenterPage {
        may_manage: visit.member.access.can_manage_settings(),
        forms: PageForms::of(&request, id, asked),
        unsaved: text_with("banner_unsaved_desc", &[("page", &text("mgmt_page_title"))]),
        address: section.address(id),
        search: asked.q.clone(),
        tabs: Section::ALL
            .iter()
            .map(|(tab, name, icon)| PageTab {
                label: text(name),
                icon,
                href: tab.address(id),
                active: *tab == section,
            })
            .collect(),
        is_unavailable: false,
        overview: None,
        channels: None,
        access: None,
        presets: Vec::new(),
        member_file: None,
        is_member_file_closed: false,
        text: texts(TEXTS),
    };
    if !page.may_manage {
        return Ok(render_page(
            request,
            TEMPLATE,
            Some(&shell),
            "management",
            &page,
        ));
    }

    match section {
        Section::Apercu | Section::Salons => {
            let (settings, features) = tokio::join!(
                saved_settings::read(engine, id),
                read_answer::<Features>(feature_settings::read(
                    visit.engine(),
                    visit.member.clone()
                )),
            );
            let Some(settings) = settings? else {
                return Ok(StatusCode::NOT_FOUND.into_response());
            };
            // What the bot doesn't answer leaves the server's own settings.
            page.is_unavailable = features.is_none();
            let features = features.map_or_else(Vec::new, |answer| answer.features);
            if section == Section::Apercu {
                page.overview = Some(Overview::of(id, &features, &state.modules, &settings));
            } else {
                page.channels =
                    Some(ChannelsAndRoles::of(visit, &state, &features, settings, asked).await);
            }
        }
        Section::Acces => {
            let (features, roles, keys) = tokio::join!(
                read_answer::<Features>(feature_settings::read(
                    visit.engine(),
                    visit.member.clone()
                )),
                read_state::<Roles>(visit),
                read_answer::<Vec<McpKey>>(mcp_keys::read(visit.engine(), visit.member.clone())),
            );
            match features.zip(roles) {
                Some((answer, roles)) => {
                    page.presets = presets("mgmt_preset_confirm_title", "mgmt_preset_confirm_desc");
                    page.access = Some(AccessRights::of(
                        id,
                        &answer.features,
                        &state.modules,
                        roles,
                        keys.unwrap_or_default(),
                        asked,
                    ));
                }
                None => page.is_unavailable = true,
            }
        }
        Section::FicheMembre => match read_answer::<Layouts>(sheet_layout::read(
            visit.engine(),
            Own(visit.member.clone()),
        ))
        .await
        {
            Some(layouts) => {
                page.member_file = MemberFileTabs::of(visit, layouts, asked).await;
                page.is_member_file_closed = page.member_file.is_none();
            }
            None => page.is_unavailable = true,
        },
    }
    if is_from_htmx(&request.headers) {
        return Ok(render_page(request, PART, None, "management", &page));
    }
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "management",
        &page,
    ))
}
