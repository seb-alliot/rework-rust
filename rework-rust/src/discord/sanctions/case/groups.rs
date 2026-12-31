//! The sanction of a group, given to several accounts of a member, as one.
// Bot: shared/sanctionGroups.ts, `collapseSanctionGroups`.
use entities_sanctions::sanction::Model;

pub struct Given {
    pub sanction: Model,
    /// How many other accounts of the page got it.
    pub others: usize,
}

/// `sanctions` in their order, the first of each group standing for its copies.
pub fn folded(sanctions: Vec<Model>) -> Vec<Given> {
    let mut shown: Vec<Given> = Vec::with_capacity(sanctions.len());
    for sanction in sanctions {
        let place = sanction.group_id.as_ref().and_then(|group| {
            let mut given = shown.iter();
            given.position(|given| given.sanction.group_id.as_ref() == Some(group))
        });
        let Some(place) = place else {
            shown.push(Given {
                sanction,
                others: 0,
            });
            continue;
        };
        let given = &mut shown[place];
        given.others += 1;
        // The one it all started from takes the place of the copy met before it.
        if sanction.group_id.as_ref() == Some(&sanction.id) {
            given.sanction = sanction;
        }
    }
    shown
}
