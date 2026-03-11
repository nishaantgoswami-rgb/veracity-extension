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

    pub fn to_typeql(&self) -> &str {
        &self.typeql
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }
}

pub struct SchemaQuery {
    typeql: String,
}

impl SchemaQuery {
    pub fn new(typeql: &str) -> Self {
        Self {
            typeql: typeql.to_string(),
        }
    }

    pub fn to_typeql(&self) -> &str {
        &self.typeql
    }
}

pub struct QueryBuilder {
    user_id: String,
}

impl QueryBuilder {
    pub fn for_user(user_id: &str) -> Self {
        Self {
            user_id: user_id.to_string(),
        }
    }

    pub fn match_query(&self, pattern: &str) -> ScopedQuery {
        let typeql = self.inject_user_filter(pattern, false);
        ScopedQuery::new(&self.user_id, &typeql)
    }

    pub fn insert_query(&self, pattern: &str) -> ScopedQuery {
        let typeql = self.inject_user_filter(pattern, true);
        ScopedQuery::new(&self.user_id, &typeql)
    }

    pub fn delete_query(&self, match_pattern: &str, delete_pattern: &str) -> ScopedQuery {
        let typeql = format!(
            "{}\ndelete\n{};",
            self.add_user_filter_to_match(match_pattern),
            delete_pattern
        );
        ScopedQuery::new(&self.user_id, &typeql)
    }

    pub fn fetch_query(&self, match_pattern: &str, fetch_clause: &str) -> ScopedQuery {
        let typeql = format!(
            "{}\nfetch\n{};",
            self.add_user_filter_to_match(match_pattern),
            fetch_clause
        );
        ScopedQuery::new(&self.user_id, &typeql)
    }

    pub fn function_call(&self, function_name: &str, args: &[&str]) -> ScopedQuery {
        let args_str = args.join(", ");
        let typeql = format!("match\nlet $result = {}({});", function_name, args_str);
        ScopedQuery::new(&self.user_id, &typeql)
    }

    fn inject_user_filter(&self, pattern: &str, is_insert: bool) -> String {
        if self.has_user_filter(pattern) {
            let pattern_with_user = self.replace_user_filter(pattern);
            if is_insert {
                self.convert_to_match_insert(&pattern_with_user)
            } else {
                pattern_with_user
            }
        } else if is_insert {
            self.add_user_filter_to_match(pattern) + "\ninsert\n" + pattern + ";"
        } else {
            self.add_user_filter_to_match(pattern)
        }
    }

    fn replace_user_filter(&self, pattern: &str) -> String {
        let user_id_filter = format!("$uid == \"{}\"", self.user_id);
        let re_pattern = regex::Regex::new(r#"\$uid == "[^"]*""#).unwrap();
        re_pattern
            .replace_all(pattern, user_id_filter.as_str())
            .to_string()
    }

    fn has_user_filter(&self, pattern: &str) -> bool {
        let user_pattern = "$user isa user";
        let user_var_pattern = "$user isa user,";

        pattern.contains(user_pattern) || pattern.contains(user_var_pattern)
    }

    fn convert_to_match_insert(&self, pattern: &str) -> String {
        let user_filter = "$user isa user, has user-id $uid; $uid == \"";
        if pattern.contains(user_filter) {
            return pattern.to_string();
        }

        format!(
            "match $user isa user, has user-id $uid; $uid == \"{}\";\ninsert\n{};",
            self.user_id, pattern
        )
    }

    fn add_user_filter_to_match(&self, pattern: &str) -> String {
        let user_filter = format!(
            "$user isa user, has user-id $uid; $uid == \"{}\";",
            self.user_id
        );

        let trimmed = pattern.trim();
        if trimmed.starts_with("match") {
            format!("{}\n{}", pattern.trim_end_matches(';'), user_filter)
        } else {
            format!("match\n{}\n{};", user_filter, trimmed)
        }
    }
}

pub struct SchemaQueryBuilder;

impl SchemaQueryBuilder {
    pub fn define(schema: &str) -> SchemaQuery {
        SchemaQuery::new(&format!("define\n{}", schema))
    }

    pub fn redefine(schema: &str) -> SchemaQuery {
        SchemaQuery::new(&format!("redefine\n{}", schema))
    }

    pub fn undefine(schema: &str) -> SchemaQuery {
        SchemaQuery::new(&format!("undefine\n{}", schema))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_query_builder_injects_user_filter() {
        let builder = QueryBuilder::for_user("user-123");
        let query = builder.match_query("$x isa person;");

        assert!(query.to_typeql().contains("user-id $uid"));
        assert!(query.to_typeql().contains("$uid == \"user-123\""));
    }

    #[test]
    fn test_insert_query_with_match_insert() {
        let builder = QueryBuilder::for_user("user-123");
        let query = builder.insert_query("$person isa person, has name \"John\";");

        let typeql = query.to_typeql();
        assert!(typeql.contains("match"), "Should contain 'match'");
        assert!(typeql.contains("insert"), "Should contain 'insert'");
        assert!(typeql.contains("user-id $uid"));
    }

    #[test]
    fn test_query_builder_match_query_with_existing_user() {
        let builder = QueryBuilder::for_user("user-123");
        let query = builder.match_query(
            "$user isa user, has user-id $uid; $uid == \"other-user\"; $x isa person;",
        );

        let typeql = query.to_typeql();
        assert!(typeql.contains("user-123"));
    }

    #[test]
    fn test_delete_query_with_delete_body() {
        let builder = QueryBuilder::for_user("user-123");
        let query = builder.delete_query("$person isa person, has name \"John\";", "$person");

        let typeql = query.to_typeql();
        assert!(typeql.contains("delete"));
        assert!(typeql.contains("$person"));
    }

    #[test]
    fn test_function_call_syntax() {
        let builder = QueryBuilder::for_user("user-123");
        let query = builder.function_call("single_point_of_origin", &["$user"]);

        let typeql = query.to_typeql();
        assert!(typeql.contains("let $result = single_point_of_origin($user)"));
    }

    #[test]
    fn test_schema_query_not_scoped() {
        let query = SchemaQueryBuilder::define("entity person;");

        assert!(!query.to_typeql().contains("user-id"));
    }
}
