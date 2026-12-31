//! What an event of the gateway tells, as the requests to Discord describe it.
use runique::prelude::{Serialize, serde_json, tracing};
use serde::de::DeserializeOwned;
use twilight_model::channel::Attachment;

use base_discord::requests::attached_files::DistantFile;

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

/// A file of a message, to be sent again elsewhere.
pub trait DescribedFile {
    fn distant(&self) -> DistantFile;
}

impl DescribedFile for Attachment {
    fn distant(&self) -> DistantFile {
        DistantFile {
            name: self.filename.clone(),
            url: self.url.clone(),
            size: self.size,
        }
    }
}
