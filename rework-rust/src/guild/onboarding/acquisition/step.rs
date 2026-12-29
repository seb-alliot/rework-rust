//! The steps a server takes, from adding the bot to paying: their name in the journal,
//! and what is said of them there.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use base_writing::format::{iso_date, strings_in};

pub enum Step {
    DashboardOpened,
    SetupStarted {
        step: String,
    },
    SetupAdvanced {
        step: String,
        from: Option<String>,
    },
    SetupBack {
        step: String,
        from: Option<String>,
    },
    SetupCompleted {
        reason: String,
        server_kind: Option<String>,
        tracks: Vec<String>,
    },
    GiftRedeemed {
        plan: &'static str,
        months: u32,
        reason: String,
    },
    /// A code gave the server its access.
    CodeActivated {
        access_type: String,
        duration_minutes: Option<i32>,
    },
    /// The page where the subscription is paid was opened.
    CheckoutStarted {
        bought: Bought,
        trial_reserved: bool,
        referral_code: Option<String>,
        session_id: String,
    },
    TrialReserved(Bought),
    /// That page was left without paying.
    CheckoutAbandoned {
        plan: Option<String>,
        interval: Option<String>,
    },
    TrialStarted {
        bought: Bought,
        ends_at: Option<NaiveDateTime>,
    },
    TrialConverted(Bought),
    PlanChanged {
        bought: Bought,
        from: &'static str,
        is_upgrade: bool,
    },
    CancelScheduled {
        plan: &'static str,
    },
    CancelReverted {
        plan: &'static str,
    },
    SubscriptionEnded {
        /// `VOLUNTARY` or `PAYMENT_FAILED`.
        why: &'static str,
    },
    Paid(Payment),
    PaymentFailed {
        amount_cents: i64,
        attempt: Option<i64>,
    },
}

/// What is paid for: the plan, and `month` or `year`.
#[derive(Clone, Copy)]
pub struct Bought {
    pub plan: &'static str,
    pub interval: Option<&'static str>,
}

/// An invoice paid.
pub struct Payment {
    pub is_first: bool,
    pub amount_cents: i32,
    /// What it brings each month.
    pub monthly_cents: i32,
    pub bought: Bought,
    pub invoice_id: String,
    pub paid_at: Option<NaiveDateTime>,
}

impl Step {
    /// The end of the setup, with what its `state` tells of the server: the
    /// kind of community, and what it came for.
    pub fn completed(reason: impl Into<String>, state: &Value) -> Self {
        Self::SetupCompleted {
            reason: reason.into(),
            server_kind: state["kind"].as_str().map(str::to_string),
            tracks: strings_in(&state["tracks"]).map(str::to_string).collect(),
        }
    }

    /// When it happened, for one told afterwards.
    pub(super) fn happened_at(&self) -> Option<NaiveDateTime> {
        match self {
            Self::Paid(payment) => payment.paid_at,
            _ => None,
        }
    }

    /// Whether it says something of how far the server went: the others are only
    /// written in the journal.
    pub(super) fn moves(&self) -> bool {
        !matches!(
            self,
            Self::SetupBack { .. }
                | Self::TrialReserved(_)
                | Self::CancelScheduled { .. }
                | Self::CancelReverted { .. }
                | Self::PaymentFailed { .. }
        )
    }

    /// Its name in the journal, and what is said of it.
    pub(super) fn told(&self) -> (&'static str, Option<Value>) {
        let (name, said) = match self {
            Self::DashboardOpened => return ("dashboard_first_open", None),
            Self::SetupStarted { step } => ("onboarding_started", json!({ "step": step })),
            Self::SetupAdvanced { step, from } => {
                ("onboarding_step", json!({ "step": step, "from": from }))
            }
            Self::SetupBack { step, from } => {
                ("onboarding_back", json!({ "step": step, "from": from }))
            }
            Self::SetupCompleted {
                reason,
                server_kind,
                tracks,
            } => (
                "onboarding_completed",
                json!({ "reason": reason, "serverKind": server_kind, "tracks": tracks }),
            ),
            Self::GiftRedeemed {
                plan,
                months,
                reason,
            } => (
                "gift_redeemed",
                json!({ "plan": plan, "months": months, "reason": reason }),
            ),
            Self::CodeActivated {
                access_type,
                duration_minutes,
            } => (
                "code_activated",
                json!({
                    "origin": "CODE",
                    "accessType": access_type,
                    "durationMinutes": duration_minutes,
                }),
            ),
            Self::CheckoutStarted {
                bought: Bought { plan, interval },
                trial_reserved,
                referral_code,
                session_id,
            } => (
                "checkout_started",
                json!({
                    "plan": plan,
                    "interval": interval,
                    "trialReserved": trial_reserved,
                    "referralCode": referral_code,
                    "sessionId": session_id,
                }),
            ),
            Self::TrialReserved(bought) => ("trial_reserved", bought.told()),
            Self::CheckoutAbandoned { plan, interval } => (
                "checkout_abandoned",
                json!({ "plan": plan, "interval": interval }),
            ),
            Self::TrialStarted {
                bought: Bought { plan, interval },
                ends_at,
            } => (
                "trial_started",
                json!({
                    "plan": plan,
                    "interval": interval,
                    "trialEndsAt": ends_at.as_ref().map(iso_date),
                }),
            ),
            Self::TrialConverted(bought) => ("trial_converted", bought.told()),
            Self::PlanChanged {
                bought: Bought { plan, interval },
                from,
                is_upgrade,
            } => (
                if *is_upgrade {
                    "plan_upgraded"
                } else {
                    "plan_downgraded"
                },
                json!({ "plan": plan, "from": from, "interval": interval }),
            ),
            Self::CancelScheduled { plan } => ("cancel_scheduled", json!({ "plan": plan })),
            Self::CancelReverted { plan } => ("cancel_reverted", json!({ "plan": plan })),
            Self::SubscriptionEnded { why } => {
                ("subscription_ended", json!({ "churnReason": why }))
            }
            Self::Paid(payment) => (
                if payment.is_first {
                    "first_payment"
                } else {
                    "payment"
                },
                json!({
                    "amountCents": payment.amount_cents,
                    "mrrCents": payment.monthly_cents,
                    "plan": payment.bought.plan,
                    "interval": payment.bought.interval,
                    "invoiceId": payment.invoice_id,
                }),
            ),
            Self::PaymentFailed {
                amount_cents,
                attempt,
            } => (
                "payment_failed",
                json!({ "amountCents": amount_cents, "attempt": attempt }),
            ),
        };
        (name, Some(said))
    }
}

impl Bought {
    fn told(&self) -> Value {
        json!({ "plan": self.plan, "interval": self.interval })
    }
}
