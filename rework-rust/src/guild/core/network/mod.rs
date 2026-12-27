//! Networks of servers: founding one, joining it, leaving it. Whose data each
//! server then uses is `common::database::data_server`.
pub mod founding;
pub mod leaving;

pub use base_database::data_server::{data_server, data_servers, forget_data_server, known_server};
