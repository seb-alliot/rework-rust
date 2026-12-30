//! Networks of servers: founding one, joining it, leaving it. Whose data each
//! server then uses is `common::database::data_server`.
pub mod founding;
pub mod leaving;
pub mod reading;

pub use base_database::data_server::{
    data_server, data_server_of, data_servers, data_servers_of, forget_data_server, known_server,
};

/// The role of the server that leads the network.
const PRIMARY: &str = "PRIMARY";
