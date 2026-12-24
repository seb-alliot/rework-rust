//! How long a server is open: what an extension and an activation code both ask
//! (`administration::servers::access`, `administration::servers::activation_codes`).
pub(super) const PERMANENT: &str = "PERMANENT";
const KINDS: [&str; 3] = [PERMANENT, "TRIAL", "SUBSCRIPTION"];
/// Ten years: past them, an access without an end is better.
pub(super) const MOST_MINUTES: i32 = 3650 * 24 * 60;

/// The kind of access sent, whatever its capitals.
pub(super) fn kind_in(sent: &str) -> Option<&'static str> {
    let asked = sent.to_uppercase();
    KINDS.into_iter().find(|kind| *kind == asked)
}
