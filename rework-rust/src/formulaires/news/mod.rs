//! The articles a server publishes, and the channel each category is announced in:
//! `/dashboard/{guild_id}/news`.
mod article_content;
mod category_link;

pub use article_content::ArticleContent;
pub use category_link::CategoryLink;
