//! Name and record content normalisation.

use crate::{Error, Result};

/// Adds the trailing dot. View variants (`example.org..trusted`) are kept as they are.
pub fn fqdn(name: &str) -> String {
    if name.ends_with('.') || name.contains("..") {
        name.to_owned()
    } else {
        format!("{name}.")
    }
}

/// Resolves a record name (`@`, relative or absolute) inside `zone`.
pub fn record_name(name: &str, zone: &str) -> Result<String> {
    let zone = fqdn(zone);
    let base = match zone.split_once("..") {
        Some((head, _)) => format!("{head}."),
        None => zone,
    };
    if name.is_empty() || name == "@" {
        return Ok(base);
    }
    if base == "." {
        return Ok(fqdn(name));
    }
    let lower = name.to_ascii_lowercase();
    let apex = base.to_ascii_lowercase();
    let apex_bare = apex.trim_end_matches('.');
    if name.ends_with('.') {
        if lower == apex || lower.ends_with(&format!(".{apex}")) {
            return Ok(name.to_owned());
        }
        return Err(Error::Usage(format!("{name} is outside zone {base}")));
    }
    if lower == apex_bare || lower.ends_with(&format!(".{apex_bare}")) {
        Ok(format!("{name}."))
    } else {
        Ok(format!("{name}.{base}"))
    }
}

fn dotted(host: &str) -> String {
    if host.contains('.') && !host.ends_with('.') {
        format!("{host}.")
    } else {
        host.to_owned()
    }
}

/// Splits text into quoted strings of at most 255 bytes each.
fn quote_txt(text: &str) -> String {
    let mut chunks = vec![String::new()];
    let mut size = 0;
    for c in text.chars() {
        if size + c.len_utf8() > 255 {
            chunks.push(String::new());
            size = 0;
        }
        size += c.len_utf8();
        if let Some(chunk) = chunks.last_mut() {
            if c == '"' || c == '\\' {
                chunk.push('\\');
            }
            chunk.push(c);
        }
    }
    let quoted: Vec<String> = chunks.iter().map(|c| format!("\"{c}\"")).collect();
    quoted.join(" ")
}

/// Makes user friendly content canonical for the given record type.
pub fn content(rtype: &str, value: &str) -> String {
    match rtype.to_ascii_uppercase().as_str() {
        "TXT" | "SPF" if !value.starts_with('"') => quote_txt(value),
        "CNAME" | "NS" | "PTR" | "ALIAS" | "DNAME" => dotted(value),
        "MX" | "SRV" => match value.rsplit_once(' ') {
            Some((head, host)) => format!("{head} {}", dotted(host)),
            None => value.to_owned(),
        },
        _ => value.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(record_name("@", "example.org").unwrap(), "example.org.");
        assert_eq!(record_name("www", "example.org").unwrap(), "www.example.org.");
        assert_eq!(record_name("www.example.org", "example.org.").unwrap(), "www.example.org.");
        assert_eq!(record_name("a", "example.org..lan").unwrap(), "a.example.org.");
        assert!(record_name("www.other.net.", "example.org").is_err());
    }

    #[test]
    fn contents() {
        assert_eq!(content("CNAME", "a.example.org"), "a.example.org.");
        assert_eq!(content("MX", "10 mx.example.org"), "10 mx.example.org.");
        assert_eq!(content("TXT", "say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(content("TXT", &"a".repeat(300)).matches('"').count(), 4);
        assert_eq!(content("A", "192.0.2.1"), "192.0.2.1");
    }
}
