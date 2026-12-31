//! What is read of the objects of Stripe.
use runique::prelude::*;

/// Another object: its identifier, or the whole of it.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Reference {
    Id(String),
    Whole { id: String },
}

impl Reference {
    pub fn id(&self) -> &str {
        match self {
            Self::Id(id) | Self::Whole { id } => id,
        }
    }
}

#[derive(Deserialize)]
pub struct PortalSession {
    pub url: String,
}

/// A subscription, read with the means of payment it is charged on.
#[derive(Deserialize)]
pub struct ChargedSubscription {
    default_payment_method: Option<PaymentMethod>,
    customer: Option<Customer>,
}

#[derive(Deserialize)]
struct Customer {
    invoice_settings: Option<InvoiceSettings>,
}

#[derive(Deserialize)]
struct InvoiceSettings {
    default_payment_method: Option<PaymentMethod>,
}

#[derive(Deserialize)]
struct PaymentMethod {
    card: Option<PaymentCard>,
}

#[derive(Deserialize)]
pub struct PaymentCard {
    pub brand: String,
    pub last4: String,
    pub exp_month: u32,
    pub exp_year: i32,
}

impl ChargedSubscription {
    /// What `card` needs in full.
    pub const EXPANDED: [&'static str; 2] = [
        "default_payment_method",
        "customer.invoice_settings.default_payment_method",
    ];

    /// The card that will be charged: the subscription's own, else the customer's.
    pub fn card(self) -> Option<PaymentCard> {
        let of_customer = |customer: Customer| customer.invoice_settings?.default_payment_method;
        let method = self
            .default_payment_method
            .or_else(|| self.customer.and_then(of_customer))?;
        method.card
    }
}

/// A subscription, read with its last invoice.
#[derive(Deserialize)]
pub struct InvoicedSubscription {
    pub latest_invoice: Option<Invoice>,
}

impl InvoicedSubscription {
    pub const EXPANDED: [&'static str; 1] = ["latest_invoice.payments"];
}

#[derive(Deserialize)]
pub struct Invoice {
    pub status: Option<String>,
    /// Where it is paid, on a page of Stripe.
    pub hosted_invoice_url: Option<String>,
    payments: Option<Payments>,
}

#[derive(Deserialize)]
struct Payments {
    data: Vec<InvoicePayment>,
}

#[derive(Deserialize)]
struct InvoicePayment {
    payment: Payment,
}

#[derive(Deserialize)]
struct Payment {
    payment_intent: Option<Reference>,
}

impl Invoice {
    /// The last attempt to pay it.
    pub fn last_attempt(&self) -> Option<&str> {
        let last = self.payments.as_ref()?.data.last()?;
        last.payment.payment_intent.as_ref().map(Reference::id)
    }
}

#[derive(Deserialize)]
pub struct PaymentIntent {
    pub last_payment_error: Option<PaymentError>,
}

#[derive(Deserialize)]
pub struct PaymentError {
    code: Option<String>,
    decline_code: Option<String>,
}

impl PaymentError {
    /// The bank's own reason, else Stripe's.
    pub fn why(self) -> Option<String> {
        self.decline_code.or(self.code)
    }
}
