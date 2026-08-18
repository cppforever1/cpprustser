//! Serialization-oriented projection of declarations from Clang AST JSON.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub ty: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_ty: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_bitfield: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseDef {
    pub ty: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_virtual: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructDef {
    pub name: String,
    #[serde(default = "default_record_kind")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bases: Vec<BaseDef>,
    pub fields: Vec<FieldDef>,
}

fn default_record_kind() -> String {
    "struct".to_string()
}

/// Extracts the element type of a supported sequence container, if the type is one.
fn sequence_element_type(raw_type: &str) -> Option<String> {
    let ty = raw_type.trim().trim_end_matches(['&', '*', ' ']).trim();
    let ty = ty.strip_prefix("const ").unwrap_or(ty).trim();

    let open = ty.find('<')?;
    let close = ty.rfind('>')?;
    if close < open {
        return None;
    }

    let head = ty[..open].trim();
    let head = head.rsplit("::").next().unwrap_or(head);
    if !matches!(
        head,
        "vector" | "list" | "deque" | "set" | "unordered_set" | "array"
    ) {
        return None;
    }

    let inner = &ty[open + 1..close];
    let mut depth = 0i32;
    let mut end = inner.len();
    for (index, character) in inner.char_indices() {
        match character {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => {
                end = index;
                break;
            }
            _ => {}
        }
    }

    Some(inner[..end].trim().to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnumMember {
    pub name: String,
    pub value: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnumDef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlying_type: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scoped: bool,
    pub members: Vec<EnumMember>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypeAliasDef {
    pub name: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schema {
    pub structs: HashMap<String, StructDef>,
    pub enums: HashMap<String, EnumDef>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub aliases: HashMap<String, TypeAliasDef>,
}

impl Schema {
    /// Parses a small declaration subset directly from text.
    ///
    /// This helper is retained for lightweight tests. Runtime header parsing must
    /// use `clang_parser::parse_header_with_clang` for actual C++20 support.
    pub fn parse_header(text: &str) -> Self {
        let mut structs: HashMap<String, StructDef> = HashMap::new();
        let mut enums: HashMap<String, EnumDef> = HashMap::new();
        let aliases = HashMap::new();

        let struct_re =
            Regex::new(r"(?s)struct\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{\s*(.*?)\s*\}\s*;").unwrap();
        for caps in struct_re.captures_iter(text) {
            let name = caps.get(1).unwrap().as_str().to_string();
            let body = caps.get(2).unwrap().as_str();
            let mut fields = Vec::new();

            for entry in body.split(';') {
                let item = entry.trim();
                if item.is_empty() || item.starts_with("//") || item.starts_with("/*") {
                    continue;
                }

                let parts: Vec<&str> = item.split_whitespace().collect();
                if parts.len() < 2 {
                    continue;
                }

                let field_name = *parts.last().unwrap();
                let ty = parts[..parts.len() - 1].join(" ");
                fields.push(FieldDef {
                    name: field_name.to_string(),
                    ty,
                    canonical_ty: None,
                    is_bitfield: false,
                });
            }

            structs.insert(
                name.clone(),
                StructDef {
                    name,
                    kind: default_record_kind(),
                    bases: Vec::new(),
                    fields,
                },
            );
        }

        let enum_re =
            Regex::new(r"(?s)enum\s+(?:class\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*\{\s*(.*?)\s*\}\s*;")
                .unwrap();
        for caps in enum_re.captures_iter(text) {
            let name = caps.get(1).unwrap().as_str().to_string();
            let body = caps.get(2).unwrap().as_str();
            let mut members = Vec::new();

            for item in body.split(',') {
                let item = item.trim();
                if item.is_empty() {
                    continue;
                }

                let (member_name, value) = match item.split_once('=') {
                    Some((lhs, rhs)) => (lhs.trim(), Some(rhs.trim())),
                    None => (item, None),
                };

                let parsed_value = match value {
                    Some(raw) => {
                        let cleaned = raw.replace(|c: char| !c.is_ascii_digit() && c != '-', "");
                        if cleaned.is_empty() {
                            None
                        } else {
                            cleaned.parse::<i64>().ok()
                        }
                    }
                    None => None,
                };

                members.push(EnumMember {
                    name: member_name.to_string(),
                    value: parsed_value,
                });
            }

            enums.insert(
                name.clone(),
                EnumDef {
                    name,
                    underlying_type: None,
                    scoped: false,
                    members,
                },
            );
        }

        Self {
            structs,
            enums,
            aliases,
        }
    }

    pub fn type_names(&self) -> Vec<String> {
        let mut names = self.structs.keys().cloned().collect::<Vec<_>>();
        names.extend(self.enums.keys().cloned());
        names.extend(self.aliases.keys().cloned());
        names.sort();
        names.dedup();
        names
    }

    pub fn get_schema_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }

    /// Resolves aliases and unqualified field types relative to their owning scope.
    fn resolve_schema_type(&self, owner: &str, raw_type: &str) -> Option<String> {
        let normalized = raw_type
            .trim()
            .strip_prefix("const ")
            .unwrap_or(raw_type.trim())
            .trim_end_matches('&')
            .trim()
            .strip_prefix("struct ")
            .or_else(|| raw_type.trim().strip_prefix("class "))
            .or_else(|| raw_type.trim().strip_prefix("enum "))
            .unwrap_or(raw_type.trim())
            .trim();

        let mut candidates = vec![normalized.to_string()];
        if !normalized.contains("::") {
            if let Some((namespace, _)) = owner.rsplit_once("::") {
                candidates.push(format!("{}::{}", namespace, normalized));
            }
        }

        for candidate in candidates {
            if self.structs.contains_key(&candidate) || self.enums.contains_key(&candidate) {
                return Some(candidate);
            }
            if let Some(alias) = self.aliases.get(&candidate) {
                if let Some(resolved) = self.resolve_schema_type(&candidate, &alias.target) {
                    return Some(resolved);
                }
            }
        }
        None
    }

    pub fn serialize_for_type(&self, type_name: &str, value: &Value) -> Result<Value, String> {
        if !self.structs.contains_key(type_name) && !self.enums.contains_key(type_name) {
            if let Some(resolved) = self.resolve_schema_type(type_name, type_name) {
                if resolved != type_name {
                    return self.serialize_for_type(&resolved, value);
                }
            }
        }

        if let Some(def) = self.structs.get(type_name) {
            let obj = value
                .as_object()
                .ok_or_else(|| format!("Type '{}' must be a JSON object", type_name))?;

            let mut out = Map::new();
            for field in &def.fields {
                let name = field.name.as_str();
                if let Some(v) = obj.get(name) {
                    let field_value =
                        if let Some(resolved) = self.resolve_schema_type(type_name, &field.ty) {
                            self.serialize_for_type(&resolved, v)?
                        } else {
                            v.clone()
                        };
                    out.insert(name.to_string(), field_value);
                } else {
                    return Err(format!("Missing field '{}' in type '{}'", name, type_name));
                }
            }
            return Ok(Value::Object(out));
        }

        if let Some(def) = self.enums.get(type_name) {
            match value {
                Value::String(candidate) => {
                    if def.members.iter().any(|member| member.name == *candidate) {
                        Ok(value.clone())
                    } else {
                        Err(format!(
                            "Unknown enum value '{}' for '{}'",
                            candidate, type_name
                        ))
                    }
                }
                Value::Number(candidate) => {
                    let candidate = candidate.as_i64();
                    if def.members.iter().any(|member| member.value == candidate) {
                        Ok(value.clone())
                    } else {
                        Err(format!(
                            "Unknown enum value '{}' for '{}'",
                            value, type_name
                        ))
                    }
                }
                _ => Err(format!(
                    "Type '{}' must be an enum name or numeric value",
                    type_name
                )),
            }
        } else {
            Err(format!("Unknown type '{}' in schema", type_name))
        }
    }

    pub fn deserialize_for_type(&self, type_name: &str, value: &Value) -> Result<Value, String> {
        self.serialize_for_type(type_name, value)
    }

    /// Returns the schema key a type name maps to, following aliases.
    fn canonical_type_name(&self, type_name: &str) -> String {
        self.resolve_schema_type(type_name, type_name)
            .unwrap_or_else(|| type_name.to_string())
    }

    /// Converts the positional (declaration-ordered) payload emitted by the C++
    /// reflection layer into named JSON, mapping enum values to their names.
    pub fn to_named(&self, type_name: &str, value: &Value) -> Result<Value, String> {
        let type_name = self.canonical_type_name(type_name);

        if let Some(def) = self.structs.get(&type_name) {
            let items = value
                .as_array()
                .ok_or_else(|| format!("Type '{}' must be a positional JSON array", type_name))?;
            if items.len() != def.fields.len() {
                return Err(format!(
                    "Type '{}' expects {} fields but received {}",
                    type_name,
                    def.fields.len(),
                    items.len()
                ));
            }

            let mut out = Map::new();
            for (field, item) in def.fields.iter().zip(items) {
                out.insert(
                    field.name.clone(),
                    self.convert_field(&type_name, &field.ty, item, true)?,
                );
            }
            return Ok(Value::Object(out));
        }

        if let Some(def) = self.enums.get(&type_name) {
            let raw = value
                .as_i64()
                .ok_or_else(|| format!("Enum '{}' must be a numeric value", type_name))?;
            return def
                .members
                .iter()
                .find(|member| member.value == Some(raw))
                .map(|member| Value::String(member.name.clone()))
                .ok_or_else(|| format!("Unknown value '{}' for enum '{}'", raw, type_name));
        }

        Err(format!("Unknown type '{}' in schema", type_name))
    }

    /// Converts named JSON back into the positional payload the C++ reflection
    /// layer can materialize into a live object.
    pub fn to_positional(&self, type_name: &str, value: &Value) -> Result<Value, String> {
        let type_name = self.canonical_type_name(type_name);

        if let Some(def) = self.structs.get(&type_name) {
            let obj = value
                .as_object()
                .ok_or_else(|| format!("Type '{}' must be a JSON object", type_name))?;

            let mut out = Vec::with_capacity(def.fields.len());
            for field in &def.fields {
                let item = obj.get(&field.name).ok_or_else(|| {
                    format!("Missing field '{}' in type '{}'", field.name, type_name)
                })?;
                out.push(self.convert_field(&type_name, &field.ty, item, false)?);
            }
            return Ok(Value::Array(out));
        }

        if let Some(def) = self.enums.get(&type_name) {
            let member = match value {
                Value::String(name) => def.members.iter().find(|member| member.name == *name),
                Value::Number(number) => {
                    let candidate = number.as_i64();
                    def.members.iter().find(|member| member.value == candidate)
                }
                _ => None,
            }
            .ok_or_else(|| format!("Unknown value '{}' for enum '{}'", value, type_name))?;

            return member.value.map(Value::from).ok_or_else(|| {
                format!("Enum '{}' member '{}' has no value", type_name, member.name)
            });
        }

        Err(format!("Unknown type '{}' in schema", type_name))
    }

    fn convert_field(
        &self,
        owner: &str,
        ty: &str,
        value: &Value,
        named: bool,
    ) -> Result<Value, String> {
        if let Some(resolved) = self.resolve_schema_type(owner, ty) {
            return if named {
                self.to_named(&resolved, value)
            } else {
                self.to_positional(&resolved, value)
            };
        }

        if let Some(element) = sequence_element_type(ty) {
            let items = value
                .as_array()
                .ok_or_else(|| format!("Field of type '{}' must be a JSON array", ty))?;
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(self.convert_field(owner, &element, item, named)?);
            }
            return Ok(Value::Array(out));
        }

        Ok(value.clone())
    }

    pub fn parse_clang_ast_json(json: &str) -> Self {
        Self::parse_clang_ast_json_for_file(json, "")
    }

    /// Extracts declarations from an AST dump, optionally restricting them to one header.
    pub fn parse_clang_ast_json_for_file(json: &str, source_path: &str) -> Self {
        let root: Value = serde_json::from_str(json).unwrap_or(Value::Null);
        let mut structs = HashMap::new();
        let mut enums = HashMap::new();
        let mut aliases = HashMap::new();

        fn file_matches_source(file: &str, source_path: &str) -> bool {
            if source_path.trim().is_empty() {
                return true;
            }

            let file = file.trim();
            if file.is_empty() {
                return true;
            }

            let file_name = Path::new(file)
                .file_name()
                .and_then(OsStr::to_str)
                .unwrap_or(file);
            let source_name = Path::new(source_path)
                .file_name()
                .and_then(OsStr::to_str)
                .unwrap_or(source_path);

            file == source_path
                || file_name == source_name
                || file.ends_with(&format!("/{}", source_name))
                || file.ends_with(&format!("\\{}", source_name))
                || Path::new(file).components().count() == 1
                    && Path::new(source_path).components().count() > 1
                    && file_name == source_name
        }

        fn explicit_source_file(obj: &Value) -> Option<&str> {
            obj.get("loc")
                .and_then(Value::as_object)
                .and_then(|loc| loc.get("file"))
                .and_then(Value::as_str)
        }

        fn is_in_source_file(
            obj: &Value,
            source_path: &str,
            current_file: &Option<String>,
        ) -> bool {
            if source_path.trim().is_empty() {
                return true;
            }

            if obj.get("isImplicit").and_then(Value::as_bool) == Some(true) {
                return false;
            }

            // Clang omits `loc.file` when it is unchanged from the previous AST node.
            explicit_source_file(obj)
                .or(current_file.as_deref())
                .is_some_and(|file| file_matches_source(file, source_path))
        }

        fn extract_enum_value(node: &Value) -> Option<i64> {
            if let Some(value) = node.get("value") {
                if let Some(n) = value.as_i64() {
                    return Some(n);
                }
                if let Some(s) = value.as_str() {
                    return s.parse::<i64>().ok();
                }
            }

            // Explicit values are commonly nested under ConstantExpr/IntegerLiteral nodes.
            if let Some(list) = node.get("inner").and_then(Value::as_array) {
                for child in list {
                    if let Some(v) = extract_enum_value(child) {
                        return Some(v);
                    }
                }
            }

            None
        }

        fn qualified_name(scope: &[String], name: &str) -> String {
            if scope.is_empty() {
                name.to_string()
            } else {
                format!("{}::{}", scope.join("::"), name)
            }
        }

        fn collect_decl(
            node: &Value,
            source_path: &str,
            current_file: &mut Option<String>,
            scope: &mut Vec<String>,
            structs: &mut HashMap<String, StructDef>,
            enums: &mut HashMap<String, EnumDef>,
            aliases: &mut HashMap<String, TypeAliasDef>,
        ) {
            if let Some(obj) = node.as_object() {
                // This is traversal state, not parent state: Clang elides file names globally.
                if let Some(file) = explicit_source_file(node) {
                    *current_file = Some(file.to_string());
                }

                let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("");
                let matches_source = kind == "TranslationUnitDecl"
                    || is_in_source_file(node, source_path, current_file);

                if matches_source && (kind == "RecordDecl" || kind == "CXXRecordDecl") {
                    let short_name = obj.get("name").and_then(Value::as_str).unwrap_or("");
                    if !short_name.is_empty() {
                        let name = qualified_name(scope, short_name);
                        let mut fields = Vec::new();
                        for child in obj
                            .get("inner")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                        {
                            let child_obj = match child.as_object() {
                                Some(v) => v,
                                None => continue,
                            };
                            if child_obj.get("kind").and_then(Value::as_str) == Some("FieldDecl") {
                                let field_name = child_obj
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_string();
                                let ty = child_obj
                                    .get("type")
                                    .and_then(|t| t.get("qualType"))
                                    .and_then(Value::as_str)
                                    .unwrap_or("unknown")
                                    .to_string();
                                let canonical_ty = child_obj
                                    .get("type")
                                    .and_then(|t| t.get("desugaredQualType"))
                                    .and_then(Value::as_str)
                                    .filter(|canonical| *canonical != ty)
                                    .map(str::to_string);
                                let is_bitfield =
                                    child_obj.get("isBitfield").and_then(Value::as_bool)
                                        == Some(true);
                                if !field_name.is_empty() {
                                    fields.push(FieldDef {
                                        name: field_name,
                                        ty,
                                        canonical_ty,
                                        is_bitfield,
                                    });
                                }
                            }
                        }
                        let bases = obj
                            .get("bases")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|base| {
                                let ty = base.get("type")?.get("qualType")?.as_str()?.to_string();
                                Some(BaseDef {
                                    ty,
                                    access: base
                                        .get("access")
                                        .and_then(Value::as_str)
                                        .map(str::to_string),
                                    is_virtual: base.get("isVirtual").and_then(Value::as_bool)
                                        == Some(true),
                                })
                            })
                            .collect();
                        let definition = StructDef {
                            name: name.clone(),
                            kind: obj
                                .get("tagUsed")
                                .and_then(Value::as_str)
                                .unwrap_or("struct")
                                .to_string(),
                            bases,
                            fields,
                        };
                        // Prefer complete definitions over forward or implicit declarations.
                        let replace = obj.get("completeDefinition").and_then(Value::as_bool)
                            == Some(true)
                            || !structs.contains_key(&name)
                            || !definition.fields.is_empty();
                        if replace {
                            structs.insert(name, definition);
                        }
                    }
                }

                if matches_source && kind == "EnumDecl" {
                    let short_name = obj.get("name").and_then(Value::as_str).unwrap_or("");
                    if !short_name.is_empty() {
                        let name = qualified_name(scope, short_name);
                        let mut members = Vec::new();
                        for child in obj
                            .get("inner")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                        {
                            let child_obj = match child.as_object() {
                                Some(v) => v,
                                None => continue,
                            };
                            if child_obj.get("kind").and_then(Value::as_str)
                                == Some("EnumConstantDecl")
                            {
                                let member_name = child_obj
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_string();
                                let value = extract_enum_value(&Value::Object(child_obj.clone()));
                                if !member_name.is_empty() {
                                    members.push(EnumMember {
                                        name: member_name,
                                        value,
                                    });
                                }
                            }
                        }
                        enums.insert(
                            name.clone(),
                            EnumDef {
                                name,
                                underlying_type: obj
                                    .get("fixedUnderlyingType")
                                    .or_else(|| obj.get("integerType"))
                                    .and_then(|ty| ty.get("qualType"))
                                    .and_then(Value::as_str)
                                    .map(str::to_string),
                                scoped: obj.get("scopedEnumTag").is_some(),
                                members,
                            },
                        );
                    }
                }

                if matches_source && (kind == "TypeAliasDecl" || kind == "TypedefDecl") {
                    let short_name = obj.get("name").and_then(Value::as_str).unwrap_or("");
                    let target = obj
                        .get("type")
                        .and_then(|ty| ty.get("qualType"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !short_name.is_empty() && !target.is_empty() {
                        let name = qualified_name(scope, short_name);
                        aliases.insert(
                            name.clone(),
                            TypeAliasDef {
                                name,
                                target: target.to_string(),
                            },
                        );
                    }
                }

                let scope_name = if matches_source {
                    match kind {
                        "NamespaceDecl" | "RecordDecl" | "CXXRecordDecl" => obj
                            .get("name")
                            .and_then(Value::as_str)
                            .filter(|name| !name.is_empty()),
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(name) = scope_name {
                    scope.push(name.to_string());
                }
                // Excluded branches still affect Clang's globally elided file-location state.
                for key in ["inner", "children"] {
                    if let Some(list) = obj.get(key).and_then(Value::as_array) {
                        for child in list {
                            collect_decl(
                                child,
                                source_path,
                                current_file,
                                scope,
                                structs,
                                enums,
                                aliases,
                            );
                        }
                    }
                }
                if scope_name.is_some() {
                    scope.pop();
                }
            } else if let Some(list) = node.as_array() {
                for item in list {
                    collect_decl(
                        item,
                        source_path,
                        current_file,
                        scope,
                        structs,
                        enums,
                        aliases,
                    );
                }
            }
        }

        let mut current_file = None;
        let mut scope = Vec::new();
        collect_decl(
            &root,
            source_path,
            &mut current_file,
            &mut scope,
            &mut structs,
            &mut enums,
            &mut aliases,
        );
        Self {
            structs,
            enums,
            aliases,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_header_extracts_struct_and_enum() {
        let text = r#"
            enum class Role {
                Admin = 0,
                User = 1,
                Guest = 2
            };

            struct Person {
                int id;
                std::string name;
                bool active;
                Role role;
            };
        "#;

        let schema = Schema::parse_header(text);
        assert!(schema.structs.contains_key("Person"));
        assert!(schema.enums.contains_key("Role"));
        assert_eq!(schema.structs["Person"].fields.len(), 4);
        assert_eq!(schema.structs["Person"].fields[3].ty, "Role");
        assert_eq!(schema.enums["Role"].members.len(), 3);

        let person = serde_json::json!({
            "id": 42,
            "name": "Alice",
            "active": true,
            "role": "User"
        });
        assert_eq!(schema.serialize_for_type("Person", &person), Ok(person));

        let invalid_person = serde_json::json!({
            "id": 42,
            "name": "Alice",
            "active": true,
            "role": "Unknown"
        });
        assert!(schema
            .serialize_for_type("Person", &invalid_person)
            .is_err());
    }

    #[test]
    fn converts_between_positional_and_named_payloads() {
        let text = r#"
            enum class Role {
                Admin = 0,
                User = 1,
                Guest = 2
            };

            struct Person {
                int id;
                std::string name;
                bool active;
                Role role;
            };
        "#;

        let mut schema = Schema::parse_header(text);
        schema.structs.insert(
            "Company".to_string(),
            StructDef {
                name: "Company".to_string(),
                kind: default_record_kind(),
                bases: Vec::new(),
                fields: vec![
                    FieldDef {
                        name: "name".to_string(),
                        ty: "std::string".to_string(),
                        canonical_ty: None,
                        is_bitfield: false,
                    },
                    FieldDef {
                        name: "employees".to_string(),
                        ty: "std::vector<Person>".to_string(),
                        canonical_ty: None,
                        is_bitfield: false,
                    },
                ],
            },
        );

        let positional = serde_json::json!(["TechCorp", [[1, "Alice", true, 0]]]);
        let named = serde_json::json!({
            "name": "TechCorp",
            "employees": [
                {"id": 1, "name": "Alice", "active": true, "role": "Admin"}
            ]
        });

        assert_eq!(schema.to_named("Company", &positional), Ok(named.clone()));
        assert_eq!(schema.to_positional("Company", &named), Ok(positional));
    }

    #[test]
    fn rejects_positional_payloads_with_wrong_field_count() {
        let schema = Schema::parse_header(
            r#"
            struct Point {
                int x;
                int y;
            };
        "#,
        );

        assert!(schema.to_named("Point", &serde_json::json!([1])).is_err());
    }

    #[test]
    fn parse_clang_ast_json_extracts_record_and_enum() {
        let json = r#"{
            "kind": "TranslationUnitDecl",
            "inner": [
                {
                    "kind": "RecordDecl",
                    "name": "Person",
                    "loc": { "file": "/tmp/example.h" },
                    "inner": [
                        { "kind": "FieldDecl", "name": "id", "type": { "qualType": "int" } },
                        { "kind": "FieldDecl", "name": "name", "type": { "qualType": "std::string" } },
                        { "kind": "FieldDecl", "name": "active", "type": { "qualType": "bool" } },
                        { "kind": "FieldDecl", "name": "role", "type": { "qualType": "Role" } }
                    ]
                },
                {
                    "kind": "EnumDecl",
                    "name": "Role",
                    "loc": { "file": "/tmp/example.h" },
                    "inner": [
                        { "kind": "EnumConstantDecl", "name": "Admin", "value": 0 },
                        { "kind": "EnumConstantDecl", "name": "User", "value": 1 },
                        { "kind": "EnumConstantDecl", "name": "Guest", "value": 2 }
                    ]
                },
                {
                    "kind": "RecordDecl",
                    "name": "std::basic_string",
                    "loc": { "file": "/usr/include/c++/13/bits/basic_string.h" },
                    "inner": [
                        { "kind": "FieldDecl", "name": "_M_dataplus", "type": { "qualType": "_Alloc_hider" } }
                    ]
                }
            ]
        }"#;

        let schema = Schema::parse_clang_ast_json_for_file(json, "/tmp/example.h");
        assert!(schema.structs.contains_key("Person"));
        assert!(schema.enums.contains_key("Role"));
        assert!(!schema.structs.contains_key("std::basic_string"));
        assert_eq!(schema.structs["Person"].fields.len(), 4);
        assert_eq!(schema.structs["Person"].fields[3].ty, "Role");
        assert_eq!(schema.enums["Role"].members.len(), 3);
    }

    #[test]
    fn parse_clang_ast_json_inherits_elided_source_locations() {
        let json = r#"{
            "kind": "TranslationUnitDecl",
            "inner": [
                {
                    "kind": "EnumDecl",
                    "name": "byte",
                    "loc": { "file": "/usr/include/c++/cstddef" }
                },
                {
                    "kind": "EnumDecl",
                    "name": "Role",
                    "loc": { "file": "example.h", "offset": 30 }
                },
                {
                    "kind": "CXXRecordDecl",
                    "name": "Person",
                    "completeDefinition": true,
                    "loc": { "offset": 91 },
                    "inner": [
                        { "kind": "FieldDecl", "name": "role", "type": { "qualType": "Role" } }
                    ]
                }
            ]
        }"#;

        let schema = Schema::parse_clang_ast_json_for_file(json, "/tmp/example.h");
        assert!(schema.structs.contains_key("Person"));
        assert!(schema.enums.contains_key("Role"));
        assert!(!schema.enums.contains_key("byte"));
    }

    #[test]
    fn parse_clang_ast_json_extracts_enum_values_from_constant_expr() {
        let json = r#"{
            "kind": "TranslationUnitDecl",
            "inner": [
                {
                    "kind": "EnumDecl",
                    "name": "Role",
                    "loc": { "file": "/tmp/example.h" },
                    "inner": [
                        {
                            "kind": "EnumConstantDecl",
                            "name": "Admin",
                            "inner": [
                                {
                                    "kind": "ConstantExpr",
                                    "value": "0",
                                    "inner": [{ "kind": "IntegerLiteral", "value": "0" }]
                                }
                            ]
                        },
                        {
                            "kind": "EnumConstantDecl",
                            "name": "User",
                            "inner": [
                                {
                                    "kind": "ConstantExpr",
                                    "value": "1",
                                    "inner": [{ "kind": "IntegerLiteral", "value": "1" }]
                                }
                            ]
                        }
                    ]
                }
            ]
        }"#;

        let schema = Schema::parse_clang_ast_json_for_file(json, "/tmp/example.h");
        assert_eq!(schema.enums["Role"].members[0].value, Some(0));
        assert_eq!(schema.enums["Role"].members[1].value, Some(1));
    }
}
