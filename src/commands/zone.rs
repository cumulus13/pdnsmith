use std::{collections::BTreeMap, fs, path::Path};

use reqwest::Method;
use serde_json::{Map, Value, json};

use super::Ctx;
use crate::{
    Error, Result,
    cli::{ApplyArgs, ZoneCmd, ZoneOptions},
    dns,
    models::{Comment, RrSet, ZoneFile},
};

const LIST: &[&str] = &["name", "kind", "serial", "dnssec", "account"];

fn options(body: &mut Map<String, Value>, o: ZoneOptions) {
    if !o.primaries.is_empty() {
        body.insert("masters".into(), json!(o.primaries));
    }
    let text = [
        ("account", o.account),
        ("catalog", o.catalog.map(|c| dns::fqdn(&c))),
        ("soa_edit", o.soa_edit),
        ("soa_edit_api", o.soa_edit_api),
        ("nsec3param", o.nsec3param),
    ];
    for (key, value) in text {
        if let Some(v) = value {
            body.insert(key.into(), v.into());
        }
    }
    if let Some(v) = o.api_rectify {
        body.insert("api_rectify".into(), v.into());
    }
}

pub(crate) fn fetch(ctx: &Ctx, zone: &str) -> Result<ZoneFile> {
    let id = ctx.zone_id(zone)?;
    let value = ctx.client.get(&ctx.client.path(&["zones", &id]), &[])?;
    Ok(serde_json::from_value(value)?)
}

pub(crate) fn run(ctx: &Ctx, command: ZoneCmd) -> Result<()> {
    let c = &ctx.client;
    let zones = c.path(&["zones"]);
    match command {
        ZoneCmd::List { filter } => {
            let mut list = c.get(&zones, &[])?;
            if let (Some(f), Some(items)) = (filter, list.as_array_mut()) {
                let f = f.to_ascii_lowercase();
                items.retain(|z| z["name"].as_str().is_some_and(|n| n.to_ascii_lowercase().contains(&f)));
            }
            ctx.show(&list, LIST)
        }
        ZoneCmd::Show { zone } => {
            let id = ctx.zone_id(&zone)?;
            let value = c.get(&c.path(&["zones", &id]), &[("rrsets", "false")])?;
            ctx.show(&value, &[])
        }
        ZoneCmd::Create { zone, kind, nameservers, dnssec, options: o } => {
            let ns: Vec<String> = nameservers.iter().map(|n| dns::fqdn(n)).collect();
            let mut body = Map::new();
            body.insert("name".into(), dns::fqdn(&zone).into());
            body.insert("kind".into(), kind.api().into());
            body.insert("nameservers".into(), json!(ns));
            body.insert("dnssec".into(), dnssec.into());
            options(&mut body, o);
            let reply = c.write(Method::POST, &zones, &[("rrsets", "false")], Some(&Value::Object(body)))?;
            ctx.done(reply, "zone created")
        }
        ZoneCmd::Update { zone, kind, options: o } => {
            let mut body = Map::new();
            if let Some(k) = kind {
                body.insert("kind".into(), k.api().into());
            }
            options(&mut body, o);
            if body.is_empty() {
                return Err(Error::Usage("nothing to update".into()));
            }
            let id = ctx.zone_id(&zone)?;
            let reply = c.write(Method::PUT, &c.path(&["zones", &id]), &[], Some(&Value::Object(body)))?;
            ctx.done(reply, "zone updated")
        }
        ZoneCmd::Delete { zone } => {
            let id = ctx.zone_id(&zone)?;
            ctx.confirm(&format!("delete zone {id}"))?;
            let reply = c.write(Method::DELETE, &c.path(&["zones", &id]), &[], None)?;
            ctx.done(reply, "zone deleted")
        }
        ZoneCmd::Export { zone } => {
            let id = ctx.zone_id(&zone)?;
            let text = c
                .send(Method::GET, &c.path(&["zones", &id, "export"]), &[], None)?
                .unwrap_or_default();
            // Depending on the version the server answers with plain text or JSON.
            let wrapped: Option<Value> = serde_json::from_str(&text).ok();
            let body = wrapped.as_ref().and_then(|v| v["zone"].as_str()).unwrap_or(&text);
            crate::output::line(body.trim_end())
        }
        ZoneCmd::Import { zone, file, kind } => {
            let body = json!({
                "name": dns::fqdn(&zone),
                "kind": kind.api(),
                "nameservers": [],
                "zone": fs::read_to_string(file)?,
            });
            let reply = c.write(Method::POST, &zones, &[("rrsets", "false")], Some(&body))?;
            ctx.done(reply, "zone imported")
        }
        ZoneCmd::Notify { zone } => action(ctx, &zone, "notify", None),
        ZoneCmd::Rectify { zone } => action(ctx, &zone, "rectify", None),
        ZoneCmd::Retrieve { zone, primary } => {
            action(ctx, &zone, "axfr-retrieve", primary.map(|p| json!({ "primary": p })))
        }
        ZoneCmd::Dump { zone } => {
            let dump = fetch(ctx, &zone)?;
            crate::output::line(&serde_json::to_string_pretty(&dump)?)
        }
        ZoneCmd::Plan(args) => apply(ctx, &args, false),
        ZoneCmd::Apply(args) => apply(ctx, &args, true),
    }
}

