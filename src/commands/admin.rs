//! Server level commands.

use std::{fs, io::Read, path::Path};

use reqwest::Method;
use serde_json::{Map, Value, json};

use super::Ctx;
use crate::{Error, Result, cli::*, dns, output};

fn send(ctx: &Ctx, method: Method, path: &[&str], body: Option<Value>, message: &str) -> Result<()> {
    let reply = ctx.client.write(method, path, &[], body.as_ref())?;
    ctx.done(reply, message)
}

fn delete(ctx: &Ctx, path: &[&str], what: &str) -> Result<()> {
    ctx.confirm(&format!("delete {what}"))?;
    send(ctx, Method::DELETE, path, None, "deleted")
}

fn secret(path: &Path) -> Result<String> {
    Ok(fs::read_to_string(path)?.trim().to_owned())
}

fn cidr(value: &str) -> Result<(&str, &str)> {
    value
        .split_once('/')
        .ok_or_else(|| Error::Usage(format!("{value} is not in address/prefix form")))
}

pub(crate) fn run(ctx: &Ctx, command: Command) -> Result<()> {
    let c = &ctx.client;
    match command {
        Command::Doctor => {
            let server = c.get(&c.path(&[]), &[])?;
            let zones = c.get(&c.path(&["zones"]), &[("dnssec", "false")])?;
            let report = json!({
                "status": "ok",
                "daemon_type": server["daemon_type"],
                "version": server["version"],
                "server_id": c.server_id,
                "zones": zones.as_array().map_or(0, Vec::len),
            });
            ctx.show(&report, &[])
        }
        Command::Server(cmd) => match cmd {
            ServerCmd::List => ctx.show(&c.get(&["api", "v1", "servers"], &[])?, &["id", "daemon_type", "version"]),
            ServerCmd::Show => ctx.show(&c.get(&c.path(&[]), &[])?, &[]),
            ServerCmd::Config => ctx.show(&c.get(&c.path(&["config"]), &[])?, &["name", "value"]),
            ServerCmd::Stats { name } => {
                let query: Vec<(&str, &str)> =
                    name.iter().map(|n| ("statistic", n.as_str())).collect();
                ctx.show(&c.get(&c.path(&["statistics"]), &query)?, &["name", "type", "value"])
            }
        },
        Command::Search { query, max, object_type } => {
            let max = max.to_string();
            let found = c.get(
                &c.path(&["search-data"]),
                &[("q", query.as_str()), ("max", max.as_str()), ("object_type", object_type.as_str())],
            )?;
            ctx.show(&found, &["object_type", "zone", "name", "type", "content"])
        }
        Command::Cache(CacheCmd::Flush { domain }) => {
            let name = dns::fqdn(&domain);
            let reply = c.write(Method::PUT, &c.path(&["cache", "flush"]), &[("domain", name.as_str())], None)?;
            ctx.done(reply, "flushed")
        }
        Command::Metrics => {
            let text = c.send(Method::GET, &["metrics"], &[], None)?.unwrap_or_default();
            output::line(text.trim_end())
        }
        Command::Api { method, path, data } => api(ctx, &method, &path, data),
        Command::Metadata(cmd) => metadata(ctx, cmd),
        Command::Tsig(cmd) => tsig(ctx, cmd),
        Command::Autoprimary(cmd) => match cmd {
            AutoprimaryCmd::List => {
                ctx.show(&c.get(&c.path(&["autoprimaries"]), &[])?, &["ip", "nameserver", "account"])
            }
            AutoprimaryCmd::Add { ip, nameserver, account } => {
                let body = json!({"ip": ip, "nameserver": nameserver, "account": account.unwrap_or_default()});
                send(ctx, Method::POST, &c.path(&["autoprimaries"]), Some(body), "added")
            }
            AutoprimaryCmd::Delete { ip, nameserver } => delete(
                ctx,
                &c.path(&["autoprimaries", &ip, &nameserver]),
                &format!("autoprimary {ip} {nameserver}"),
            ),
        },
        Command::View(cmd) => match cmd {
            ViewCmd::List => ctx.show(&c.get(&c.path(&["views"]), &[])?["views"], &[]),
            ViewCmd::Show { view } => ctx.show(&c.get(&c.path(&["views", &view]), &[])?["zones"], &[]),
            ViewCmd::Add { view, zone } => {
                let body = json!({ "name": dns::fqdn(&zone) });
                send(ctx, Method::POST, &c.path(&["views", &view]), Some(body), "added")
            }
            ViewCmd::Remove { view, zone } => {
                let zone = dns::fqdn(&zone);
                delete(ctx, &c.path(&["views", &view, &zone]), &format!("{zone} from view {view}"))
            }
        },
        Command::Network(cmd) => match cmd {
            NetworkCmd::List => {
                ctx.show(&c.get(&c.path(&["networks"]), &[])?["networks"], &["network", "view"])
            }
            NetworkCmd::Show { cidr: net } => {
                let (ip, len) = cidr(&net)?;
                ctx.show(&c.get(&c.path(&["networks", ip, len]), &[])?, &[])
            }
            NetworkCmd::Set { cidr: net, view } => {
                let (ip, len) = cidr(&net)?;
                let body = json!({ "view": view });
                send(ctx, Method::PUT, &c.path(&["networks", ip, len]), Some(body), "network set")
            }
            NetworkCmd::Unset { cidr: net } => {
                let (ip, len) = cidr(&net)?;
                ctx.confirm(&format!("unmap {net}"))?;
                let body = json!({ "view": "" });
                send(ctx, Method::PUT, &c.path(&["networks", ip, len]), Some(body), "network unset")
            }
        },
        _ => Err(Error::Usage("unsupported command".into())),
    }
}

