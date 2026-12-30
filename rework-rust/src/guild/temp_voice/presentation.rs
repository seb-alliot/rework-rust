//! How the panel of a channel looks.
use std::sync::{
    LazyLock,
    atomic::{AtomicI64, Ordering},
};

use runique::prelude::{Utc, serde_json::Value};

use crate::{generators::Generator, names::named, settings::ModuleSettings};
use base_writing::format::slug;
use entities_channels::temp_voice_mod_permissions_config::Model;
use guild_channels::management::temp_voice_policy::looks_of;

named! {
    #[derive(Default)]
    PanelMode {
        /// Three doors, each opening a message of its own.
        #[default]
        Classic = "CLASSIC",
        /// Everything on one screen, for those present only.
        Flat = "FLAT",
    }
}

named! {
    /// How the state of the channel is laid out.
    #[derive(Default)]
    Layout {
        #[default]
        ThreeColumns = "GRID3",
        TwoColumns = "GRID2",
        Table = "TABLE",
        Cards = "CARDS",
    }
}

named! {
    /// Those of the picture of the state, whatever the theme of who looks at it.
    #[derive(Default)]
    Colours {
        #[default]
        Neutral = "NEUTRAL",
        Dark = "DARK",
        Light = "LIGHT",
    }
}

named! {
    #[derive(Default)]
    Components {
        /// An embed and rows of buttons.
        Embed = "V1",
        #[default]
        Containers = "V2",
    }
}

named! {
    /// What the button to reserve offers to who has none of the roles it may be for.
    #[derive(Default)]
    WithoutRole {
        /// Choosing members one by one.
        Members = "MEMBERS",
        #[default]
        AnyRole = "ANY_ROLE",
        Nothing = "FORBIDDEN",
    }
}

#[derive(Clone, Copy, Default)]
pub struct Presentation {
    pub mode: PanelMode,
    pub layout: Layout,
    pub colours: Colours,
    pub components: Components,
    pub without_role: WithoutRole,
}

/// What a generator shows its own way. What it doesn't say follows the server.
#[derive(Clone, Copy, Default)]
pub struct Looks {
    mode: Option<PanelMode>,
    layout: Option<Layout>,
    colours: Option<Colours>,
    components: Option<Components>,
    without_role: Option<WithoutRole>,
}

impl Looks {
    pub(crate) fn of(saved: &Value) -> Self {
        let looks = looks_of(saved);
        let name = |key: &str| looks.get(key).copied();
        Self {
            mode: name("panelMode").and_then(PanelMode::named),
            layout: name("stateLayout").and_then(Layout::named),
            colours: name("stateColors").and_then(Colours::named),
            components: name("panelComponents").and_then(Components::named),
            without_role: name("reservationFallbackMode").and_then(WithoutRole::named),
        }
    }
}

impl Presentation {
    pub(crate) fn of(saved: &Model) -> Self {
        Self {
            mode: PanelMode::named(&saved.panel_mode).unwrap_or_default(),
            layout: Layout::named(&saved.state_layout).unwrap_or_default(),
            colours: Colours::named(&saved.state_colors).unwrap_or_default(),
            components: Components::named(&saved.panel_components).unwrap_or_default(),
            without_role: WithoutRole::named(&saved.reservation_fallback_mode).unwrap_or_default(),
        }
    }

    /// That of the channels `generator_id` opened: the server's, on which the generator lays
    /// its own when the server lets it. A channel from before that was remembered, or whose
    /// generator is gone, follows the server.
    pub fn in_channel(
        settings: &ModuleSettings,
        generators: &[Generator],
        generator_id: Option<&str>,
    ) -> Self {
        let server = settings.presentation;
        let opened_it = |one: &&Generator| Some(one.channel_id.as_str()) == generator_id;
        let generator = generators.iter().find(opened_it);
        let Some(Generator { looks, .. }) = generator.filter(|_| settings.differs_by_generator)
        else {
            return server;
        };
        Self {
            mode: looks.mode.unwrap_or(server.mode),
            layout: looks.layout.unwrap_or(server.layout),
            colours: looks.colours.unwrap_or(server.colours),
            components: looks.components.unwrap_or(server.components),
            without_role: looks.without_role.unwrap_or(server.without_role),
        }
    }

    /// Whether the state goes in the fields of an embed. Containers have no columns, yet a
    /// server that chose neither a layout nor colours has always been shown the fields in
    /// them: a picture comes only with a choice.
    pub fn is_laid_out_by_discord(&self) -> bool {
        self.layout == Layout::ThreeColumns
            && (self.components == Components::Embed || self.colours == Colours::Neutral)
    }

    /// The name of the picture of the state, never the same twice: Discord keeps the files
    /// by name, and would show the former one.
    pub fn picture_name(&self, channel_id: &str) -> String {
        // From the time of the start: from one, a restart would take the same names again.
        static DRAWN: LazyLock<AtomicI64> =
            LazyLock::new(|| AtomicI64::new(Utc::now().timestamp_millis()));
        const LONGEST: usize = 100;
        let (layout, colours) = (self.layout.name(), self.colours.name());
        let number = DRAWN.fetch_add(1, Ordering::Relaxed);
        let name = format!("etat-{channel_id}-{layout}-{colours}-{number}");
        format!("{}.png", slug(&name, LONGEST))
    }
}
