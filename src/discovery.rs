//! Discovery: what network scanners, cloud inventories and agents find. A source is a record (`DiscoverySource`) a
//! Configuration Manager registers, with a priority, how many days until an item it no longer reports is not seen, and
//! whether such an item is flagged or retired. Each item is reported by the source's operation
//! `itsm.discovery_source.report_item`, one item per call, by an agent through the gate or by a tool posting a whole
//! report to `POST /api/app/itsm/discovery` with the account of a Discovery Agent (an API key, for a tool), which calls
//! that operation once per item and writes nothing itself:
//!
//! ```json
//! {"source": "scanner-dc1", "items": [{"key": "srv-7", "name": "db-server-1", "type": "Server",
//!   "serial_number": "SN-1", "location": "DC1", "environment": "Production",
//!   "details": {"os": "Debian 13", "ip": "10.0.0.7"}, "runs_on": "host-2", "depends_on": "db-1", "connects_to": "sw-1"}]}
//! ```
//!
//! An item is the one its source reported under its key before, else the one with its serial number, else the one with
//! its name, unless a source at least as strong reports that one (the lower priority number is the stronger); otherwise
//! it is new, and Live. What a source says (type, serial number, location, environment, details) is kept; what people
//! keep (its name, owner, criticality, status, notes and the relations they set) is not touched. `runs_on`,
//! `depends_on` and `connects_to` name another item of the same source and add that relation when it is missing, never
//! one that would loop. An item its source has not reported for the source's days is marked not seen since its last
//! day and its owner told, and retired as well where the source says so.

use crate::obj;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use ferrum_domain::reports::ReportSource;
use ferrum_domain::util::{elevated, id, rows, s};
use ferrum_kernel::capability::Invocation;
use ferrum_kernel::{Ctx, Doc, DocHook, Error, Filter, HookCtx, Kernel, ListQuery, Result, Site, SiteRequest, SiteResponse, Tx, notify};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

/// Items in one report, at most.
const MAX_ITEMS: usize = 500;
/// Days without a report before an item is marked not seen, where its source has no record of its own.
const MISSING_DAYS: i64 = 7;
/// The priority of a source that has no record: weaker than any registered one.
const UNREGISTERED: i64 = 100;
const TYPES: &[&str] = &["Business Service", "Application", "Server", "Database", "Network Device", "Laptop", "Other"];
const ENVIRONMENTS: &[&str] = &["Production", "Staging", "Test", "Development"];
/// The relations a source may report: (its parameter, the relation's kind).
const RELATIONS: [(&str, &str); 3] = [("runs_on", "Runs On"), ("depends_on", "Depends On"), ("connects_to", "Connects To")];
/// The operation every report goes through.
const REPORT_ITEM: &str = "itsm.discovery_source.report_item";

#[derive(Debug, Deserialize)]
pub(crate) struct Report {
    pub source: String,
    pub items: Vec<Found>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Found {
    pub key: String,
    pub name: String,
    #[serde(default, rename = "type")]
    pub ci_type: Option<String>,
    #[serde(default)]
    pub serial_number: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    #[serde(default)]
    pub environment: Option<String>,
    #[serde(default)]
    pub details: Option<Value>,
    #[serde(default)]
    pub runs_on: Option<String>,
    #[serde(default)]
    pub depends_on: Option<String>,
    #[serde(default)]
    pub connects_to: Option<String>,
}

/// Why a source's name is refused, if it is.
fn check_name(source: &str) -> std::result::Result<(), String> {
    if source.is_empty() || source.len() > 60 || !source.chars().all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c)) {
        return Err("source is 1 to 60 letters, digits, spaces, dots, dashes or underscores".into());
    }
    Ok(())
}

/// Why a report is refused as a whole, if it is.
pub(crate) fn check(r: &Report) -> std::result::Result<(), String> {
    check_name(r.source.trim())?;
    if r.items.is_empty() || r.items.len() > MAX_ITEMS {
        return Err(format!("a report has 1 to {MAX_ITEMS} items"));
    }
    Ok(())
}

