//! `POST /api/public/funnel`: what Kotbo's website saw of a visitor
//! (`guild::onboarding::landing_funnel::record_visit_step`). `referrer` and `path` go in the
//! JSON of `metadata`.
use runique::prelude::*;

use entities_measures::acquisition_event;

#[form(schema = acquisition_event, fields = [step, visitor_id, source, campaign, content])]
pub struct VisitorStep;

impl RuniqueForm for VisitorStep {}
