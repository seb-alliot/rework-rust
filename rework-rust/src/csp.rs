//! What the dashboard loads besides its own origin (Content-Security-Policy).
use base_settings::SETTINGS;
use runique::middleware::config::CspConfig;

/// The captcha of `/verify`: its script, and the frame it draws itself in.
const CAPTCHA: &str = "https://challenges.cloudflare.com";

/// On top of Runique's default policy, where what isn't named is refused.
/// Scripts and `<style>` tags need its nonce: no `'unsafe-inline'` anywhere.
/// Reported only for now, to see in the console what it would block before it
/// does.
pub fn config(csp: CspConfig) -> CspConfig {
    let sockets = SETTINGS.dashboard_origin.replacen("http", "ws", 1);
    csp.report_only(true)
        .with_scripts(|s| s.from(CAPTCHA))
        // The fonts a community site may pick, in the preview of its look.
        .with_styles(|s| s.from("https://fonts.googleapis.com"))
        .with_fonts(|f| f.from("https://fonts.gstatic.com"))
        // Those the servers choose, wherever they are, and what the scripts draw.
        .with_images(|i| i.data(true).https(true))
        .with_media(|m| m.https(true))
        .with_connect(|c| {
            let connect = c.from(sockets);
            match &SETTINGS.error_tracking {
                Some(tracking) => connect.from(tracking.origin()),
                None => connect,
            }
        })
        .with_frames(|f| f.same_site(true).from(CAPTCHA))
        // The application installed on a phone.
        .with_workers(|w| w.same_site(true))
        .with_manifest(|m| m.same_site(true))
}