/// Why an item is refused, if it is.
pub(crate) fn check_item(f: &Found) -> std::result::Result<(), String> {
    if f.key.trim().is_empty() || f.key.len() > 200 {
        return Err("key is 1 to 200 characters".into());
    }
    if f.name.trim().is_empty() || f.name.len() > 140 {
        return Err("name is 1 to 140 characters".into());
    }
    if let Some(t) = f.ci_type.as_deref().filter(|t| !TYPES.contains(t)) {
        return Err(format!("type {t} is not one of {}", TYPES.join(", ")));
    }
    if let Some(e) = f.environment.as_deref().filter(|e| !ENVIRONMENTS.contains(e)) {
        return Err(format!("environment {e} is not one of {}", ENVIRONMENTS.join(", ")));
    }
    if f.details.as_ref().is_some_and(|d| !d.is_object()) {
        return Err("details are an object".into());
    }
    Ok(())
}

/// An item as the operation is given it: `details` as the text of a JSON object (a parameter is text, never an object).
fn params_of(f: &Found) -> Value {
    let mut p = Map::new();
    p.insert("key".into(), json!(f.key));
    p.insert("name".into(), json!(f.name));
    for (k, v) in [
        ("type", &f.ci_type),
        ("serial_number", &f.serial_number),
        ("location", &f.location),
        ("environment", &f.environment),
        ("runs_on", &f.runs_on),
        ("depends_on", &f.depends_on),
        ("connects_to", &f.connects_to),
    ] {
        if let Some(v) = v {
            p.insert(k.into(), json!(v));
        }
    }
    if let Some(d) = &f.details {
        p.insert("details".into(), json!(d.to_string()));
    }
    Value::Object(p)
}

/// The operation's parameters as an item: `details` given as an object or as the text of one.
fn found_of(params: &Value) -> Result<Found> {
    let mut p = params.as_object().cloned().unwrap_or_default();
    if let Some(Value::String(text)) = p.get("details") {
        let parsed: Value = serde_json::from_str(text).map_err(|_| Error::field("details", "details are an object"))?;
        p.insert("details".into(), parsed);
    }
    p.retain(|_, v| !v.is_null());
    serde_json::from_value(Value::Object(p)).map_err(|e| Error::invalid(format!("not an item: {e}")))
}

pub struct DiscoverySite;

#[async_trait]
impl Site for DiscoverySite {
    async fn handle(&self, k: &Kernel, req: SiteRequest) -> Result<SiteResponse> {
        let user = req.user.as_ref().ok_or_else(|| Error::Unauthorized("sign in first".into()))?;
        // The change calendar, as the report gives it: `GET /calendar?from_date=&to_date=`.
        if (req.method.as_str(), req.path.trim_matches('/')) == ("GET", "calendar") {
            let params = req.query.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
            let out = crate::reports::ItsmReports.run(k, user, "itsm_change_calendar", &params).await?;
            return Ok(SiteResponse::json(200, &out));
        }
        // Known errors that fit what someone typed, as the person may read them (a portal person: the published ones):
        // `GET /suggest?q=`, for the incident form and the portal.
        if (req.method.as_str(), req.path.trim_matches('/')) == ("GET", "suggest") {
            let q = ListQuery { search: req.query.get("q").and_then(Value::as_str).map(str::to_string), limit: Some(5), ..Default::default() };
            let found = k.list(user, "KnownError", &q).await?;
            let rows: Vec<Value> = found.rows.iter().map(|r| json!({"id": r["id"], "title": r["title"], "workaround": r["workaround"]})).collect();
            return Ok(SiteResponse::json(200, &json!({"suggestions": rows})));
        }
        if (req.method.as_str(), req.path.trim_matches('/')) != ("POST", "discovery") {
            return Err(Error::NotFound(format!("IT Services endpoint {} {}", req.method, req.path)));
        }
        if !(user.is_admin || user.roles.iter().any(|r| r == "Discovery Agent" || r == "Configuration Manager")) {
            return Err(Error::Forbidden("discovery reports come from a Discovery Agent or a Configuration Manager".into()));
        }
        let report: Report = serde_json::from_slice(&req.body).map_err(|e| Error::invalid(format!("not a discovery report: {e}")))?;
        check(&report).map_err(Error::invalid)?;
        let base = req.headers.get("idempotency-key").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| Uuid::now_v7().to_string());
        let out = take(k, user, &report, &base).await?;
        Ok(SiteResponse::json(200, &out))
    }
}

