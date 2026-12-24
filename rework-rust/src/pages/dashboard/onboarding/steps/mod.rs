//! The screens of the setup. `<name>` is `steps/<name>.rs`, its template
//! `templates/pages/dashboard/onboarding/steps/<name>.html`, its script and its sheet
//! `steps/<name>.js` and `.css` beside those of the page. A step not written yet
//! answers 404: the page says that it couldn't be loaded.
mod map_access;
mod migration;
mod structure;
mod theme;
mod tracks;

use runique::prelude::*;

use base::common::web::response::Failure;
use pages_core::dashboard::shared::page::member_visit::Visit;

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
];

pub async fn show_step(screen: &str, engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    match screen {
        "tracks" => tracks::show_tracks(engine, visit).await,
        "theme" => theme::show_theme(visit).await,
        "migration" => migration::show_migration(visit).await,
        "map-access" => map_access::show_map_access(visit).await,
        "structure" => structure::show_structure(visit).await,
        _ => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

/// The files of all the screens that end with `extension`, each once.
pub fn files(extension: &str) -> Vec<String> {
    let folder = if extension == ".js" { "js" } else { "css" };
    let mut files: Vec<String> = Vec::new();
    for Screen { name, components } in SCREENS {
        let own = format!("{folder}/pages/dashboard/onboarding/steps/{name}{extension}");
        let shared = components.iter().map(|file| (*file).to_owned());
        for file in shared.chain([own]) {
            if file.ends_with(extension) && !files.contains(&file) {
                files.push(file);
            }
        }
    }
    files
}
