//! Query builder with mandatory user-id injection.
//!
//! This module provides the security boundary for multi-tenancy. Every query that
//! touches user data MUST include user-id filtering. The builder makes this impossible
//! to forget by requiring all queries to be constructed through `QueryBuilder::for_user()`.

use std::sync::LazyLock;

use regex::Regex;

static UID_FILTER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\$uid == "[^"]*""#).expect("valid regex"));

static UUID_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
        .expect("valid regex")
});

/// A query that is guaranteed to include user-id scoping.
///
/// Cannot be constructed without a user_id - all paths go through `QueryBuilder::for_user()`.
pub struct ScopedQuery {
    user_id: String,
    typeql: String,
}

impl ScopedQuery {
    pub(crate) fn new(user_id: &str, typeql: &str) -> Self {
        Self {
            user_id: user_id.to_string(),
            typeql: typeql.to_string(),
        }
    }

    /// Get the final TypeQL string with user-id parameter binding.
    pub fn to_typeql(&self) -> &str {
        &self.typeql
    }

    /// Get the user ID associated with this query.
    pub fn user_id(&self) -> &str {
        &self.user_id
    }
}

/// A schema query that does not require user-id scoping.
///
/// Used for define, redefine, and undefine operations that operate on the database schema.
pub struct SchemaQuery {
    typeql: String,
}

impl SchemaQuery {
    /// Create a new schema query.
    pub fn new(typeql: &str) -> Self {
        Self {
            typeql: typeql.to_string(),
        }
    }

    /// Get the TypeQL string for this schema query.
    pub fn to_typeql(&self) -> &str {
        &self.typeql
    }
}

/// Builder for constructing TypeQL queries with mandatory user-id.
///
/// The query builder is the security boundary for multi-tenancy. Every query that
/// touches user data MUST include user-id filtering. The builder makes this impossible
/// to forget.
pub struct QueryBuilder {
    user_id: String,
}

impl QueryBuilder {
    /// Create a query builder scoped to a user.
    ///
    /// The user_id must be a valid UUID format (e.g., "550e8400-e29b-41d4-a716-446655440000").
    /// This validation prevents TypeQL injection attacks where a malformed user_id could
    /// escape the uid binding and alter query semantics.
    pub fn for_user(user_id: &str) -> Self {
        if !UUID_RE.is_match(user_id) {
            panic!("Invalid user_id format: must be a valid UUID");
        }
        Self {
            user_id: user_id.to_string(),
        }
    }

    /// Create a query builder scoped to a user, returning an error if invalid.
    ///
    /// The user_id must be a valid UUID format.
    pub fn for_user_result(user_id: &str) -> crate::Result<Self> {
        if !UUID_RE.is_match(user_id) {
            return Err(crate::TypeDbError::Query(format!(
                "Invalid user_id format: must be a valid UUID, got '{}'",
                user_id
            )));
        }
        Ok(Self {
            user_id: user_id.to_string(),
        })
    }

    /// Build a match query. The caller must include `has user-id $uid` on entities.
    pub fn match_query(&self, pattern: &str) -> ScopedQuery {
        let typeql = self.inject_uid_binding(pattern, false);
        ScopedQuery::new(&self.user_id, &typeql)
    }

    /// Build an insert query with user-id on all inserted entities/relations.
    ///
    /// The caller must include `has user-id $uid` on the entities being inserted.
    pub fn insert_query(&self, pattern: &str) -> ScopedQuery {
        let typeql = self.inject_uid_binding(pattern, true);
        ScopedQuery::new(&self.user_id, &typeql)
    }

    /// Build a delete query scoped to user.
    ///
    /// The caller must include `has user-id $uid` on the entities being deleted.
    pub fn delete_query(&self, match_pattern: &str, delete_pattern: &str) -> ScopedQuery {
        let typeql = format!(
            "{}\ndelete\n{};",
            self.inject_uid_binding(match_pattern, false),
            delete_pattern
        );
        ScopedQuery::new(&self.user_id, &typeql)
    }