/// Takes a report in, an item at a time through the source's operation, each under `{base}:{i}`:
/// `{created, updated, refused: [{key, error}]}`. Items naming another of the report that was not in yet are reported
/// again once every item is (`{base}:{i}:again`).
pub(crate) async fn take(k: &Kernel, user: &Ctx, report: &Report, base: &str) -> Result<Value> {
    let name = report.source.trim();
    let q = ListQuery { filters: vec![Filter::eq("source_name", name)], limit: Some(1), ..Default::default() };
    let source = k.list(user, "DiscoverySource", &q).await?.rows.into_iter().next().and_then(|r| r.get("id").and_then(Value::as_str).map(str::to_string));
    let source = source
        .ok_or_else(|| Error::invalid(format!("{name} is not a registered discovery source: a Configuration Manager adds it under Discovery Sources")))?;
    let call = |i: usize, f: &Found, again: bool| {
        let key = if again { format!("{base}:{i}:again") } else { format!("{base}:{i}") };
        Invocation::new(REPORT_ITEM, json!({"id": source, "params": params_of(f)})).key(key)
    };
    let (mut created, mut updated, mut repeated, mut refused) = (0, 0, 0, Vec::new());
    let mut later = Vec::new();
    for (i, f) in report.items.iter().enumerate() {
        match k.invoke(user, call(i, f, false)).await {
            Ok(r) => {
                // A repeat under the same key answers the receipt's record afresh, not what was done: it only counts.
                if r.repeated {
                    repeated += 1;
                    continue;
                }
                if r.result["created"] == json!(true) {
                    created += 1;
                } else {
                    updated += 1;
                }
                if related(&r.result, "unknown").next().is_some() {
                    later.push((i, f));
                }
                for (rel, why) in related(&r.result, "refused") {
                    refused.push(json!({"key": f.key, "error": format!("{rel}: {why}")}));
                }
            }
            Err(e) => refused.push(json!({"key": f.key, "error": said(&e)})),
        }
    }
    for (i, f) in later {
        match k.invoke(user, call(i, f, true)).await {
            Ok(r) => {
                for (rel, _) in related(&r.result, "unknown") {
                    let host = f.relation(rel).unwrap_or_default();
                    refused.push(json!({"key": f.key, "error": format!("{rel}: {name} reports no item {host}")}));
                }
                for (rel, why) in related(&r.result, "refused") {
                    refused.push(json!({"key": f.key, "error": format!("{rel}: {why}")}));
                }
            }
            Err(e) => refused.push(json!({"key": f.key, "error": said(&e)})),
        }
    }
    Ok(json!({"created": created, "updated": updated, "repeated": repeated, "refused": refused}))
}

impl Found {
    fn relation(&self, name: &str) -> Option<&str> {
        match name {
            "runs_on" => self.runs_on.as_deref(),
            "depends_on" => self.depends_on.as_deref(),
            "connects_to" => self.connects_to.as_deref(),
            _ => None,
        }
        .map(str::trim)
        .filter(|v| !v.is_empty())
    }
}

/// The relations an answer says are `outcome` (`unknown`, or `refused` with why), as (relation, why).
fn related<'a>(answer: &'a Value, outcome: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    answer["relations"].as_object().into_iter().flatten().filter_map(move |(rel, v)| {
        let v = v.as_str()?;
        if v == outcome { Some((rel.as_str(), "")) } else { v.strip_prefix(outcome).and_then(|r| r.strip_prefix(": ")).map(|why| (rel.as_str(), why)) }
    })
}