fn api(ctx: &Ctx, method: &str, path: &str, data: Option<String>) -> Result<()> {
    let method = Method::from_bytes(method.to_ascii_uppercase().as_bytes())
        .map_err(|_| Error::Usage("invalid method".into()))?;
    let body: Option<Value> = match data {
        None => None,
        Some(d) if d == "@-" => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text)?;
            Some(serde_json::from_str(&text)?)
        }
        Some(d) => Some(match d.strip_prefix('@') {
            Some(file) => serde_json::from_str(&fs::read_to_string(file)?)?,
            None => serde_json::from_str(&d)?,
        }),
    };
    let (route, query) = path.split_once('?').unwrap_or((path, ""));
    let pairs: Vec<(&str, &str)> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| p.split_once('=').unwrap_or((p, "")))
        .collect();
    let mut segments = vec!["api", "v1"];
    segments.extend(route.split('/').filter(|s| !s.is_empty()));
    if method == Method::DELETE {
        ctx.confirm(&format!("DELETE {route}"))?;
    }
    if let Some(text) = ctx.client.send(method, &segments, &pairs, body.as_ref())? {
        match serde_json::from_str::<Value>(&text) {
            Ok(v) => output::line(&serde_json::to_string_pretty(&v)?)?,
            Err(_) if text.is_empty() => {}
            Err(_) => output::line(text.trim_end())?,
        }
    }
    Ok(())
}

fn metadata(ctx: &Ctx, command: MetadataCmd) -> Result<()> {
    let c = &ctx.client;
    let columns = ["kind", "metadata"];
    match command {
        MetadataCmd::List { zone } => {
            let id = ctx.zone_id(&zone)?;
            ctx.show(&c.get(&c.path(&["zones", &id, "metadata"]), &[])?, &columns)
        }
        MetadataCmd::Get { zone, kind } => {
            let id = ctx.zone_id(&zone)?;
            ctx.show(&c.get(&c.path(&["zones", &id, "metadata", &kind]), &[])?, &columns)
        }
        MetadataCmd::Set { zone, kind, values } => {
            let id = ctx.zone_id(&zone)?;
            let body = json!({"kind": kind, "metadata": values});
            send(ctx, Method::PUT, &c.path(&["zones", &id, "metadata", &kind]), Some(body), "metadata set")
        }
        MetadataCmd::Add { zone, kind, values } => {
            let id = ctx.zone_id(&zone)?;
            let body = json!({"kind": kind, "metadata": values});
            send(ctx, Method::POST, &c.path(&["zones", &id, "metadata"]), Some(body), "metadata added")
        }
        MetadataCmd::Delete { zone, kind } => {
            let id = ctx.zone_id(&zone)?;
            delete(ctx, &c.path(&["zones", &id, "metadata", &kind]), &format!("{kind} of {id}"))
        }
    }
}

fn tsig(ctx: &Ctx, command: TsigCmd) -> Result<()> {
    let c = &ctx.client;
    let keys = c.path(&["tsigkeys"]);
    match command {
        TsigCmd::List => ctx.show(&c.get(&keys, &[])?, &["id", "name", "algorithm"]),
        TsigCmd::Show { id, show_secret } => {
            let mut value = c.get(&c.path(&["tsigkeys", &id]), &[])?;
            if !show_secret && let Some(map) = value.as_object_mut() {
                map.remove("key");
            }
            ctx.show(&value, &[])
        }
        TsigCmd::Create { name, algorithm, key_file } => {
            let mut body = json!({"name": name, "algorithm": algorithm});
            if let Some(f) = key_file {
                body["key"] = secret(&f)?.into();
            }
            let mut reply = c.write(Method::POST, &keys, &[], Some(&body))?;
            if let Some(Value::Object(map)) = &mut reply {
                map.remove("key");
            }
            ctx.done(reply, "key created")
        }
        TsigCmd::Update { id, name, algorithm, key_file } => {
            let mut body = Map::new();
            if let Some(n) = name {
                body.insert("name".into(), n.into());
            }
            if let Some(a) = algorithm {
                body.insert("algorithm".into(), a.into());
            }
            if let Some(f) = key_file {
                body.insert("key".into(), secret(&f)?.into());
            }
            if body.is_empty() {
                return Err(Error::Usage("nothing to update".into()));
            }
            let mut reply =
                c.write(Method::PUT, &c.path(&["tsigkeys", &id]), &[], Some(&Value::Object(body)))?;
            if let Some(Value::Object(map)) = &mut reply {
                map.remove("key");
            }
            ctx.done(reply, "key updated")
        }
        TsigCmd::Delete { id } => delete(ctx, &c.path(&["tsigkeys", &id]), &format!("TSIG key {id}")),
    }
}
