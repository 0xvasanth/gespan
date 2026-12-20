//! Opening a database of any kind on either dialect.
use crate::{DatabaseKind, Dialect, OrmError};

/// Opens `url` (`sqlite::memory:`, `sqlite:<path>` or `postgres://...`) as a
/// `kind` database and applies its migrations and constraints.
pub async fn open<K: DatabaseKind>(kind: K, url: &str) -> Result<toasty::Db, OrmError> {
    let dialect = Dialect::of_url(url).ok_or_else(|| OrmError::UnknownUrl(url.into()))?;
    let mut builder = toasty::Db::builder();
    builder.models(kind.models());
    dialect.configure_pool(&mut builder);
    let db = builder.connect(url).await?;
    kind.migrations(dialect).apply(&db).await?;
    for sql in kind.constraints(dialect) {
        toasty::sql::statement(*sql).exec(&mut db.clone()).await?;
    }
    Ok(db)
}

/// The full schema `kind`'s models make on `dialect`, without a connection.
pub(crate) fn schema<K: DatabaseKind>(
    kind: K,
    dialect: Dialect,
) -> toasty::Result<toasty_core::Schema> {
    let app = toasty_core::schema::app::Schema::from_macro(kind.models())?;
    toasty_core::schema::Builder::default().build(app, dialect.capability())
}
