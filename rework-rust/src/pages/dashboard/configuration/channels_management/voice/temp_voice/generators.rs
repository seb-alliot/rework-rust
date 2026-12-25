//! The channels one joins to get their own.
use runique::prelude::{
    serde_json::{Value, from_value},
    *,
};

use super::choices::{COLORS, COMPONENTS, FALLBACKS, LAYOUTS, MODES, PolicyChoices};
use crate::{
    PATH,
    answer::{self, Answer, Generator, ModPermissions, Policy},
    choice_cards::{Described, cards},
    rows::{RowState, Which, keys},
};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use tools::{
    forms::{
        form_choices::{Choice, with_missing_choices},
        shown_choices::ChoiceCard,
    },
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// The limits of the bot (`tempVoiceService.ts`, `packages/shared/src/tempVoice`).
pub const MOST_GENERATORS: usize = 25;

pub(super) const HANDOVER: (u32, u32) = (10, 300);

const USER: (&str, &str) = ("user", "{user}");

#[derive(Serialize)]
pub struct Generators {
    pub(super) channel_id: Option<String>,
    pub(super) category_id: Option<String>,
    pub(super) name_template: String,
    pub(super) required_role_id: Option<String>,
    pub(super) others: Vec<GeneratorCard>,
    /// Where one more comes from, and where they are changed.
    pub(super) list: String,
    pub(super) most: usize,
    pub(super) name_example: String,
    pub(super) user_hint: String,
    pub(super) voices: Vec<Choice>,
    pub(super) categories: Vec<Choice>,
    pub(super) roles: Vec<Choice>,
    pub(super) choices: PolicyChoices,
    /// Whether each generator may have a panel of its own.
    pub(super) has_own_panels: bool,
    #[serde(skip)]
    pub(super) server: ModPermissions,
}

/// A generator, in a form of its own.
#[derive(Serialize)]
pub struct GeneratorCard {
    state: RowState,
    title: String,
    settings: Generator,
    pub(super) panel: Vec<OwnChoice>,
    /// How many of `panel` it has, in words.
    badge: String,
}

/// One setting of the panel of a generator, or the server's.
#[derive(Serialize)]
pub(super) struct OwnChoice {
    pub(super) name: &'static str,
    label: String,
    value: String,
    inherits: String,
    options: Vec<ChoiceCard>,
}

/// Where the generators besides the main one are changed.
pub fn generators_address(visit: &Visit) -> String {
    link_to(visit.guild_id(), &format!("{PATH}/temp-voice/generators"))
}

/// A generator, and what it is drawn with.
pub async fn one_generator(visit: &Visit, which: Which) -> Option<(GeneratorCard, Generators)> {
    let (answer, places, voices, roles) = tokio::join!(
        answer::ask(visit),
        server_choices::places(visit),
        server_choices::voice_channels(visit),
        server_choices::roles(visit),
    );
    let mut all = generators(
        generators_address(visit),
        answer?,
        voices.unwrap_or_default(),
        places.unwrap_or_default().categories,
        roles.unwrap_or_default(),
    );
    // The main one is the first.
    let next = all.others.len() + 2;
    let card = match which {
        Which::New => {
            let usual = Generator {
                name_template: text_with("cm_tv_default_name_template", &[USER]),
                ..Generator::default()
            };
            GeneratorCard::of(RowState::added(&all.list), usual, next, &all.server)
        }
        Which::At(at) if at < all.others.len() => all.others.swap_remove(at),
        Which::At(_) => return None,
        Which::Sent(row, state) => GeneratorCard::of(state, generator_in(row), next, &all.server),
    };
    Some((card, all))
}

fn generator_in(row: Value) -> Generator {
    from_value(row).unwrap_or_default()
}

pub(super) fn generators(
    list: String,
    answer: Answer,
    voices: Vec<Choice>,
    categories: Vec<Choice>,
    roles: Vec<Choice>,
) -> Generators {
    let server = answer.temp_voice_mod_permissions;
    let usual_name = text_with("cm_tv_default_name_template", &[USER]);
    let row_keys = keys(&answer.temp_voice_generators);
    let others = answer.temp_voice_generators.into_iter().map(generator_in);
    let others: Vec<Generator> = others.collect();
    let saved = |main: &Option<String>, of: fn(&Generator) -> &Option<String>| {
        [main.clone()]
            .into_iter()
            .chain(others.iter().map(|each| of(each).clone()))
            .collect::<Vec<_>>()
    };
    let keep = |choices, saved: Vec<Option<String>>| {
        with_missing_choices(choices, &saved.iter().collect::<Vec<_>>(), "")
    };
    let mut roles_saved = saved(&answer.temp_voice_required_role_id, |each| {
        &each.required_role_id
    });
    roles_saved.extend(allowed(others.iter().map(|each| &each.policy)));
    Generators {
        voices: keep(
            voices,
            saved(&answer.temp_voice_channel_id, |each| &each.channel_id),
        ),
        categories: keep(
            categories,
            saved(&answer.temp_voice_category_id, |each| &each.category_id),
        ),
        roles: keep(roles, roles_saved),
        // The main one is the first.
        others: others
            .into_iter()
            .zip(row_keys)
            .enumerate()
            .map(|(index, (each, key))| {
                GeneratorCard::of(RowState::of(&list, &key), each, index + 2, &server)
            })
            .collect(),
        list,
        channel_id: answer.temp_voice_channel_id,
        category_id: answer.temp_voice_category_id,
        name_template: answer
            .temp_voice_name_template
            .filter(|name| !name.is_empty())
            .unwrap_or(usual_name),
        required_role_id: answer.temp_voice_required_role_id,
        most: MOST_GENERATORS,
        name_example: text_with("cm_template_user_placeholder", &[USER]),
        user_hint: text_with("cm_user_placeholder_hint", &[("code", USER.1)]),
        choices: PolicyChoices::new(),
        has_own_panels: server.per_generator_presentation,
        server,
    }
}

pub(super) fn allowed<'a>(
    policies: impl Iterator<Item = &'a Policy>,
) -> impl Iterator<Item = Option<String>> {
    policies.flat_map(|policy| policy.auto_allow_role_ids.iter().cloned().map(Some))
}

