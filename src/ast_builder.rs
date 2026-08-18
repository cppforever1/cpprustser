//! Compatibility entry point for callers that already have Clang AST JSON.

use crate::schema::Schema;

/// Builds a schema without source-file filtering from an existing AST dump.
pub fn build_schema_from_ast(ast_json: &str) -> Schema {
    Schema::parse_clang_ast_json(ast_json)
}
