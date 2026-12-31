//! What the staff may do in the channels of others, as the server set it.
use runique::translation::Lang;

use crate::names::named;
use base_writing::{
    bot_texts::{said, said_with},
    format::capitalized,
};
use entities_channels::temp_voice_mod_permissions_config::Model;

named! {
    /// In the order of the settings, named as the texts of the bot do.
    StaffRight {
        Rename = "rename",
        Limit = "limit",
        Lock = "lock",
        ChangeWriteMode = "writemode",
        Reserve = "reserve",
        KickOrBan = "kickban",
        Transfer = "transfer",
    }
}

impl StaffRight {
    /// As a sentence names it, without a capital.
    pub fn subject(self, lang: Lang) -> String {
        said(lang, &format!("panel_tempvoice_subject_{}", self.name()))
    }

    /// The same with a capital, as a menu lists it.
    pub fn title(self, lang: Lang) -> String {
        capitalized(&self.subject(lang))
    }

    /// The whole sentence is written in each language: how it agrees isn't the same.
    pub(super) fn for_admins_only(self, lang: Lang) -> String {
        said(
            lang,
            &format!("panel_tempvoice_admins_only_{}", self.name()),
        )
    }

    const fn is_feminine_in_french(self) -> bool {
        matches!(self, Self::Limit | Self::Reserve)
    }
}

/// Those kept for the administrators. None by default: the staff could do everything
/// before this was a setting.
#[derive(Clone, Default)]
pub struct StaffRights(Vec<StaffRight>);

impl StaffRights {
    pub(crate) fn of(saved: &Model) -> Self {
        let is_given = |right: StaffRight| match right {
            StaffRight::Rename => saved.can_rename,
            StaffRight::Limit => saved.can_change_limit,
            StaffRight::Lock => saved.can_lock,
            StaffRight::ChangeWriteMode => saved.can_change_write_mode,
            StaffRight::Reserve => saved.can_reserve,
            StaffRight::KickOrBan => saved.can_kick_or_ban,
            StaffRight::Transfer => saved.can_transfer,
        };
        let all = StaffRight::ALL.iter().copied();
        Self(all.filter(|right| !is_given(*right)).collect())
    }

    pub fn are_for_admins(&self, right: StaffRight) -> bool {
        self.0.contains(&right)
    }

    /// A single sentence for all of them; `None` when the staff may do everything.
    pub fn for_admins_only(&self, lang: Lang) -> Option<String> {
        let (last, others) = self.0.split_last()?;
        if others.is_empty() {
            return Some(last.for_admins_only(lang));
        }
        let others: Vec<String> = others.iter().map(|right| right.subject(lang)).collect();
        let and = said(lang, "panel_tempvoice_list_and");
        let subjects = format!("{} {and} {}", others.join(", "), last.subject(lang));
        let sentence = if self.0.iter().all(|right| right.is_feminine_in_french()) {
            "panel_tempvoice_admins_only_plural_feminine"
        } else {
            "panel_tempvoice_admins_only_plural"
        };
        let subjects = capitalized(&subjects);
        Some(said_with(lang, sentence, &[("subjects", &subjects)]))
    }
}
