//! What the page reads for the tab opened.
use runique::prelude::*;

use super::vision;
use crate::{
    queues::{InviteRequests, Jails, LineageAnswer, Reports},
    vision::{Blocks, Images},
};
use guild_core::access::Own;
use guild_raid_protection::{
    self as raid_protection,
    invites::{invite_lineage, invite_requests},
    jail,
};
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, query_in, read_answer},
    page::member_visit::Visit,
};

/// What waits for the staff, counted on the tabs whichever is opened.
pub(super) struct WaitingAnswers {
    pub(super) reports: Option<Reports>,
    pub(super) requests: Option<InviteRequests>,
    pub(super) jails: Option<Jails>,
}

pub(super) async fn read_waiting(visit: &Visit) -> WaitingAnswers {
    let (reports, requests, jails) = tokio::join!(
        read_answer::<Reports>(async {
            raid_protection::reports::read(
                visit.engine(),
                Own(visit.member.clone()),
                query_in("/raid-protection/reports?status=PENDING")?,
            )
            .await
        }),
        read_answer::<InviteRequests>(invite_requests::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        read_answer::<Jails>(jail::read_members(
            visit.engine(),
            Own(visit.member.clone())
        )),
    );
    WaitingAnswers {
        reports,
        requests,
        jails,
    }
}

/// What only the tab opened shows.
pub(super) struct TabAnswers {
    pub(super) lineage: Option<LineageAnswer>,
    pub(super) overview: Option<vision::Overview>,
    pub(super) blocks: Option<Blocks>,
    pub(super) images: Option<Images>,
}

/// `user`: whose lineage the queues show; `list`: the images the vision opens.
pub(super) async fn read_tab(
    visit: &Visit,
    tab: &str,
    user: &str,
    list: Option<&str>,
) -> TabAnswers {
    let images_path = list.map(|list| format!("/raid-protection/vision/images?list={list}"));
    let is_vision = tab == "vision";
    let (lineage, overview, blocks, images) = tokio::join!(
        async {
            if tab == "queues" && !user.is_empty() {
                read_answer::<LineageAnswer>(async {
                    invite_lineage::read(
                        visit.engine(),
                        Own(visit.member.clone()),
                        path_with("user_id", user)?,
                    )
                    .await
                })
                .await
            } else {
                None
            }
        },
        async {
            if is_vision {
                read_answer::<vision::Overview>(raid_protection::content::vision::read(
                    visit.engine(),
                    Own(visit.member.clone()),
                ))
                .await
            } else {
                None
            }
        },
        async {
            if is_vision {
                read_answer::<Blocks>(async {
                    raid_protection::content::vision::read_blocks(
                        visit.engine(),
                        Own(visit.member.clone()),
                        query_in("/raid-protection/vision/blocks")?,
                    )
                    .await
                })
                .await
            } else {
                None
            }
        },
        async {
            match (&images_path, is_vision) {
                (Some(path), true) => {
                    read_answer::<Images>(async {
                        raid_protection::content::vision::read_images(
                            visit.engine(),
                            Own(visit.member.clone()),
                            query_in(path)?,
                        )
                        .await
                    })
                    .await
                }
                _ => None,
            }
        },
    );
    TabAnswers {
        lineage,
        overview,
        blocks,
        images,
    }
}
