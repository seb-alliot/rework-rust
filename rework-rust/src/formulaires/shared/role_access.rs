//! What each role may do in a section, saved apart from the settings of its page. The
//! bot's route (`management.ts`) holds the limits.
use crate::page_form::{
    List,
    Sent::{Toggle, Words},
    page_form,
};

/// As many as a server of Discord has roles.
const MOST: usize = 250;

page_form!(
    RoleAccess,
    "role_access",
    &[],
    &[List {
        name: "roleAccessConfigs",
        most: MOST,
        fields: &[
            ("roleId", Words),
            ("canView", Toggle),
            ("canModerate", Toggle),
            ("canConfigure", Toggle),
            ("canDelete", Toggle),
        ],
        lists: &[],
    }],
);
