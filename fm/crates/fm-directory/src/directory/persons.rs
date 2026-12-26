use fm_host::{
    db::{decode_one, stmt, Db, DbError, Stmt},
    params,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub kind: String,
    pub handle: Option<String>,
    pub display_name: String,
    pub created_at: u64,
    pub disabled_at: Option<u64>,
}

const COLUMNS: &str = "id, kind, handle, display_name, created_at, disabled_at";

/// Names shown to others: no control characters or angle brackets, at most 60 UTF-16 units.
pub fn clean_name(name: &str, fallback: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control() && !matches!(c, '<' | '>')).collect();
    let mut units = 0;
    let cut: String = kept
        .trim()
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 60
        })
        .collect();
    if cut.is_empty() {
        fallback.to_string()
    } else {
        cut
    }
}

pub async fn get<D: Db>(db: &D, id: &str) -> Result<Option<Person>, DbError> {
    decode_one(db.first(&stmt(format!("SELECT {COLUMNS} FROM persons WHERE id = ?"), params![id])).await?)
}

fn by_handle_stmt(handle: &str) -> Stmt {
    stmt(format!("SELECT {COLUMNS} FROM persons WHERE handle = ?"), params![handle])
}

pub async fn by_handle<D: Db>(db: &D, handle: &str) -> Result<Option<Person>, DbError> {
    decode_one(db.first(&by_handle_stmt(handle)).await?)
}

/// The person behind a session token, whether or not the session still holds.
pub fn by_token_stmt(token_hash: &str) -> Stmt {
    stmt(format!("SELECT {COLUMNS} FROM persons WHERE id = (SELECT person_id FROM sessions WHERE token_hash = ?)"), params![token_hash])
}

pub fn insert_stmt(person: &Person) -> Stmt {
    stmt(
        "INSERT INTO persons (id, kind, handle, display_name, created_at) VALUES (?, ?, ?, ?, ?)",
        params![person.id.as_str(), person.kind.as_str(), person.handle.clone(), person.display_name.as_str(), person.created_at],
    )
}

pub fn is_unique_violation(e: &DbError) -> bool {
    e.message.to_lowercase().contains("unique")
}

pub async fn rename<D: Db>(db: &D, id: &str, name: &str) -> Result<(), DbError> {
    db.batch(&[stmt("UPDATE persons SET display_name = ? WHERE id = ?", params![name, id])]).await.map(|_| ())
}

pub async fn disable<D: Db>(db: &D, id: &str, at: u64) -> Result<(), DbError> {
    db.batch(&[stmt("UPDATE persons SET disabled_at = COALESCE(disabled_at, ?) WHERE id = ?", params![at, id])]).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  <b>Anna</b>\u{7}  ", "Gast"), "bAnna/b");
        assert_eq!(clean_name("   ", "Gast"), "Gast");
        assert_eq!(clean_name(&"😀".repeat(40), "Gast").chars().count(), 30);
    }
}
