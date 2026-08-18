//! Clang-backed C++ schema extraction with a C ABI for JSON serialization.

pub mod ast_builder;
pub mod clang_parser;
pub mod ffi;
pub mod parser_registry;
pub mod schema;

pub use ast_builder::build_schema_from_ast;
pub use schema::Schema;
