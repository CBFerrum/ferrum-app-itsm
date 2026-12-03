//! Paging an incident's assignment group on their phones (S2-I1, `design/S2-S5-comms.md` I1 and 2.2.8 "ITSM paging"): every
//! member of the group is sent the message `itsm.page` in the app, as the notification kind `itsm.page` (a push unless the
//! person chose otherwise), and by text where a text channel is on and they have a number. The platform's messages send it
//! after the commit; nothing goes unless the incident's change commits.
//!
//! * `page` on an incident: the Service Desk or a Change Manager presses it; a second page within a minute is refused.
//! * A major incident (declared, or a P1 on a critical item) pages its group once, as the system, when it becomes major.

use crate::obj;
use chrono::{Duration, Utc};
use ferrum_domain::util::{elevated, id, s};
use ferrum_kernel::messages::{self, Message, Notice, Recipient};
use ferrum_kernel::{Ctx, Doc, Error, HookCtx, Result};
use serde_json::{Map, Value, json};
use uuid::Uuid;

/// The message template, and the notification kind it is sent as (`app.yaml` `shell.notification`).
const PAGE: &str = "itsm.page";
/// A page within this many seconds of the last is refused.
const AGAIN_SECONDS: i64 = 60;

/// The action `page` on an incident.
pub(crate) async fn page(hc: &mut HookCtx<'_>, doc: &Doc) -> Result<Value> {
    // An action carrying no effects cannot name its roles in the package (2b5a81a): the handler checks them.
    if !(hc.ctx.is_admin || hc.ctx.is_system || hc.ctx.roles.iter().any(|r| r == "Service Desk" || r == "Change Manager")) {
        return Err(Error::Forbidden("the service desk pages a group".into()));
    }
    let incident = id(doc, "id").ok_or_else(|| Error::internal("an incident without an id"))?;
    if crate::at(doc, "paged_at").is_some_and(|t| Utc::now() - t < Duration::seconds(AGAIN_SECONDS)) {
        return Err(Error::Conflict("this incident was paged a moment ago".into()));
    }
    let by = if hc.ctx.full_name.is_empty() { hc.ctx.email.clone() } else { hc.ctx.full_name.clone() };
    let paged = send(hc, incident, doc, &by, false).await?.ok_or_else(|| Error::invalid("its assignment group has no members"))?;
    Ok(json!({"paged": paged}))
}

/// A save that made the incident major pages its group once, as the system (never again once it was paged). A group with
/// no members pages no one, and the save stands.
pub(crate) async fn on_major(hc: &mut HookCtx<'_>, doc: &Doc, old: Option<&Doc>) -> Result<()> {
    let major = |d: &Doc| d.get("major").and_then(Value::as_bool) == Some(true);
    if !major(doc) || old.is_some_and(major) || id(doc, "assignment_group").is_none() || s(doc, "paged_at").is_some() {
        return Ok(());
    }
    let Some(incident) = id(doc, "id") else { return Ok(()) };
    send(hc, incident, doc, "IT Services", true).await?;
    Ok(())
}

/// The page itself: the active group's members are sent the page and the incident keeps when it was paged. `None` when the
/// group has no members (nothing is sent, nothing kept).
async fn send(hc: &mut HookCtx<'_>, incident: Uuid, doc: &Doc, by: &str, as_system: bool) -> Result<Option<usize>> {
    let group = id(doc, "assignment_group").ok_or_else(|| Error::invalid("its assignment group has no members"))?;
    let members: Vec<String> = sqlx::query_scalar(
        "select distinct lower(m.member) from e_it_group__members m join e_it_group g on g.tenant_id = m.tenant_id and g.id = m.parent_id \
         where m.tenant_id = $1 and m.parent_id = $2 and coalesce(g.active, true) order by 1",
    )
    .bind(hc.ctx.tenant)
    .bind(group)
    .fetch_all(&mut **hc.tx)
    .await?;
    if members.is_empty() {
        return Ok(None);
    }
    // A member's number is the one the group's on-call roster gives them, where the connector with Telecom keeps one: a
    // workspace person's account has none.
    let phones: Vec<(String, String)> = if hc.ctx.schema.packages.iter().any(|p| p == crate::voice::PACKAGE) {
        sqlx::query_as("select lower(person), phone from e_on_call_person where tenant_id = $1 and it_group = $2 order by position")
            .bind(hc.ctx.tenant)
            .bind(group)
            .fetch_all(&mut **hc.tx)
            .await?
    } else {
        vec![]
    };
    let phone = |a: &str| phones.iter().find(|(p, _)| p == a).map(|(_, n)| n.clone());
    let mut values = Map::new();
    values.insert("by".into(), json!(by));
    let m = Message {
        template: PAGE.into(),
        entity: Some("Incident".into()),
        record: Some(incident),
        to: members.iter().map(|a| Recipient { email: Some(a.clone()), phone: phone(a), ..Default::default() }).collect(),
        channels: vec![],
        all: true,
        values,
        notice: Some(Notice { kind: PAGE.into(), default: "push".into() }),
        ..Default::default()
    };
    // Sent as the person who pressed it, or as the system for a major incident's own page; `paged_at` is read-only to people.
    let system: Ctx = elevated(hc.ctx);
    messages::send(hc.kernel, hc.tx, if as_system { &system } else { hc.ctx }, &m).await?;
    hc.kernel.set_values_tx(&system, hc.tx, "Incident", incident, obj(json!({"paged_at": Utc::now().to_rfc3339()}))).await?;
    Ok(Some(members.len()))
}
