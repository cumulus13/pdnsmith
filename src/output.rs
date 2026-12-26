//! Rendering of API data as table, JSON or tab separated text.

use std::io::Write;

use comfy_table::{ContentArrangement, Table, presets::UTF8_FULL_CONDENSED};
use serde_json::Value;

use crate::{Result, cli::Format};

/// Strips control characters so server data cannot inject terminal escapes.
pub fn clean(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => clean(s),
        Value::Array(a) => a.iter().map(cell).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

pub fn line(text: &str) -> Result<()> {
    writeln!(std::io::stdout(), "{text}")?;
    Ok(())
}

pub fn render(format: Format, value: &Value, columns: &[&str]) -> Result<()> {
    if format == Format::Json {
        return line(&serde_json::to_string_pretty(value)?);
    }
    let (header, rows): (Vec<String>, Vec<Vec<String>>) = match value {
        Value::Array(items) if items.iter().all(Value::is_object) => (
            columns.iter().map(|c| c.to_uppercase()).collect(),
            items.iter().map(|i| columns.iter().map(|c| cell(&i[*c])).collect()).collect(),
        ),
        Value::Array(items) => (vec!["VALUE".into()], items.iter().map(|i| vec![cell(i)]).collect()),
        Value::Object(map) => (
            vec!["FIELD".into(), "VALUE".into()],
            map.iter().map(|(k, v)| vec![k.clone(), cell(v)]).collect(),
        ),
        other => return line(&cell(other)),
    };
    if format == Format::Plain {
        for row in rows {
            line(&row.join("\t"))?;
        }
        return Ok(());
    }
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL_CONDENSED)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(header);
    for row in rows {
        table.add_row(row);
    }
    line(&table.to_string())
}
