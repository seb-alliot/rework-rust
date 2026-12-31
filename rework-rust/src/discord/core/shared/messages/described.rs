//! What an event of the gateway tells, as the requests to Discord describe it.
use runique::prelude::{Serialize, serde_json, tracing};
use serde::de::DeserializeOwned;

pub trait AsDescribed: Serialize {
    /// The member, or the account, as everywhere else; `None` when it can't be read.
    fn as_described<T: DeserializeOwned>(&self) -> Option<T> {
        let described = serde_json::to_value(self).and_then(serde_json::from_value);
        described
            .inspect_err(|error| tracing::error!(%error, "événement illisible"))
            .ok()
    }
}

impl<T: Serialize + ?Sized> AsDescribed for T {}