/// An error as a tool reads it, a refused field's message included.
fn said(e: &Error) -> String {
    match e {
        Error::Validation(fields) => fields.iter().map(|f| format!("{}: {}", f.field, f.message)).collect::<Vec<_>>().join("; "),
        other => other.to_string(),
    }
}

/// A discovery source: its name is what a tool calls it; its one operation takes one item it reports.
pub struct SourceHook;

#[async_trait]
impl DocHook for SourceHook {
    fn name(&self) -> &'static str {
        "itsm.discovery_source"
    }

    async fn validate(&self, _hc: &mut HookCtx<'_>, doc: &Doc) -> Result<()> {
        check_name(s(doc, "source_name").unwrap_or_default().trim()).map_err(|m| Error::field("source_name", m))
    }

    async fn action(&self, hc: &mut HookCtx<'_>, name: &str, doc: &Doc, params: &Value) -> Result<Option<Value>> {
        if name != "report_item" {
            return Ok(None);
        }
        // Declared `permission: read` so a tool's account, which only reads its source, may press it (class D of the
        // read-actions registry): the narrower right is checked here, and the source itself is never written.
        if !(hc.ctx.is_admin || hc.ctx.roles.iter().any(|r| r == "Discovery Agent" || r == "Configuration Manager")) {
            return Err(Error::Forbidden("discovery reports come from a Discovery Agent or a Configuration Manager".into()));
        }
        let f = found_of(params)?;
        check_item(&f).map_err(Error::invalid)?;
        let source = s(doc, "source_name").unwrap_or_default().trim().to_string();
        let priority = doc.get("priority").and_then(Value::as_i64).unwrap_or(10);
        let ctx = elevated(hc.ctx);
        let now = Utc::now();
        let (ci, created) = upsert(hc, &ctx, &source, priority, &f, now).await?;
        let mut relations = Map::new();
        for (param, kind) in RELATIONS {
            if let Some(other) = f.relation(param) {
                relations.insert(param.into(), json!(relate(hc, &ctx, &source, ci, kind, other).await?));
            }
        }
        let number = hc.kernel.get_tx(&ctx, hc.tx, "ConfigurationItem", ci, false).await?.get("number").cloned().unwrap_or(Value::Null);
        Ok(Some(json!({"entity": "ConfigurationItem", "id": ci, "number": number, "created": created, "relations": relations})))
    }
}

/// The one item that `filters` find, if one does.
async fn one(hc: &mut HookCtx<'_>, ctx: &Ctx, filters: &[Filter]) -> Result<Vec<Doc>> {
    hc.kernel.find_tx(ctx, hc.tx, "ConfigurationItem", filters, None, 2).await
}

/// The priority of source `name` (the lower the stronger); one without a record counts as the weakest.
async fn priority_of(hc: &mut HookCtx<'_>, name: &str) -> Result<i64> {
    let p: Option<Option<i64>> = sqlx::query_scalar("select priority::bigint from e_discovery_source where tenant_id = $1 and source_name = $2")
        .bind(hc.ctx.tenant)
        .bind(name)
        .fetch_optional(&mut **hc.tx)
        .await?;
    Ok(p.flatten().unwrap_or(UNREGISTERED))
}

