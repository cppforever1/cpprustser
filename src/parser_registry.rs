//! In-memory cache of schemas parsed from header paths.

use crate::clang_parser::parse_header_with_clang;
use crate::schema::Schema;
use std::collections::HashMap;

#[derive(Default)]
pub struct ParserRegistry {
    parsed: HashMap<String, Schema>,
}

impl ParserRegistry {
    /// Parses or replaces the schema associated with `header_path`.
    pub fn init(&mut self, header_path: &str) -> Result<&Schema, String> {
        let schema = parse_header_with_clang(header_path)?;
        self.parsed.insert(header_path.to_string(), schema.clone());
        Ok(self.parsed.get(header_path).unwrap())
    }

    /// Returns a previously initialized schema without reparsing the header.
    pub fn get(&self, header_path: &str) -> Option<&Schema> {
        self.parsed.get(header_path)
    }
}
