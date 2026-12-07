use std::fmt;

use rusqlite::{Connection, OptionalExtension};

#[derive(Debug)]
pub enum Error {
    /// The request is wrong (empty name, bad range, missing row). Message is shown to the user.
    Invalid(String),
    /// Another process holds the project's lock file.
    Locked(String),
    Db(rusqlite::Error),
    Io(std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Invalid(m) | Error::Locked(m) => f.write_str(m),
            Error::Db(e) => write!(f, "{e}"),
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e)
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub fn invalid<T>(message: &str) -> Result<T> {
    Err(Error::Invalid(message.to_string()))
}

/// Turns a UNIQUE violation into `message`; any other database error passes through.
pub(crate) fn unique_or(err: rusqlite::Error, message: &str) -> Error {
    if err.to_string().to_uppercase().contains("UNIQUE") {
        Error::Invalid(message.to_string())
    } else {
        Error::Db(err)
    }
}

/// Runs a query and maps every row.
pub(crate) fn query_all<T, P: rusqlite::Params>(
    conn: &Connection,
    sql: &str,
    params: P,
    map: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params, map)?;
    let out = rows.collect::<rusqlite::Result<Vec<T>>>()?;
    Ok(out)
}

/// `table` is always a literal from this crate, never user input.
pub(crate) fn row_exists(conn: &Connection, table: &str, id: i64) -> Result<bool> {
    let sql = format!("SELECT 1 FROM {table} WHERE id=?1");
    Ok(conn.query_row(&sql, [id], |_| Ok(())).optional()?.is_some())
}
