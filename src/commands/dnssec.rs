use std::fs;

use reqwest::Method;
use serde_json::{Map, Value, json};

use super::Ctx;
use crate::{
    Result,
    cli::{DnssecCmd, KeyRef, KeyType},
};

fn keytype(k: KeyType) -> &'static str {
    match k {
        KeyType::Ksk => "ksk",
        KeyType::Zsk => "zsk",
        KeyType::Csk => "csk",
    }
}

fn keys(ctx: &Ctx, zone: &str) -> Result<Value> {
    let id = ctx.zone_id(zone)?;
    ctx.client.get(&ctx.client.path(&["zones", &id, "cryptokeys"]), &[])
}

fn create(ctx: &Ctx, zone: &str, body: &Value) -> Result<()> {
    let id = ctx.zone_id(zone)?;
    let path = ctx.client.path(&["zones", &id, "cryptokeys"]);
    let mut reply = ctx.client.write(Method::POST, &path, &[], Some(body))?;
    if let Some(Value::Object(map)) = &mut reply {
        map.remove("privatekey");
    }
    ctx.done(reply, "key created")
}

/// The API requires `active`, so the other flag is read first and preserved.
fn flags(ctx: &Ctx, key: &KeyRef, active: Option<bool>, published: Option<bool>) -> Result<()> {
    let id = ctx.zone_id(&key.zone)?;
    let number = key.id.to_string();
    let path = ctx.client.path(&["zones", &id, "cryptokeys", &number]);
    let now = ctx.client.get(&path, &[])?;
    let body = json!({
        "active": active.unwrap_or_else(|| now["active"].as_bool().unwrap_or(false)),
        "published": published.unwrap_or_else(|| now["published"].as_bool().unwrap_or(true)),
    });
    let reply = ctx.client.write(Method::PUT, &path, &[], Some(&body))?;
    ctx.done(reply, "key updated")
}

fn signing(ctx: &Ctx, zone: &str, on: bool) -> Result<()> {
    let id = ctx.zone_id(zone)?;
    let body = json!({ "dnssec": on });
    let reply = ctx.client.write(Method::PUT, &ctx.client.path(&["zones", &id]), &[], Some(&body))?;
    ctx.done(reply, if on { "DNSSEC enabled" } else { "DNSSEC disabled" })
}

pub(crate) fn run(ctx: &Ctx, command: DnssecCmd) -> Result<()> {
    match command {
        DnssecCmd::List { zone } => ctx.show(
            &keys(ctx, &zone)?,
            &["id", "keytype", "active", "published", "algorithm", "bits"],
        ),
        DnssecCmd::Ds { zone } => {
            let all = keys(ctx, &zone)?;
            for key in all.as_array().into_iter().flatten() {
                for ds in key["ds"].as_array().into_iter().flatten() {
                    if let Some(text) = ds.as_str() {
                        crate::output::line(&crate::output::clean(text))?;
                    }
                }
            }
            Ok(())
        }
        DnssecCmd::Show { key, show_private } => {
            let id = ctx.zone_id(&key.zone)?;
            let number = key.id.to_string();
            let path = ctx.client.path(&["zones", &id, "cryptokeys", &number]);
            let mut value = ctx.client.get(&path, &[])?;
            if !show_private && let Some(map) = value.as_object_mut() {
                map.remove("privatekey");
            }
            ctx.show(&value, &[])
        }
        DnssecCmd::Add { zone, keytype: k, algorithm, bits, inactive, unpublished } => {
            let mut body = Map::new();
            body.insert("keytype".into(), keytype(k).into());
            body.insert("active".into(), (!inactive).into());
            body.insert("published".into(), (!unpublished).into());
            if let Some(a) = algorithm {
                body.insert("algorithm".into(), a.into());
            }
            if let Some(b) = bits {
                body.insert("bits".into(), b.into());
            }
            create(ctx, &zone, &Value::Object(body))
        }
        DnssecCmd::Import { zone, file, keytype: k, inactive } => {
            let body = json!({
                "keytype": keytype(k),
                "active": !inactive,
                "privatekey": fs::read_to_string(file)?,
            });
            create(ctx, &zone, &body)
        }
        DnssecCmd::Activate(key) => flags(ctx, &key, Some(true), None),
        DnssecCmd::Deactivate(key) => {
            ctx.confirm(&format!("deactivate key {}", key.id))?;
            flags(ctx, &key, Some(false), None)
        }
        DnssecCmd::Publish(key) => flags(ctx, &key, None, Some(true)),
        DnssecCmd::Unpublish(key) => {
            ctx.confirm(&format!("unpublish key {}", key.id))?;
            flags(ctx, &key, None, Some(false))
        }
        DnssecCmd::Delete(key) => {
            let id = ctx.zone_id(&key.zone)?;
            ctx.confirm(&format!("delete key {} of {id}", key.id))?;
            let number = key.id.to_string();
            let path = ctx.client.path(&["zones", &id, "cryptokeys", &number]);
            let reply = ctx.client.write(Method::DELETE, &path, &[], None)?;
            ctx.done(reply, "key deleted")
        }
        DnssecCmd::Enable { zone } => signing(ctx, &zone, true),
        DnssecCmd::Disable { zone } => {
            ctx.confirm(&format!("remove DNSSEC from {zone}"))?;
            signing(ctx, &zone, false)
        }
    }
}