impl GeneratorCard {
    fn of(state: RowState, settings: Generator, number: usize, server: &ModPermissions) -> Self {
        let choice = |name, label, own: &Option<String>, servers: &str, options: &[Described]| {
            let options = cards(options);
            let picked = options
                .iter()
                .find(|option| option.value == servers)
                .map_or(servers, |option| &option.label);
            OwnChoice {
                name,
                label: text(label),
                value: own.clone().unwrap_or_default(),
                inherits: text_with("cm_tv_panel_per_gen_inherit", &[("value", picked)]),
                options,
            }
        };
        let panel = vec![
            choice(
                "panelMode",
                "cm_tv_panel_mode_label",
                &settings.panel_mode,
                &server.panel_mode,
                &MODES,
            ),
            choice(
                "panelComponents",
                "cm_tv_panel_components_label",
                &settings.panel_components,
                &server.panel_components,
                &COMPONENTS,
            ),
            choice(
                "stateLayout",
                "cm_tv_panel_state_layout_label",
                &settings.state_layout,
                &server.state_layout,
                &LAYOUTS,
            ),
            choice(
                "stateColors",
                "cm_tv_panel_state_colors_label",
                &settings.state_colors,
                &server.state_colors,
                &COLORS,
            ),
            choice(
                "reservationFallbackMode",
                "cm_tv_panel_reservation_fallback_label",
                &settings.reservation_fallback_mode,
                &server.reservation_fallback_mode,
                &FALLBACKS,
            ),
        ];
        let own = panel.iter().filter(|each| !each.value.is_empty()).count();
        Self {
            title: text_with("cm_generator_n", &[("n", &number.to_string())]),
            badge: match own {
                0 => text("cm_tv_panel_per_gen_badge_inherits"),
                own => text_with(
                    "cm_tv_panel_per_gen_badge_overrides",
                    &[("count", &own.to_string())],
                ),
            },
            state,
            settings,
            panel,
        }
    }
}
