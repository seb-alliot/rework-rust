//! `POST /dashboard/{guild_id}/public-pages`: how the public pages look. Written
//! by hand: the look is one JSON column, whose keys name the fields.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PublicLook {
    pub form: Forms,
}

/// Those the dashboard ships (`apps/dashboard/src/lib/publicTheme.ts`).
const FONTS: [&str; 4] = ["Inter", "Outfit", "Manrope", "JetBrains Mono"];
/// The first is what the pages have until the server picks another.
pub const BACKGROUNDS: [(&str, &str); 3] = [
    ("plain", "pph_bg_plain"),
    ("grid", "pph_bg_grid"),
    ("glow", "pph_bg_glow"),
];
pub const DENSITIES: [(&str, &str); 2] = [
    ("comfortable", "pph_density_comfortable"),
    ("compact", "pph_density_compact"),
];
/// Drawn by the page, which lets them be left unpicked.
const COLORS: [&str; 4] = ["accentColor", "backgroundColor", "cardColor", "textColor"];
const IMAGES: [(&str, &str); 2] = [
    ("logoUrl", "https://…/logo.png"),
    ("bannerUrl", "https://…/banner.png"),
];
/// The keys that hold a text.
const TEXTS: [&str; 12] = [
    "siteTitle",
    "logoUrl",
    "bannerUrl",
    "welcomeText",
    "accentColor",
    "backgroundColor",
    "cardColor",
    "textColor",
    "fontFamily",
    "background",
    "density",
    CSS,
];
const RADIUS: &str = "borderRadius";
const USUAL_RADIUS: f64 = 14.0;
const GLASS: &str = "glass";
const CSS: &str = "customCss";
const LONGEST_TITLE: u32 = 80;
const LONGEST_WELCOME: u32 = 500;

fn text(name: &str) -> String {
    t(&format!("dashboard.{name}")).into_owned()
}

impl PublicLook {
    pub const NAME: &'static str = "public_look";

    /// Shows the look the server has, or the usual one for what it didn't pick.
    pub fn show(&mut self, theme: &Value) {
        for name in TEXTS {
            let usual = match name {
                "background" => BACKGROUNDS[0].0,
                "density" => DENSITIES[0].0,
                _ => "",
            };
            self.add_value(name, theme[name].as_str().unwrap_or(usual));
        }
        let radius = theme[RADIUS].as_f64().unwrap_or(USUAL_RADIUS);
        self.add_value(RADIUS, &radius.to_string());
        self.add_value(GLASS, &(theme[GLASS] == true).to_string());
    }

    /// The look as `guild::public_pages::theme` reads it.
    pub fn theme(&self) -> Value {
        let mut theme = json!({
            (RADIUS): self.cleaned::<f64>(RADIUS).unwrap_or(USUAL_RADIUS),
            (GLASS): self.cleaned::<bool>(GLASS).unwrap_or_default(),
        });
        for name in TEXTS {
            theme[name] = self.cleaned::<String>(name).unwrap_or_default().into();
        }
        theme
    }
}

impl FormAccess for PublicLook {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let help = |name: &str| format!("id_{}-{name}-help", Self::NAME);
        form.field(&TextField::text("siteTitle").max_length(LONGEST_TITLE, ""));
        form.field_attr("siteTitle", "aria-describedby", &help("siteTitle"));
        for (name, example) in IMAGES {
            form.field(&TextField::url(name));
            form.field_placeholder(name, example)
                .field_attr(name, "pattern", "https://.+")
                .field_attr(name, "aria-describedby", &help(name));
        }
        form.field(
            &TextField::plaintext("welcomeText")
                .rows(3)
                .max_length(LONGEST_WELCOME, ""),
        );
        form.field_attr("welcomeText", "aria-describedby", &help("welcomeText"));
        for name in COLORS {
            form.field(&HiddenField::new(name));
        }
        let mut fonts = ChoiceField::new("fontFamily");
        for font in FONTS {
            fonts = fonts.add_choice(font, font);
        }
        form.field(&fonts);
        form.field_placeholder("fontFamily", &text("pph_font_default"));
        form.field(&NumericField::range(RADIUS, 0.0, 32.0, USUAL_RADIUS));
        form.field_attr(RADIUS, "class", "public-look__radius");
        for (name, choices) in [
            ("background", &BACKGROUNDS[..]),
            ("density", &DENSITIES[..]),
        ] {
            let mut field = RadioField::new(name);
            for (choice, _) in choices {
                field = field.add_choice(choice, "");
            }
            form.field(&field);
        }
        form.field(&BooleanField::new(GLASS));
        form.field_attr(GLASS, "aria-label", &text("pph_glass"));
        form.field(&TextField::plaintext(CSS).rows(6));
        form.field_placeholder(CSS, ".pub-root .pub-card { border-color: gold; }")
            .field_attr(CSS, "class", "public-look__css")
            .field_attr(CSS, "spellcheck", "false")
            .field_attr(CSS, "aria-label", &text("pph_css"));
    }
}

impl RuniqueForm for PublicLook {}
