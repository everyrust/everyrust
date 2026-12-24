//! Finds mistakes that the platforms would treat differently, before anything runs.

/// Why `sql` can't run, if it can't.
pub fn mistake(sql: &str) -> Option<&'static str> {
    let start = skip_space(sql);
    if skip_space(start.trim_start_matches(';')).is_empty() {
        return Some("there is no SQL in the statement");
    }
    let mut words = start.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    let mut word = || {
        words
            .by_ref()
            .find(|word| !word.is_empty())
            .unwrap_or_default()
            .to_ascii_uppercase()
    };
    match word().as_str() {
        "BEGIN" | "COMMIT" | "END" | "ROLLBACK" | "SAVEPOINT" | "RELEASE" => {
            return Some("use Database::transaction, and not SQL, for a transaction");
        }
        "CREATE" => {
            let next = word();
            let is_temporary = matches!(next.as_str(), "TEMP" | "TEMPORARY");
            // A trigger has statements inside.
            if next == "TRIGGER" || is_temporary && word() == "TRIGGER" {
                return None;
            }
        }
        _ => {}
    }
    let after = after_statement(start);
    let after = skip_space(after);
    (!after.is_empty()).then_some("there is more than one statement in the SQL")
}

/// Without the spaces and comments at the start.
fn skip_space(mut sql: &str) -> &str {
    loop {
        sql = sql.trim_start();
        sql = if let Some(comment) = sql.strip_prefix("--") {
            comment.split_once('\n').map_or("", |(_, rest)| rest)
        } else if let Some(comment) = sql.strip_prefix("/*") {
            comment.split_once("*/").map_or("", |(_, rest)| rest)
        } else {
            return sql;
        }
    }
}

/// What is after the first `;` that is not in a text, a name or a comment.
fn after_statement(mut sql: &str) -> &str {
    while let Some(at) = sql.find([';', '\'', '"', '`', '[', '-', '/']) {
        let (first, rest) = sql[at..].split_at(1);
        sql = match first {
            ";" => return rest,
            "-" | "/" => {
                let after = skip_space(&sql[at..]);
                // Only a minus or a division.
                if after.len() == sql.len() - at {
                    rest
                } else {
                    after
                }
            }
            // A doubled quote ends one text and starts another, which gives the same end.
            quote => {
                let end = if quote == "[" { "]" } else { quote };
                rest.split_once(end).map_or("", |(_, rest)| rest)
            }
        };
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::mistake;

    #[test]
    fn one_statement_is_fine() {
        for sql in [
            "SELECT 1",
            "  select 1 ; ",
            "SELECT ';', \"a;b\", `;`, [;] FROM t; -- the end; really",
            "SELECT 'it''s; fine' -- ; not here\n, 2 /* ; */",
            "SELECT 4 - 2 / 1;",
            "-- first\nCREATE TRIGGER t AFTER INSERT ON a BEGIN DELETE FROM b; DELETE FROM c; END;",
            "CREATE TEMP TRIGGER t AFTER INSERT ON a BEGIN DELETE FROM b; END",
            "CREATE TABLE trigger_log (id INTEGER)",
        ] {
            assert_eq!(mistake(sql), None, "{sql}");
        }
    }

    #[test]
    fn mistakes_are_found() {
        for (sql, part) in [
            ("", "no SQL"),
            (" ; -- nothing", "no SQL"),
            ("-- nothing", "no SQL"),
            ("DELETE FROM a; DELETE FROM b", "more than one"),
            ("SELECT 'a'; SELECT 2;", "more than one"),
            ("CREATE TABLE a (b); CREATE TABLE c (d)", "more than one"),
            ("commit", "Database::transaction"),
            ("BEGIN IMMEDIATE", "Database::transaction"),
        ] {
            let found = mistake(sql).unwrap_or_else(|| panic!("{sql}"));
            assert!(found.contains(part), "{sql}: {found}");
        }
    }
}