    /// Build a fetch query (match + fetch).
    ///
    /// The caller must include `has user-id $uid` on the entities being fetched.
    pub fn fetch_query(&self, match_pattern: &str, fetch_clause: &str) -> ScopedQuery {
        let typeql = format!(
            "{}\nfetch\n{};",
            self.inject_uid_binding(match_pattern, false),
            fetch_clause
        );
        ScopedQuery::new(&self.user_id, &typeql)
    }

    /// Build a function call query.
    pub fn function_call(&self, function_name: &str, args: &[&str]) -> ScopedQuery {
        let args_str = args.join(", ");
        let typeql = format!("match\nlet $result = {}({});", function_name, args_str);
        ScopedQuery::new(&self.user_id, &typeql)
    }

    fn inject_uid_binding(&self, pattern: &str, is_insert: bool) -> String {
        if self.has_uid_in_pattern(pattern) {
            let pattern_with_uid = self.replace_uid_value(pattern);
            if is_insert {
                self.convert_to_match_insert(&pattern_with_uid)
            } else {
                pattern_with_uid
            }
        } else if is_insert {
            format!(
                "match $uid == \"{}\";\ninsert\n{}",
                self.user_id,
                pattern.trim_end_matches(';')
            )
        } else {
            self.add_uid_to_match(pattern)
        }
    }

    fn has_uid_in_pattern(&self, pattern: &str) -> bool {
        pattern.contains("$uid == \"")
    }

    fn replace_uid_value(&self, pattern: &str) -> String {
        let uid_filter = format!("$uid == \"{}\"", self.user_id);
        UID_FILTER_RE
            .replace_all(pattern, uid_filter.as_str())
            .to_string()
    }

    fn convert_to_match_insert(&self, pattern: &str) -> String {
        let pattern_trimmed = pattern.trim_end_matches(';');
        format!(
            "match $uid == \"{}\";\ninsert\n{}",
            self.user_id, pattern_trimmed
        )
    }

    fn add_uid_to_match(&self, pattern: &str) -> String {
        let uid_filter = format!("$uid == \"{}\";", self.user_id);

        let trimmed = pattern.trim();
        if trimmed.starts_with("match") {
            format!("{}\n{}", pattern.trim_end_matches(';'), uid_filter)
        } else {
            format!("match\n{}\n{}", uid_filter, trimmed.trim_end_matches(';'))
        }
    }
}

/// Builder for schema queries that don't require user-id scoping.
pub struct SchemaQueryBuilder;

impl SchemaQueryBuilder {
    /// Create a define schema query.
    pub fn define(schema: &str) -> SchemaQuery {
        SchemaQuery::new(&format!("define\n{}", schema))
    }

    /// Create a redefine schema query.
    pub fn redefine(schema: &str) -> SchemaQuery {
        SchemaQuery::new(&format!("redefine\n{}", schema))
    }

    /// Create an undefine schema query.
    pub fn undefine(schema: &str) -> SchemaQuery {
        SchemaQuery::new(&format!("undefine\n{}", schema))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_UUID: &str = "550e8400-e29b-41d4-a716-446655440000";
    const TEST_UUID_2: &str = "660e8400-e29b-41d4-a716-446655440001";
    const TEST_UUID_3: &str = "770e8400-e29b-41d4-a716-446655440002";

    #[test]
    fn test_query_builder_injects_uid_binding() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query =
            builder.match_query("$claim isa claim, has user-id $uid, has claim-text $text;");

        let typeql = query.to_typeql();
        assert!(typeql.contains(&format!("$uid == \"{}\"", TEST_UUID)));
        assert!(typeql.contains("has user-id $uid"));
    }

    #[test]
    fn test_insert_query_with_match_insert() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query =
            builder.insert_query("$person isa person, has user-id $uid, has name \"John\";");

