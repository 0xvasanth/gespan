//! The databases these records run on. A closed set of our own, so every
//! difference between them is one exhaustive `match` here, never a branch
//! scattered through the store code.
use toasty::db::Capability;

/// Which SQL database a set of records lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// The desktop, one person, tests.
    Sqlite,
    /// A team server.
    Postgres,
}

impl Dialect {
    pub const ALL: [Dialect; 2] = [Dialect::Sqlite, Dialect::Postgres];

    /// The folder under `migrations/<kind>/` that holds this dialect's
    /// migrations. Also the name the migration tool takes.
    pub fn name(self) -> &'static str {
        match self {
            Dialect::Sqlite => "sqlite",
            Dialect::Postgres => "postgres",
        }
    }

    pub fn from_name(name: &str) -> Option<Dialect> {
        Dialect::ALL.into_iter().find(|d| d.name() == name)
    }

    /// What Toasty may generate for this dialect.
    pub fn capability(self) -> &'static Capability {
        match self {
            Dialect::Sqlite => &Capability::SQLITE,
            Dialect::Postgres => &Capability::POSTGRESQL,
        }
    }

    /// Pool settings for this dialect. An in-memory SQLite database lives in
    /// one connection and a file has one writer, so SQLite gets one
    /// connection, as on the desktop. Postgres keeps Toasty's pool.
    pub fn configure_pool(self, builder: &mut toasty::db::Builder) {
        match self {
            Dialect::Sqlite => {
                builder.max_pool_size(1).pool_health_check_interval(None);
            }
            Dialect::Postgres => {}
        }
    }

    /// The dialect a connection URL names: `sqlite:` or `postgres(ql)://`.
    pub fn of_url(url: &str) -> Option<Dialect> {
        let scheme = url.split(':').next()?;
        match scheme {
            "sqlite" => Some(Dialect::Sqlite),
            "postgres" | "postgresql" => Some(Dialect::Postgres),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Dialect;

    #[test]
    fn a_url_names_its_dialect() {
        assert_eq!(Dialect::of_url("sqlite::memory:"), Some(Dialect::Sqlite));
        assert_eq!(Dialect::of_url("sqlite:/tmp/a.db"), Some(Dialect::Sqlite));
        assert_eq!(Dialect::of_url("postgres://h/db"), Some(Dialect::Postgres));
        assert_eq!(
            Dialect::of_url("postgresql://h/db"),
            Some(Dialect::Postgres)
        );
        assert_eq!(Dialect::of_url("mysql://h/db"), None);
    }

    #[test]
    fn names_round_trip() {
        for dialect in Dialect::ALL {
            assert_eq!(Dialect::from_name(dialect.name()), Some(dialect));
        }
    }
}
