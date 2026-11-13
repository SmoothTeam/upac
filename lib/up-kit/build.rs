// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::env::var;
use std::error::Error;
use std::fs::{read_to_string, write};
use std::path::Path;

use toml::{Value, from_str};

fn main() -> Result<(), Box<dyn Error>> {
    fn render_section(module: &str, section: &str, entries: &Value) -> Result<String, Box<dyn Error>> {
        let entries = entries
            .as_table()
            .ok_or_else(|| format!("lib.toml: [{module}.{section}] must be a table"))?;

        let mut generated = format!("    pub mod {section} {{\n");

        for (key, value) in entries {
            let key = key.to_uppercase();

            match value {
                Value::String(text) => generated.push_str(&format!("        pub const {key}: &str = {text:?};\n")),
                Value::Integer(number) => generated.push_str(&format!("        pub const {key}: u32 = {number};\n")),
                Value::Table(pairs) => {
                    generated.push_str(&format!("        pub const {key}: &[(&str, &str)] = &[\n"));

                    for (name, target) in pairs {
                        let target = target
                            .as_str()
                            .ok_or_else(|| format!("lib.toml: [{module}.{section}.{key}] {name} must be a string"))?;
                        generated.push_str(&format!("            ({name:?}, {target:?}),\n"));
                    }

                    generated.push_str("        ];\n");
                }
                Value::Array(items) => {
                    generated.push_str(&format!("        pub const {key}: &[&str] = &[\n"));

                    for item in items {
                        let item = item
                            .as_str()
                            .ok_or_else(|| format!("lib.toml: {module}.{section}.{key} items must be strings"))?;
                        generated.push_str(&format!("            {item:?},\n"));
                    }

                    generated.push_str("        ];\n");
                }
                _ => {
                    return Err(format!(
                        "lib.toml: {module}.{section}.{key} must be a string, integer, array or table"
                    )
                    .into());
                }
            }
        }

        generated.push_str("    }\n");

        Ok(generated)
    }

    let manifest = var("CARGO_MANIFEST_DIR")?;
    let source = Path::new(&manifest).join("lib.toml");

    println!("cargo:rerun-if-changed={}", source.display());

    let config: Value = from_str(&read_to_string(&source)?)?;
    let modules = config.as_table().ok_or("lib.toml: root must be a table")?;

    let mut generated = String::new();

    for (module, sections) in modules {
        let sections = sections
            .as_table()
            .ok_or_else(|| format!("lib.toml: [{module}] must be a table"))?;

        generated.push_str(&format!("pub mod {module} {{\n"));

        for (section, entries) in sections {
            generated.push_str(&render_section(module, section, entries)?);
        }

        generated.push_str("}\n");
    }

    write(Path::new(&var("OUT_DIR")?).join("layout.rs"), generated)?;

    Ok(())
}
