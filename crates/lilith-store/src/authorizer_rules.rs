//! The plugin wall's rules (card W1-16): what one authorizer callback may do under a wall
//! for plugin prefix `prefix`. Shared by the runtime wall and the migration wall.

use rusqlite::hooks::{AuthAction, AuthContext};

/// SQL functions a walled statement may call (lower case; operators `->`/`->>` too).
/// FTS5's `bm25`/`highlight`/`snippet` (review F7) only read the index they are given,
/// which the statement must already be allowed to read (an own table).
#[rustfmt::skip]
pub const FUNCTIONS: &[&str] = &[
    "abs", "avg", "bm25", "char", "coalesce", "count", "date", "datetime", "format", "glob", "group_concat",
    "hex", "highlight", "ifnull", "iif", "instr", "json", "json_array", "json_extract", "json_group_array",
    "json_group_object", "json_object", "json_valid", "julianday", "length", "like", "lower",
    "ltrim", "max", "min", "nullif", "printf", "quote", "random", "replace", "round", "rtrim",
    "snippet", "string_agg", "strftime", "substr", "substring", "sum", "time", "total", "trim", "typeof",
    "unicode", "unixepoch", "upper", "->", "->>",
];

/// The wall's verdict for one authorizer callback.
pub fn decide(prefix: &str, ctx: &AuthContext<'_>) -> std::result::Result<(), String> {
    match ctx.action {
        AuthAction::Select | AuthAction::Recursive => Ok(()),
        AuthAction::Read { table_name, .. }
        | AuthAction::Insert { table_name }
        | AuthAction::Update { table_name, .. }
        | AuthAction::Delete { table_name } => own(prefix, table_name, ctx.database_name),
        AuthAction::Function { function_name } => {
            let f = function_name.to_ascii_lowercase();
            match FUNCTIONS.contains(&f.as_str()) {
                true => Ok(()),
                false => Err(format!("function {f} is not allowed")),
            }
        }
        // FTS5 reads this read-only counter per query (W7-01); never with a value (F5).
        AuthAction::Pragma {
            pragma_name,
            pragma_value,
        } => match pragma_name {
            "data_version" if pragma_value.is_none() => Ok(()),
            n => Err(format!("PRAGMA {n}")),
        },
        AuthAction::Attach { .. } => Err("ATTACH is not allowed".into()),
        other => Err(format!("{other:?} is not allowed")),
    }
}

pub(crate) fn own(prefix: &str, table: &str, db: Option<&str>) -> std::result::Result<(), String> {
    if db.is_some_and(|d| d != "main") {
        return Err(format!(
            "{table} in schema {} is not allowed",
            db.unwrap_or("")
        ));
    }
    let t = table.to_ascii_lowercase();
    if t.starts_with("sqlite_") || !t.starts_with(&prefix.to_ascii_lowercase()) {
        return Err(format!("{table} is not an own table (prefix {prefix})"));
    }
    Ok(())
}