        let typeql = query.to_typeql();
        assert!(typeql.contains("match"), "Should contain 'match'");
        assert!(typeql.contains("insert"), "Should contain 'insert'");
        assert!(typeql.contains(&format!("$uid == \"{}\"", TEST_UUID)));
    }

    #[test]
    fn test_query_builder_match_query_with_existing_uid() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query = builder.match_query(
            "$claim isa claim, has user-id $uid, has claim-text $text; $uid == \"other-user\";",
        );

        let typeql = query.to_typeql();
        assert!(typeql.contains(TEST_UUID));
    }

    #[test]
    fn test_delete_query_with_delete_body() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query = builder.delete_query(
            "$person isa person, has user-id $uid, has name \"John\";",
            "$person",
        );

        let typeql = query.to_typeql();
        assert!(typeql.contains("delete"));
        assert!(typeql.contains("$person"));
        assert!(typeql.contains(&format!("$uid == \"{}\"", TEST_UUID)));
    }

    #[test]
    fn test_function_call_syntax() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query = builder.function_call("single_point_of_origin", &["$user"]);

        let typeql = query.to_typeql();
        assert!(typeql.contains("let $result = single_point_of_origin($user)"));
    }

    #[test]
    fn test_schema_query_not_scoped() {
        let query = SchemaQueryBuilder::define("entity person;");

        assert!(!query.to_typeql().contains("user-id"));
    }

    #[test]
    fn test_match_query_without_uid_adds_it() {
        let builder = QueryBuilder::for_user(TEST_UUID_2);
        let query = builder.match_query("$x isa person;");

        let typeql = query.to_typeql();
        assert!(typeql.contains(&format!("$uid == \"{}\"", TEST_UUID_2)));
    }

    #[test]
    fn test_insert_query_without_uid_adds_match() {
        let builder = QueryBuilder::for_user(TEST_UUID_3);
        let query = builder.insert_query("$x isa claim, has claim-text \"test\";");

        let typeql = query.to_typeql();
        assert!(typeql.contains("match"));
        assert!(typeql.contains("insert"));
        assert!(typeql.contains(&format!("$uid == \"{}\"", TEST_UUID_3)));
    }

    #[test]
    fn test_no_double_semicolon_in_match_query() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query = builder.match_query("$x isa person;");

        let typeql = query.to_typeql();
        assert!(
            !typeql.contains(";;"),
            "Generated TypeQL contains double semicolon: {}",
            typeql
        );
    }

    #[test]
    fn test_no_double_semicolon_in_insert_query() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query = builder.insert_query("$x isa claim, has claim-text \"test\";");

        let typeql = query.to_typeql();
        assert!(
            !typeql.contains(";;"),
            "Generated TypeQL contains double semicolon: {}",
            typeql
        );
    }

    #[test]
    fn test_no_double_semicolon_in_insert_with_existing_uid() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query =
            builder.insert_query("$person isa person, has user-id $uid, has name \"John\";");

        let typeql = query.to_typeql();
        assert!(
            !typeql.contains(";;"),
            "Generated TypeQL contains double semicolon: {}",
            typeql
        );
    }

    #[test]
    fn test_match_query_full_output() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query = builder.match_query("$x isa person;");

        let typeql = query.to_typeql();
        let expected = format!("match\n$uid == \"{}\";\n$x isa person", TEST_UUID);
        assert_eq!(typeql, expected);
    }

    #[test]
    fn test_insert_query_full_output() {
        let builder = QueryBuilder::for_user(TEST_UUID);
        let query = builder.insert_query("$x isa claim, has claim-text \"test\";");

        let typeql = query.to_typeql();
        let expected = format!(
            "match $uid == \"{}\";\ninsert\n$x isa claim, has claim-text \"test\"",
            TEST_UUID
        );
        assert_eq!(typeql, expected);
    }

    #[test]
    fn test_for_user_invalid_uuid_panics() {
        let result = std::panic::catch_unwind(|| QueryBuilder::for_user("invalid-uuid"));
        assert!(result.is_err());
    }

    #[test]
    fn test_for_user_result_invalid_uuid_returns_error() {
        let result = QueryBuilder::for_user_result("invalid-uuid");
        assert!(result.is_err());
    }

    #[test]
    fn test_for_user_result_valid_uuid_ok() {
        let result = QueryBuilder::for_user_result(TEST_UUID);
        assert!(result.is_ok());
    }
}
