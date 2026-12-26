use reqwest::Method;
use serde_json::{Value, json};

use super::{Ctx, zone};
use crate::{
    Error, Result,
    cli::{Edit, RecordCmd, Rr},
    dns,
    models::{Comment, Record, RrSet},
};

struct Target {
    zone: String,
    id: String,
    name: String,
    rtype: String,
}

impl Target {
    fn new(ctx: &Ctx, rr: &Rr) -> Result<Self> {
        Ok(Self {
            zone: rr.zone.clone(),
            id: ctx.zone_id(&rr.zone)?,
            name: dns::record_name(&rr.name, &rr.zone)?,
            rtype: rr.rtype.to_ascii_uppercase(),
        })
    }

    fn current(&self, ctx: &Ctx) -> Result<Option<RrSet>> {
        let set = zone::fetch(ctx, &self.zone)?.rrsets.into_iter().find(|s| {
            s.name.eq_ignore_ascii_case(&self.name) && s.rtype == self.rtype
        });
        Ok(set)
    }

    fn existing(&self, ctx: &Ctx) -> Result<RrSet> {
        self.current(ctx)?.ok_or_else(|| Error::Api {
            status: 404,
            message: format!("{} {} not found", self.name, self.rtype),
        })
    }

    fn change(&self, changetype: &str) -> RrSet {
        RrSet {
            name: self.name.clone(),
            rtype: self.rtype.clone(),
            changetype: Some(changetype.into()),
            ..RrSet::default()
        }
    }

    fn patch(&self, ctx: &Ctx, sets: Vec<RrSet>) -> Result<()> {
        let body = json!({ "rrsets": sets });
        let path = ctx.client.path(&["zones", &self.id]);
        let reply = ctx.client.write(Method::PATCH, &path, &[], Some(&body))?;
        ctx.done(reply, "records updated")
    }
}

fn records(target: &Target, edit: &Edit) -> Vec<Record> {
    edit.contents
        .iter()
        .map(|c| Record {
            content: if edit.raw { c.clone() } else { dns::content(&target.rtype, c) },
            disabled: false,
        })
        .collect()
}

pub(crate) fn run(ctx: &Ctx, command: RecordCmd) -> Result<()> {
    match command {
        RecordCmd::List { zone: z, name, rtype } => list(ctx, &z, name, rtype),
        RecordCmd::Set(edit) => {
            let t = Target::new(ctx, &edit.rr)?;
            let ttl = match edit.ttl {
                Some(v) => v,
                None => t.current(ctx)?.and_then(|s| s.ttl).unwrap_or(3600),
            };
            let mut set = t.change("REPLACE");
            set.ttl = Some(ttl);
            set.records = Some(records(&t, &edit));
            t.patch(ctx, vec![set])
        }
        RecordCmd::Add(edit) => {
            let t = Target::new(ctx, &edit.rr)?;
            let current = if edit.ttl.is_none() || edit.compat { t.current(ctx)? } else { None };
            let ttl = edit.ttl.or_else(|| current.as_ref().and_then(|s| s.ttl)).unwrap_or(3600);
            let new = records(&t, &edit);
            let sets = if edit.compat {
                let mut all = current.and_then(|s| s.records).unwrap_or_default();
                for r in new {
                    if !all.iter().any(|a| a.content == r.content) {
                        all.push(r);
                    }
                }
                let mut set = t.change("REPLACE");
                set.ttl = Some(ttl);
                set.records = Some(all);
                vec![set]
            } else {
                new.into_iter()
                    .map(|r| {
                        let mut set = t.change("EXTEND");
                        set.ttl = Some(ttl);
                        set.records = Some(vec![r]);
                        set
                    })
                    .collect()
            };
            t.patch(ctx, sets)
        }
        RecordCmd::Remove(edit) => {
            let t = Target::new(ctx, &edit.rr)?;
            let gone = records(&t, &edit);
            let sets = if edit.compat {
                let current = t.existing(ctx)?;
                let mut left = current.records.unwrap_or_default();
                left.retain(|r| !gone.iter().any(|g| g.content == r.content));
                let mut set = t.change(if left.is_empty() { "DELETE" } else { "REPLACE" });
                if !left.is_empty() {
                    set.ttl = edit.ttl.or(current.ttl);
                    set.records = Some(left);
                }
                vec![set]
            } else {
                gone.into_iter()
                    .map(|r| {
                        let mut set = t.change("PRUNE");
                        set.records = Some(vec![r]);
                        set
                    })
                    .collect()
            };
            t.patch(ctx, sets)
        }
        RecordCmd::Delete(rr) => {
            let t = Target::new(ctx, &rr)?;
            ctx.confirm(&format!("delete {} {}", t.name, t.rtype))?;
            t.patch(ctx, vec![t.change("DELETE")])
        }
        RecordCmd::Enable(rr) => toggle(ctx, &rr, false),
        RecordCmd::Disable(rr) => toggle(ctx, &rr, true),
        RecordCmd::Comment { rr, text, clear, account } => {
            let t = Target::new(ctx, &rr)?;
            let comments = match text {
                Some(content) if !clear => vec![Comment { content, account, modified_at: None }],
                _ => Vec::new(),
            };
            // Without a `records` member the server leaves the records untouched.
            let mut set = t.change("REPLACE");
            set.comments = Some(comments);
            t.patch(ctx, vec![set])
        }
    }
}

fn toggle(ctx: &Ctx, rr: &Rr, disabled: bool) -> Result<()> {
    let t = Target::new(ctx, rr)?;
    let current = t.existing(ctx)?;
    let mut all = current.records.unwrap_or_default();
    for r in &mut all {
        r.disabled = disabled;
    }
    let mut set = t.change("REPLACE");
    set.ttl = current.ttl;
    set.records = Some(all);
    t.patch(ctx, vec![set])
}

fn list(ctx: &Ctx, z: &str, name: Option<String>, rtype: Option<String>) -> Result<()> {
    let name = name.map(|n| dns::record_name(&n, z)).transpose()?;
    let mut rows = Vec::new();
    for set in zone::fetch(ctx, z)?.rrsets {
        if name.as_ref().is_some_and(|n| !n.eq_ignore_ascii_case(&set.name))
            || rtype.as_ref().is_some_and(|t| !t.eq_ignore_ascii_case(&set.rtype))
        {
            continue;
        }
        let comment: Vec<String> = set.comments.iter().flatten().map(|c| c.content.clone()).collect();
        for r in set.records.iter().flatten() {
            rows.push(json!({"name": set.name, "type": set.rtype, "ttl": set.ttl,
                "content": r.content, "disabled": r.disabled, "comment": comment}));
        }
    }
    ctx.show(&Value::Array(rows), &["name", "type", "ttl", "content", "disabled", "comment"])
}
