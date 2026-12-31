//! The dashboards served on their server's own domain: which ones, what may be asked
//! there, and all of them as Traefik reads them.
mod gate;
mod routes;
mod served;
mod traefik;

pub use gate::check_host;
pub use routes::routes;
pub use served::{keep_read, refresh};
