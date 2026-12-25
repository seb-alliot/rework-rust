//! What an address asks for, among what a page offers.
/// `asked` if it is one of `choices`, else `usual`.
pub fn known(
    choices: &[(&'static str, &str)],
    asked: Option<&str>,
    usual: &'static str,
) -> &'static str {
    choices
        .iter()
        .find(|(value, _)| Some(*value) == asked)
        .map_or(usual, |(value, _)| *value)
}
