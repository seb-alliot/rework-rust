//! What this server keeps in its own memory to spare Discord and the database: gone when it stops, unknown
//! to the bot. What is kept in Redis is in `base_redis`.
pub mod discord_refusals;
pub mod menu_messages;
pub mod short_memory;
pub mod ticket_agents;
pub mod wellbeing_team;
