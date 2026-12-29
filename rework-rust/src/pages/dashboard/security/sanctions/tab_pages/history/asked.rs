//! What the address asks for: the search, the filters by column and the sorts.
use super::DOSSIER;
use runique::urlencoding::encode;

/// The columns that sort: the field and the text of its title.
pub(super) const SORTED: [(&str, &str); 6] = [
    ("date", "sc_col_date"),
    ("type", "sc_col_type"),
    ("target", "sc_col_target"),
    ("moderator", "sc_col_staff"),
    ("duration", "sc_col_duration"),
    ("status", "sc_col_status"),
];

/// The columns that filter: the key in the address and the column it is.
pub(super) const FILTERED: [(&str, &str); 4] = [
    ("type", "type"),
    ("target", "target"),
    ("moderator", "moderator"),
    ("status", "status"),
];

/// The address's query, as written: a key may come several times.
#[derive(Default)]
pub struct Asked(pub Vec<(String, String)>);

impl Asked {
    pub fn one(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    pub(super) fn all(&self, key: &str) -> Vec<&str> {
        self.0
            .iter()
            .filter(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
            .collect()
    }

    /// `[("date", false)]`: the field and whether it rises.
    pub(super) fn sorts(&self) -> Vec<(String, bool)> {
        let asked: Vec<(String, bool)> = self
            .all("sort")
            .into_iter()
            .filter_map(|sort| {
                let (field, direction) = sort.split_once('.')?;
                SORTED
                    .iter()
                    .any(|(known, _)| *known == field)
                    .then(|| (field.to_string(), direction == "asc"))
            })
            .collect();
        if asked.is_empty() {
            vec![("date".to_string(), false)]
        } else {
            asked
        }
    }

    /// The same address, its sorts replaced by `sorts`, without the dossier
    /// opened.
    pub(super) fn with_sorts(&self, here: &str, sorts: &[(String, bool)]) -> String {
        let kept = self.but(&["sort", "sanction", "edit"]);
        let sorted = sorts.iter().map(|(field, rises)| {
            (
                "sort".to_string(),
                format!("{field}.{}", if *rises { "asc" } else { "desc" }),
            )
        });
        address(here, kept.chain(sorted))
    }

    /// The same address with `key` set to `value`: a dossier, opened.
    pub fn with(&self, here: &str, key: &str, value: &str) -> String {
        let kept = self.but(&DOSSIER);
        address(here, kept.chain([(key.to_string(), value.to_string())]))
    }

    /// The same address without the dossier.
    pub fn closed(&self, here: &str) -> String {
        address(here, self.but(&DOSSIER))
    }

    /// `here`, asked the same.
    pub fn address(&self, here: &str) -> String {
        address(here, self.but(&[]))
    }

    /// The same without `keys`.
    pub fn without(&self, keys: &[&str]) -> Self {
        Self(self.but(keys).collect())
    }

    /// The dossier of the sanction `id`, opened over the same list.
    pub fn opening(&self, id: &str) -> Self {
        let mut asked = self.without(&DOSSIER);
        asked.0.push(("sanction".to_string(), id.to_string()));
        asked
    }

    /// As an address holds it, without its `?`.
    pub fn query(&self) -> String {
        query(self.but(&[]))
    }

    fn but(&self, keys: &[&str]) -> impl Iterator<Item = (String, String)> {
        let kept = self.0.iter();
        kept.filter(move |(name, _)| !keys.contains(&name.as_str()))
            .cloned()
    }
}

fn query(pairs: impl Iterator<Item = (String, String)>) -> String {
    let pairs = pairs.map(|(key, value)| format!("{}={}", encode(&key), encode(&value)));
    pairs.collect::<Vec<_>>().join("&")
}

fn address(here: &str, pairs: impl Iterator<Item = (String, String)>) -> String {
    match query(pairs) {
        query if query.is_empty() => here.to_string(),
        query => format!("{here}?{query}"),
    }
}
