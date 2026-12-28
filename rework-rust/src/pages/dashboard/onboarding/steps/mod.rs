//! The screens of the setup. `<name>` is `steps/<name>.rs`, its template
//! `templates/pages/dashboard/onboarding/steps/<name>.html`, its script and its sheet
//! `steps/<name>.js` and `.css` beside those of the page.
mod animation;
mod animation_drops;
mod checkout;
mod economy;
mod economy_shop;
mod greeting;
mod levels;
mod logs;
mod map_access;
mod mcp;
mod migration;
mod moderation;
mod rules;
pub mod staff;
mod structure;
mod theme;
mod tickets;
mod tracks;

use runique::prelude::*;

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;

pub use animation_drops::minutes_between_drops;

/// A hidden field of the form of a step.
#[derive(Serialize)]
struct SentField {
    name: String,
    value: String,
}

impl SentField {
    fn new(name: &str, value: &str) -> Self {
        Self {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }
}

struct Screen {
    name: &'static str,
    /// The sheets and scripts of `static/` it needs besides its own and those the page
    /// already has.
    components: &'static [&'static str],
}

const SCREENS: &[Screen] = &[
    Screen {
        name: "tracks",
        components: &[
            "components/forms/field.css",
            "components/forms/search_select.css",
            "components/forms/search_select.js",
        ],
    },
    Screen {
        name: "theme",
        components: &[],
    },
    Screen {
        name: "migration",
        components: &["components/onboarding/recovered_content.css"],
    },
    Screen {
        name: "map-access",
        components: &[
            "components/forms/field.css",
            "components/forms/search_select.css",
            "components/forms/search_select.js",
        ],
    },
    Screen {
        name: "structure",
        components: &[
            "components/onboarding/build_sequence.css",
            "components/onboarding/count_up.css",
        ],
    },
    Screen {
        name: "tickets",
        components: &[],
    },
    Screen {
        name: "moderation",
        components: &["components/onboarding/moderation_sim.css"],
    },
    Screen {
        name: "logs",
        components: &[
            "components/forms/field.css",
            "components/forms/search_select.css",
            "components/forms/search_select.js",
            "components/onboarding/channel_picker.css",
        ],
    },
    Screen {
        name: "staff",
        components: &[
            "components/forms/field.css",
            "components/forms/search_select.css",
            "components/forms/search_select.js",
            "components/onboarding/channel_picker.css",
        ],
    },
    Screen {
        name: "greeting",
        components: &["components/forms/field.css"],
    },
    Screen {
        name: "rules",
        components: &["components/forms/field.css"],
    },
    Screen {
        name: "levels",
        components: &[
            "components/forms/field.css",
            "components/forms/search_select.css",
            "components/forms/search_select.js",
            "components/onboarding/choices.css",
            "components/onboarding/live_preview.css",
        ],
    },
    Screen {
        name: "economy",
        components: &[
            "components/forms/field.css",
            "components/forms/emojis.css",
            "components/forms/emojis.js",
            "components/onboarding/choices.css",
            "components/onboarding/live_preview.css",
        ],
    },
    Screen {
        name: "economy-shop",
        components: &[
            "components/forms/field.css",
            "components/onboarding/live_preview.css",
        ],
    },
    Screen {
        name: "animation",
        components: &["components/onboarding/live_preview.css"],
    },
    Screen {
        name: "animation-drops",
        components: &[
            "components/forms/field.css",
            "components/forms/search_select.css",
            "components/forms/search_select.js",
            "components/onboarding/channel_picker.css",
            "components/onboarding/choices.css",
            "components/onboarding/live_preview.css",
        ],
    },
    Screen {
        name: "mcp",
        components: &["components/onboarding/choices.css"],
    },
    Screen {
        name: "checkout",
        components: &[
            "components/forms/field.css",
            "components/onboarding/count_up.css",
        ],
    },
];

pub async fn show_step(screen: &str, engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    match screen {
        "tracks" => tracks::show_tracks(engine, visit).await,
        "theme" => theme::show_theme(visit).await,
        "migration" => migration::show_migration(visit).await,
        "map-access" => map_access::show_map_access(visit).await,
        "structure" => structure::show_structure(visit).await,
        "tickets" => tickets::show_tickets(visit).await,
        "moderation" => moderation::show_moderation(visit).await,
        "logs" => logs::show_logs(visit).await,
        "staff" => staff::show_staff(visit).await,
        "greeting" => greeting::show_greeting(visit).await,
        "rules" => rules::show_rules(engine, visit).await,
        "levels" => levels::show_levels(visit).await,
        "economy" => economy::show_economy(visit).await,
        "economy-shop" => economy_shop::show_economy_shop(visit).await,
        "animation" => animation::show_animation(visit).await,
        "animation-drops" => animation_drops::show_animation_drops(visit).await,
        "mcp" => mcp::show_mcp(visit).await,
        "checkout" => checkout::show_checkout(engine, visit).await,
        _ => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

/// The files of all the screens that end with `extension`, each once.
pub fn files(extension: &str) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    for Screen { name, components } in SCREENS {
        let own = format!("pages/dashboard/onboarding/steps/{name}{extension}");
        let shared = components.iter().map(|file| (*file).to_owned());
        for file in shared.chain([own]) {
            if file.ends_with(extension) && !files.contains(&file) {
                files.push(file);
            }
        }
    }
    files
}
