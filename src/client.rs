//! Thin, safe HTTP layer over the PowerDNS API.

use std::{fs, thread, time::Duration};

use reqwest::{Certificate, Method, Url, header, redirect};
use serde_json::{Value, json};

use crate::{Error, Result, config::Settings};

pub struct Client {
    http: reqwest::blocking::Client,
    base: Url,
    pub server_id: String,
    retries: u32,
    pub dry_run: bool,
    verbose: bool,
}

impl Client {
    pub fn new(s: &Settings, retries: u32, dry_run: bool, verbose: bool) -> Result<Self> {
        let trimmed = s.url.trim_end_matches('/');
        let trimmed = trimmed.strip_suffix("/api/v1").unwrap_or(trimmed);
        let base = Url::parse(trimmed).map_err(|e| Error::Config(format!("invalid URL: {e}")))?;
        if !matches!(base.scheme(), "http" | "https") {
            return Err(Error::Config("URL must start with http:// or https://".into()));
        }
        let local = matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        if base.scheme() == "http" && !local {
            eprintln!("warning: the API key is sent unencrypted over plain HTTP");
        }
        let mut key = header::HeaderValue::from_str(&s.api_key)
            .map_err(|_| Error::Config("API key contains invalid characters".into()))?;
        key.set_sensitive(true);
        let mut headers = header::HeaderMap::new();
        headers.insert("X-API-Key", key);
        // Redirects are refused so the key can never follow one to another host.
        let mut builder = reqwest::blocking::Client::builder()
            .default_headers(headers)
            .redirect(redirect::Policy::none())
            .timeout(Duration::from_secs(s.timeout))
            .user_agent(concat!("pdnsmith/", env!("CARGO_PKG_VERSION")));
        if let Some(path) = &s.ca_cert {
            let cert = Certificate::from_pem(&fs::read(path)?)?;
            builder = builder.tls_certs_merge([cert]);
        }
        if s.insecure {
            eprintln!("warning: TLS certificate verification is disabled");
            builder = builder.tls_danger_accept_invalid_certs(true);
        }
        Ok(Self {
            http: builder.build()?,
            base,
            server_id: s.server_id.clone(),
            retries,
            dry_run,
            verbose,
        })
    }

    /// `/api/v1/servers/{server_id}` followed by `rest`.
    pub fn path<'a>(&'a self, rest: &[&'a str]) -> Vec<&'a str> {
        let mut segments = vec!["api", "v1", "servers", self.server_id.as_str()];
        segments.extend_from_slice(rest);
        segments
    }

    fn url(&self, segments: &[&str], query: &[(&str, &str)]) -> Result<Url> {
        if segments.iter().any(|s| matches!(*s, "" | "." | "..")) {
            return Err(Error::Usage("empty or dot path component".into()));
        }
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| Error::Config("URL cannot be a base".into()))?
            .pop_if_empty()
            .extend(segments);
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    /// Returns the body, or `None` when `--dry-run` suppressed a write.
    pub fn send(
        &self,
        method: Method,
        segments: &[&str],
        query: &[(&str, &str)],
        body: Option<&Value>,
    ) -> Result<Option<String>> {
        let url = self.url(segments, query)?;
        let read_only = method == Method::GET;
        if self.dry_run && !read_only {
            let mut shown = body.cloned().unwrap_or(Value::Null);
            redact(&mut shown);
            let plan = json!({"method": method.as_str(), "url": url.as_str(), "body": shown});
            println!("{}", serde_json::to_string_pretty(&plan)?);
            return Ok(None);
        }
        let mut attempt = 0;
        loop {
            if self.verbose {
                eprintln!("> {method} {url}");
            }
            let mut request = self.http.request(method.clone(), url.clone());
            if let Some(b) = body {
                request = request.json(b);
            }
            // Only reads are retried: a repeated write may not be safe.
            let retry = read_only && attempt < self.retries;
            match request.send() {
                Ok(response) => {
                    let status = response.status();
                    if self.verbose {
                        eprintln!("< {status}");
                    }
                    if !(retry && matches!(status.as_u16(), 502..=504)) {
                        let text = response.text()?;
                        if status.is_success() {
                            return Ok(Some(text));
                        }
                        return Err(Error::Api {
                            status: status.as_u16(),
                            message: api_message(&text),
                        });
                    }
                }
                Err(e) if retry && (e.is_connect() || e.is_timeout()) => {}
                Err(e) => return Err(e.into()),
            }
            thread::sleep(Duration::from_millis(250 << attempt.min(5)));
            attempt += 1;
        }
    }

    pub fn get(&self, segments: &[&str], query: &[(&str, &str)]) -> Result<Value> {
        let text = self.send(Method::GET, segments, query, None)?.unwrap_or_default();
        Ok(serde_json::from_str(&text)?)
    }

    pub fn write(
        &self,
        method: Method,
        segments: &[&str],
        query: &[(&str, &str)],
        body: Option<&Value>,
    ) -> Result<Option<Value>> {
        let reply = self.send(method, segments, query, body)?;
        Ok(reply.map(|t| serde_json::from_str(&t).unwrap_or(Value::Null)))
    }
}

fn redact(value: &mut Value) {
    if let Value::Object(map) = value {
        for field in ["key", "privatekey"] {
            if let Some(v) = map.get_mut(field) {
                *v = Value::from("<redacted>");
            }
        }
    }
}

fn api_message(text: &str) -> String {
    let parsed: Option<Value> = serde_json::from_str(text).ok();
    let mut parts = Vec::new();
    if let Some(v) = &parsed {
        parts.extend(v["error"].as_str().map(str::to_owned));
        if let Some(list) = v["errors"].as_array() {
            parts.extend(list.iter().filter_map(|e| e.as_str().map(str::to_owned)));
        }
    }
    if parts.is_empty() {
        parts.push(text.trim().chars().take(500).collect());
    }
    crate::output::clean(&parts.join("; "))
}
