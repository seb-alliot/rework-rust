//! What one member bought.
use runique::prelude::{serde_json::json, *};

use super::{
    SalesReader,
    bot_answers::{Purchase, Sheet},
};
use base::common::writing::format::is_discord_id;
use guild_lotteries::member_purchases;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_of, read_answer},
    writing::translated_texts::{day_and_time, number, text, text_with},
};

/// What a member bought.
#[derive(Default, Serialize)]
pub(super) struct Lookup {
    sheet: Option<MemberSheet>,
    /// What went wrong, or that there is nothing.
    message: Option<String>,
}

#[derive(Serialize)]
struct MemberSheet {
    title: String,
    purchases: Vec<PurchaseRow>,
}

#[derive(Serialize)]
struct PurchaseRow {
    date: String,
    offer: String,
    status: String,
    tone: &'static str,
    is_refunded: bool,
}

impl SalesReader<'_> {
    pub(super) async fn lookup(&self, member: &str) -> Lookup {
        if !is_discord_id(member) {
            return Lookup::default();
        }
        match self.sheet(member).await {
            Ok(sheet) => Lookup {
                sheet: Some(sheet),
                message: None,
            },
            Err(message) => Lookup {
                sheet: None,
                message: Some(text(message)),
            },
        }
    }

    /// The name of the message to show when there is nothing to list.
    async fn sheet(&self, id: &str) -> Result<MemberSheet, &'static str> {
        let sheet = read_answer::<Sheet>(async {
            let buyer = path_of(json!({
                "lottery_id": self.lottery.id,
                "user_id": id,
            }))?;
            member_purchases::read(self.visit.engine(), self.visit.member.clone(), buyer).await
        });
        let sheet = sheet.await.ok_or("lot_member_error")?;
        if sheet.tickets == 0 && sheet.purchases.is_empty() {
            return Err("lot_member_none");
        }
        Ok(MemberSheet {
            title: text_with("lot_member_tickets", &[("tickets", &number(sheet.tickets))]),
            purchases: sheet
                .purchases
                .iter()
                .map(|purchase| self.purchase(purchase))
                .collect(),
        })
    }

    fn purchase(&self, purchase: &Purchase) -> PurchaseRow {
        let (status, tone) = match purchase.status.as_str() {
            "PAID" => ("lot_member_status_paid", "success"),
            "PENDING" => ("lot_member_status_pending", "warning"),
            _ => ("lot_member_status_rejected", "danger"),
        };
        PurchaseRow {
            date: day_and_time(&purchase.created_at, &self.zone),
            offer: match &purchase.offer {
                Some(offer) => self.labels.offer(offer),
                None => text_with(
                    "lot_member_offer_unreadable",
                    &[("tickets", &number(purchase.tickets))],
                ),
            },
            status: text(status),
            tone,
            is_refunded: purchase.refunded,
        }
    }
}
