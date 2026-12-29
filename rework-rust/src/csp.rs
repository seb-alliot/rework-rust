//! What the dashboard loads besides its own origin (Content-Security-Policy).
use base_settings::SETTINGS;
use runique::config::server::headers::{CspConfig, Set};

/// The captcha of `/verify`: its script, and the frame it draws itself in.
const CAPTCHA: &str = "https://challenges.cloudflare.com";

/// Runique's strict policy, where what isn't named is refused, and what Kotbo
/// loads besides. Scripts and `<style>` tags need its nonce.
pub fn config(csp: CspConfig) -> CspConfig<Set> {
    let sockets = SETTINGS.dashboard_origin.replacen("http", "ws", 1);
    csp.strict(|themes| {
        themes
            .scripts(|s| s.from(CAPTCHA))
            // The fonts a community site may pick, in the preview of its look.
            .styles(|s| s.from("https://fonts.googleapis.com"))
            .fonts(|f| f.from("https://fonts.gstatic.com"))
            // Those the servers choose, wherever they are, and what the scripts draw.
            .images(|i| i.data(true).external(true))
            .media(|m| m.external(true))
            .connections(|c| {
                let connections = c.from(sockets);
                match &SETTINGS.error_tracking {
                    Some(tracking) => connections.from(tracking.origin()),
                    None => connections,
                }
            })
            .framing(|f| f.embed(true).embed_from(CAPTCHA))
            // The application installed on a phone.
            .workers(|w| w.allow(true))
            .manifest(|m| m.allow(true))
            // The dashboard may be served over plain HTTP, on a local network.
            .upgrade_insecure(false)
    })
}
