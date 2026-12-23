//! `/dashboard/{guild_id}/management`: the settings the whole server shares. An
//! overview, the channels and roles, who may use what, and the member's file,
//! one address each.
mod access_rights;
mod answer;
mod channels_and_roles;
mod feature_groups;
mod member_file_tabs;
pub mod overview;
pub mod saved_settings;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use self::{
    access_rights::AccessRights,
    answer::{Features, McpKey, Roles},
    channels_and_roles::ChannelsAndRoles,
    member_file_tabs::{Layouts, MemberFileTabs},
    overview::Overview,
};
use crate::common::response::Failure;
use crate::guild::access::Own;
use crate::guild::mcp_keys;
use crate::guild::members::sheet_layout;
use crate::guild::notifications::feature_settings;
use crate::pages::dashboard::shared::route_answers::{read_answer, read_state};
use crate::pages::dashboard::{
    configuration::modules::{PresetButton, presets},
    layout::page_frame,
    shared::{
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/management_center.html";
const PATH: &str = "/management";

const TEXTS: &[&str] = &[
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
        let asked: Vec<_> = asked
            .iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| format!("{name}={}", urlencoding::encode(value)))
            .collect();
        let address = self.address(guild_id);
        if asked.is_empty() {
            address
        } else {
            format!("{address}?{}", asked.join("&"))
        }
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
}

/// What `pages/dashboard/configuration/management_center.html` shows: one
/// section at a time.
#[derive(Default, Serialize)]
struct ManagementCenterPage {
    may_manage: bool,
    tabs: Vec<PageTab>,
    api: String,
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

pub async fn management_center(
    Extension(engine): Extension<AEngine>,
    place: Result<Path<Place>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let section = place.map_or(Section::default(), |Path(place)| place.section);
    let Query(asked) = asked.unwrap_or_default();
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = ManagementCenterPage {
        may_manage: visit.member.access.can_manage_settings(),
        api: format!("/api/dashboard/guilds/{id}"),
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
        text: texts(TEXTS),
        ..Default::default()
    };
    if !page.may_manage {
        return Ok(visit.show(TEMPLATE, &shell, "management", &page).await);
    }

    match section {
        Section::Apercu | Section::Salons => {
            let (saved, features) = tokio::join!(
                saved_settings::read(&engine, id),
                read_answer::<Features>(feature_settings::read(
                    visit.engine(),
                    visit.member.clone()
                )),
            );
            let Some(saved) = saved? else {
                return Ok(StatusCode::NOT_FOUND.into_response());
            };
            // What the bot doesn't answer leaves the server's own settings.
            page.is_unavailable = features.is_none();
            let features = features.map_or_else(Vec::new, |answer| answer.features);
            if section == Section::Apercu {
                page.overview = Some(Overview::of(id, &features, &state.modules, &saved));
            } else {
                page.channels =
                    Some(ChannelsAndRoles::of(&visit, &state, &features, saved, &asked).await);
            }
        }
        Section::Acces => {
            let (features, roles, keys) = tokio::join!(
                read_answer::<Features>(feature_settings::read(
                    visit.engine(),
                    visit.member.clone()
                )),
                read_state::<Roles>(&visit),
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
                        &asked,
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
                page.member_file = MemberFileTabs::of(&visit, layouts, &asked).await;
                page.is_member_file_closed = page.member_file.is_none();
            }
            None => page.is_unavailable = true,
        },
    }
    Ok(visit.show(TEMPLATE, &shell, "management", &page).await)
}