fn action(ctx: &Ctx, zone: &str, verb: &str, body: Option<Value>) -> Result<()> {
    let id = ctx.zone_id(zone)?;
    let path = ctx.client.path(&["zones", &id, verb]);
    let reply = ctx.client.write(Method::PUT, &path, &[], body.as_ref())?;
    ctx.done(reply, "done")
}

type Key = (String, String);

fn key(set: &RrSet) -> Key {
    (set.name.to_ascii_lowercase(), set.rtype.to_ascii_uppercase())
}

fn values(set: &RrSet) -> Vec<(String, bool)> {
    let mut v: Vec<_> = set
        .records
        .iter()
        .flatten()
        .map(|r| (r.content.clone(), r.disabled))
        .collect();
    v.sort();
    v
}

fn notes(comments: &[Comment]) -> Vec<(String, String)> {
    let mut v: Vec<_> = comments.iter().map(|c| (c.content.clone(), c.account.clone())).collect();
    v.sort();
    v
}

/// Computes the changes that turn `current` into `desired`.
fn diff(current: &ZoneFile, desired: ZoneFile, args: &ApplyArgs) -> Result<Vec<(&'static str, RrSet)>> {
    let managed = |s: &RrSet| args.include_soa || !s.rtype.eq_ignore_ascii_case("SOA");
    let mut old: BTreeMap<Key, &RrSet> =
        current.rrsets.iter().filter(|s| managed(s)).map(|s| (key(s), s)).collect();
    let mut wanted: BTreeMap<Key, RrSet> = BTreeMap::new();
    for mut set in desired.rrsets.into_iter().filter(|s| managed(s)) {
        set.name = dns::record_name(&set.name, &current.name)?;
        set.rtype = set.rtype.to_ascii_uppercase();
        let rtype = set.rtype.clone();
        for record in set.records.iter_mut().flatten() {
            record.content = dns::content(&rtype, &record.content);
        }
        if set.records.as_ref().is_none_or(Vec::is_empty) {
            return Err(Error::Usage(format!("{} {} has no records", set.name, set.rtype)));
        }
        let label = format!("{} {}", set.name, set.rtype);
        if wanted.insert(key(&set), set).is_some() {
            return Err(Error::Usage(format!("{label} appears twice")));
        }
    }
    let mut changes = Vec::new();
    for (k, mut set) in wanted {
        set.ttl = Some(set.ttl.unwrap_or(3600));
        set.changetype = Some("REPLACE".into());
        match old.remove(&k) {
            None => changes.push(("create", set)),
            Some(now) => {
                let same = now.ttl == set.ttl
                    && values(now) == values(&set)
                    && set
                        .comments
                        .as_ref()
                        .is_none_or(|c| notes(c) == notes(now.comments.as_deref().unwrap_or_default()));
                if !same {
                    changes.push(("update", set));
                }
            }
        }
    }
    if args.prune {
        let apex = current.name.to_ascii_lowercase();
        for ((name, rtype), set) in old {
            if name == apex && (rtype == "NS" || rtype == "SOA") {
                continue;
            }
            let gone = RrSet {
                name: set.name.clone(),
                rtype,
                changetype: Some("DELETE".into()),
                ..RrSet::default()
            };
            changes.push(("delete", gone));
        }
    }
    Ok(changes)
}

fn read(path: &Path) -> Result<ZoneFile> {
    Ok(serde_json::from_str(&fs::read_to_string(path)?)?)
}

fn apply(ctx: &Ctx, args: &ApplyArgs, execute: bool) -> Result<()> {
    let desired = read(&args.file)?;
    let current = fetch(ctx, &desired.name)?;
    let id = ctx.zone_id(&desired.name)?;
    let changes = diff(&current, desired, args)?;
    if changes.is_empty() {
        eprintln!("no changes");
        return Ok(());
    }
    let summary: Vec<Value> = changes
        .iter()
        .map(|(action, s)| {
            json!({"action": action, "name": s.name, "type": s.rtype, "ttl": s.ttl,
                   "records": values(s).into_iter().map(|v| v.0).collect::<Vec<_>>()})
        })
        .collect();
    let columns = ["action", "name", "type", "ttl", "records"];
    if !execute {
        return ctx.show(&Value::Array(summary), &columns);
    }
    if !ctx.client.dry_run {
        ctx.show(&Value::Array(summary), &columns)?;
        ctx.confirm(&format!("apply {} change(s) to {id}", changes.len()))?;
    }
    let sets: Vec<RrSet> = changes.into_iter().map(|c| c.1).collect();
    let body = json!({ "rrsets": sets });
    let reply = ctx.client.write(Method::PATCH, &ctx.client.path(&["zones", &id]), &[], Some(&body))?;
    ctx.done(reply, "changes applied")
}
