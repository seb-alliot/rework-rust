//! What the dashboard loads besides its own origin (Content-Security-Policy).
use base_settings::SETTINGS;
use runique::middleware::config::CspConfig;

/// On top of Runique's default policy. Scripts and `<style>` tags need its
/// nonce: no `'unsafe-inline'` anywhere. Reported only for now, to see in the
/// console what it would block before it does.
pub fn config(csp: CspConfig) -> CspConfig {
    let sockets = SETTINGS.dashboard_origin.replacen("http", "ws", 1);
    csp.report_only(true)
        .with_default_src(|d| d.same_site(true))
        .with_scripts(|s| s.from("https://cdn.jsdelivr.net"))
        .with_styles(|s| s.from("https://fonts.googleapis.com"))
        .with_images(|i| i.data(true).https(true))
        .with_fonts(|f| f.data(true).from("https://fonts.gstatic.com"))
        .with_connect(|c| {
            let connect = c.from(sockets).from("https://cdn.jsdelivr.net");
            match &SETTINGS.error_tracking {
                Some(tracking) => connect.from(tracking.origin()),
                None => connect,
            }
        })
        .with_media(|m| m.https(true))
        .with_frames(|f| f.same_site(true))
}
