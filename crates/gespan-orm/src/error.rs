/// Why a database could not be opened.
#[derive(Debug, thiserror::Error)]
pub enum OrmError {
    #[error("not a sqlite: or postgres:// URL: {0}")]
    UnknownUrl(String),
    #[error("database: {0}")]
    Database(#[from] toasty::Error),
}