/// The item a source reports, taken in: (its id, whether it is new).
async fn upsert(hc: &mut HookCtx<'_>, ctx: &Ctx, source: &str, priority: i64, f: &Found, now: DateTime<Utc>) -> Result<(Uuid, bool)> {
    let key = f.key.trim();
    let serial = f.serial_number.as_deref().map(str::trim).filter(|v| !v.is_empty());
    let mut found = one(hc, ctx, &[Filter::eq("discovered_by", source), Filter::eq("discovery_key", key)]).await?.into_iter().next();
    if found.is_none()
        && let Some(sn) = serial
    {
        let by_serial = one(hc, ctx, &[Filter::eq("serial_number", sn)]).await?;
        if let [only] = by_serial.as_slice()
            && may_take(hc, only, source, priority).await?
        {
            found = Some(only.clone());
        }
    }
    if found.is_none() {
        let by_name = one(hc, ctx, &[Filter::eq("ci_name", f.name.trim())]).await?;
        if let Some(named) = by_name.into_iter().next() {
            if !may_take(hc, &named, source, priority).await? {
                return Err(Error::invalid(format!("{} is reported by {}, another source", f.name.trim(), s(&named, "discovered_by").unwrap_or_default())));
            }
            found = Some(named);
        }
    }
    let mut v = obj(json!({"discovered_by": source, "discovery_key": key, "last_seen_at": now.to_rfc3339(), "missing_since": null}));
    for (field, given) in
        [("ci_type", f.ci_type.as_deref()), ("serial_number", serial), ("location", f.location.as_deref()), ("environment", f.environment.as_deref())]
    {
        if let Some(given) = given.map(str::trim).filter(|g| !g.is_empty()) {
            v.insert(field.into(), json!(given));
        }
    }
    if let Some(details) = &f.details {
        v.insert("discovered".into(), details.clone());
    }
    match found {
        Some(ci) => {
            let me = id(&ci, "id").ok_or_else(|| Error::internal("an item without an id"))?;
            hc.kernel.update_tx(ctx, hc.tx, "ConfigurationItem", me, v, None).await?;
            Ok((me, false))
        }
        None => {
            v.insert("ci_name".into(), json!(f.name.trim()));
            v.insert("status".into(), json!("Live"));
            let made = hc.kernel.insert_tx(ctx, hc.tx, "ConfigurationItem", v).await?;
            Ok((id(&made, "id").ok_or_else(|| Error::internal("an item without an id"))?, true))
        }
    }
}

/// Whether `source` (of `priority`) may take item `c`: nobody's, its own, or a weaker source's.
async fn may_take(hc: &mut HookCtx<'_>, c: &Doc, source: &str, priority: i64) -> Result<bool> {
    match s(c, "discovered_by") {
        None => Ok(true),
        Some(by) if by == source => Ok(true),
        Some(by) => Ok(priority_of(hc, by).await? > priority),
    }
}

/// `ci` relates (`kind`) to the item its source calls `other`: `linked` when added now, `already` when there, `unknown`
/// when the source has reported no such item yet, `refused: why` when the item's own rules refuse it (a loop), which
/// leaves the item as reported.
async fn relate(hc: &mut HookCtx<'_>, ctx: &Ctx, source: &str, ci: Uuid, kind: &str, other: &str) -> Result<String> {
    let Some(target) =
        one(hc, ctx, &[Filter::eq("discovered_by", source), Filter::eq("discovery_key", other)]).await?.into_iter().next().and_then(|d| id(&d, "id"))
    else {
        return Ok("unknown".into());
    };
    let me = hc.kernel.get_tx(ctx, hc.tx, "ConfigurationItem", ci, false).await?;
    let mut relations = rows(&me, "relations");
    if relations.iter().any(|r| s(r, "kind") == Some(kind) && id(r, "target") == Some(target)) {
        return Ok("already".into());
    }
    relations.push(obj(json!({"kind": kind, "target": target.to_string()})));
    // A relation the item refuses is the source's mistake, not the item's: the report of the item stands.
    sqlx::query("savepoint itsm_relate").execute(&mut **hc.tx).await?;
    match hc.kernel.update_tx(ctx, hc.tx, "ConfigurationItem", ci, obj(json!({"relations": relations})), None).await {
        Ok(_) => {
            sqlx::query("release savepoint itsm_relate").execute(&mut **hc.tx).await?;
            Ok("linked".into())
        }
        Err(e @ (Error::Invalid(_) | Error::Validation(_))) => {
            sqlx::query("rollback to savepoint itsm_relate").execute(&mut **hc.tx).await?;
            Ok(format!("refused: {}", said(&e)))
        }
        Err(e) => Err(e),
    }
}

/// Items their source has not reported for its days (7 for a source with no record), as of `now`: marked not seen
/// since the day it last did, retired as well where the source says so, and their owner told, once.
pub(crate) async fn mark_missing(k: &Kernel, ctx: &Ctx, tx: &mut Tx, now: DateTime<Utc>) -> Result<usize> {
    let gone: Vec<(Uuid, String, Option<String>, DateTime<Utc>, bool)> = sqlx::query_as(
        "select i.id, i.ci_name, i.owner::text, i.last_seen_at, coalesce(s.on_missing = 'Retire', false) from e_configuration_item i \
         left join e_discovery_source s on s.tenant_id = i.tenant_id and s.source_name = i.discovered_by \
         where i.tenant_id = $1 and i.discovered_by is not null and i.missing_since is null and i.status <> 'Retired' \
         and i.last_seen_at < $2 - make_interval(days => coalesce(s.missing_days, $3)::int) order by i.id",
    )
    .bind(ctx.tenant)
    .bind(now)
    .bind(MISSING_DAYS)
    .fetch_all(&mut **tx)
    .await?;
    for (ci, name, owner, seen, retire) in &gone {
        let mut v = json!({"missing_since": seen.date_naive().to_string()});
        if *retire {
            v["status"] = json!("Retired");
        }
        k.set_values_tx(ctx, tx, "ConfigurationItem", *ci, obj(v)).await?;
        let user: Option<Uuid> = sqlx::query_scalar("select id from app_user where tenant_id = $1 and is_active and lower(email::text) = lower($2)")
            .bind(ctx.tenant)
            .bind(owner.as_deref().unwrap_or_default())
            .fetch_optional(&mut **tx)
            .await?;
        if let Some(user) = user {
            let title = format!("Not seen by discovery since {}: {name}", seen.date_naive());
            notify::send_kind(tx, ctx.tenant, user, "itsm.missing", "inapp", &title, None, Some("ConfigurationItem"), Some(*ci)).await?;
        }
    }
    Ok(gone.len())
}

/// A source for each name items are discovered by that has no record (a workspace whose tools reported before sources
/// were records): active, priority 10, 7 days, flagged, so those tools keep being listened to.
pub(crate) async fn ensure_sources(k: &Kernel, ctx: &Ctx, tx: &mut Tx) -> Result<usize> {
    let names: Vec<String> = sqlx::query_scalar(
        "select distinct i.discovered_by from e_configuration_item i where i.tenant_id = $1 and i.discovered_by is not null \
         and not exists (select 1 from e_discovery_source s where s.tenant_id = $1 and s.source_name = i.discovered_by) order by 1",
    )
    .bind(ctx.tenant)
    .fetch_all(&mut **tx)
    .await?;
    for name in &names {
        k.insert_tx(ctx, tx, "DiscoverySource", obj(json!({"source_name": name}))).await?;
    }
    Ok(names.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(v: Value) -> Found {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn what_a_report_may_say() {
        let item = json!({"key": "k", "name": "n"});
        assert!(check(&Report { source: "scanner-dc1".into(), items: vec![found(item.clone())] }).is_ok());
        assert!(check(&Report { source: "bad/source".into(), items: vec![found(item.clone())] }).is_err());
        assert!(check(&Report { source: "s".into(), items: vec![] }).is_err());
        assert!(check(&Report { source: "s".into(), items: (0..=MAX_ITEMS).map(|_| found(item.clone())).collect() }).is_err());
        assert!(check_item(&found(json!({"key": "k", "name": "db", "type": "Server", "environment": "Test", "details": {"os": "x"}}))).is_ok());
        assert!(check_item(&found(json!({"key": " ", "name": "db"}))).is_err());
        assert!(check_item(&found(json!({"key": "k", "name": ""}))).is_err());
        assert!(check_item(&found(json!({"key": "k", "name": "db", "type": "Toaster"}))).unwrap_err().contains("not one of"));
        assert!(check_item(&found(json!({"key": "k", "name": "db", "environment": "Prod"}))).is_err());
        assert!(check_item(&found(json!({"key": "k", "name": "db", "details": [1]}))).is_err());
    }
}
