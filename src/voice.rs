//! Paging the on-call engineer by a call (the connector `itsm_telecom`, Ferrum design S17 7.4). An assignment group has a
//! roster (`OnCallPerson`: who, their number, in what order). `page_on_call` on an incident asks Telecom, through its
//! operation `telecom.telecom_call.create` at the platform's gate (IT Services' own handle, `keys.rs`), to call the next
//! person on the roster: the call reads the incident out and asks for 1 to take it or 2 to pass it on. Telecom places the
//! call after the commit and says what happened in its events, which the sink below hears:
//!
//! * the person pressed 1 (the script's `acknowledged` step): the incident is taken through its own action `acknowledge`
//!   (In Progress, the person its assignee when it had none), once;
//! * they pressed 2, pressed nothing (`passed_on`), or the call ended Busy, No Answer, Failed or Canceled: the next
//!   person is called, and when the roster has no more the incident says nobody is left.
//!
//! A call of Telecom's simulator counts only in a sandbox (`sandbox` in the event): a simulated press in production takes
//! nothing and calls no one. Only the call the incident waits on is heard, once: a repeat of an event, or one of an
//! earlier call, finds the incident moved on.

use crate::obj;
use async_trait::async_trait;
use chrono::Utc;
use ferrum_domain::util::{id, s, sys};
use ferrum_kernel::capability::Invocation;
use ferrum_kernel::outbox::Event;
use ferrum_kernel::{Ctx, Doc, DocHook, Error, EventSink, HookCtx, Kernel, Result, Tx};
use serde_json::{Value, json};
use uuid::Uuid;

/// The package that gives incidents their roster and this action; the hook and the sink exist only where it is installed.
pub(crate) const PACKAGE: &str = "itsm_telecom";
/// Telecom's operation that places a call (the `uses` of the package `itsm_telecom`).
const CREATE: &str = "telecom.telecom_call.create";
/// The incident's own action a press of 1 goes through.
const ACKNOWLEDGE: &str = "itsm.incident.acknowledge";
/// What the call asks, as data Telecom runs (design S17 2.4). Pressing 1 reaches `taken`, 2 or nothing `passed`; each says so
/// in an event (`telecom.call_step`, its `event`) and never names the key.
const SCRIPT: &str = r#"[
  {"name": "hello", "say": {"text": "Incident {{ inputs.number }}, priority {{ inputs.priority }}. {{ inputs.title }}."}},
  {"name": "ask", "gather": {"input": ["dtmf"], "num_digits": 1, "timeout_seconds": 8, "attempts": 2,
                             "prompt": [{"say": {"text": "Press 1 to take it. Press 2 to pass it on."}}],
                             "on": {"1": "taken", "2": "passed"}, "on_nothing": "passed"}},
  {"name": "taken", "notify": {"event": "acknowledged"}, "next": "thanks"},
  {"name": "thanks", "say": {"text": "Thank you. It is yours."}, "next": "bye"},
  {"name": "passed", "notify": {"event": "passed_on"}, "next": "bye"},
  {"name": "bye", "hangup": {}}
]"#;
/// How long a person's phone rings, and how long the whole call may last.
/// Who the note says wrote it when the sink did and no person is known: an address, as a note's author is.
const SYSTEM_AUTHOR: &str = "paging@itsm.invalid";
const RING_SECONDS: i64 = 30;
const TIME_LIMIT_SECONDS: i64 = 180;

/// A work note on the incident, internal, authored by `author` (the person pressing, or the person called).
async fn note(k: &Kernel, ctx: &Ctx, tx: &mut Tx, incident: Uuid, author: &str, body: String) -> Result<()> {
    let note = json!({"incident": incident, "visibility": "Internal", "body": body, "author": author, "posted_at": Utc::now().to_rfc3339()});
    k.insert_tx(&sys(ctx), tx, "ItNote", obj(note)).await?;
    Ok(())
}

/// Calls the next person on the roster of the incident's assignment group, in `tx`: Telecom's call is made here, under a key
/// of the incident and the position, so the same call is never made twice. `by_hand` is a person pressing the action (a
/// roster with no one to call is refused); otherwise it is the sink's, which says "Nobody Left" instead. An incident no
/// longer open is `Stopped`.
async fn page(k: &Kernel, ctx: &Ctx, tx: &mut Tx, incident: Uuid, by_hand: bool) -> Result<Value> {
    let inc = k.get_tx(&sys(ctx), tx, "Incident", incident, true).await?;
    let after = inc.get("itv_position").and_then(Value::as_i64).unwrap_or(0);
    let set = |paging: &str| obj(json!({"itv_paging": paging}));
    if !matches!(s(&inc, "status"), Some("New" | "In Progress")) {
        k.set_values_tx(&sys(ctx), tx, "Incident", incident, set("Stopped")).await?;
        return Ok(json!({"paged": null, "position": after, "paging": "Stopped"}));
    }
    let group = id(&inc, "assignment_group").ok_or_else(|| Error::invalid("the incident has no assignment group: its roster says who to call"))?;
    let next: Option<(i64, String, String)> = sqlx::query_as(
        "select position::bigint, person, phone from e_on_call_person where tenant_id = $1 and it_group = $2 and position > $3 order by position limit 1",
    )
    .bind(ctx.tenant)
    .bind(group)
    .bind(after)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((position, person, phone)) = next else {
        if by_hand {
            return Err(Error::invalid(if after == 0 {
                "the roster of the incident's group has no one to call"
            } else {
                "everyone on the roster has been called"
            }));
        }
        k.set_values_tx(&sys(ctx), tx, "Incident", incident, set("Nobody Left")).await?;
        let who = s(&inc, "itv_paged").unwrap_or(SYSTEM_AUTHOR).to_string();
        note(k, ctx, tx, incident, &who, "Everyone on the roster was called and no one took it".into()).await?;
        return Ok(json!({"paged": null, "position": after, "paging": "Nobody Left"}));
    };
    let title: String = s(&inc, "title").unwrap_or_default().chars().take(200).collect();
    let steps: Value = serde_json::from_str(SCRIPT).map_err(|e| Error::internal(format!("the paging script: {e}")))?;
    let values = json!({
        "to_address": phone,
        "steps": steps,
        "inputs": {"number": s(&inc, "number").unwrap_or_default(), "priority": s(&inc, "priority").unwrap_or_default(), "title": title},
        "client_ref": incident.to_string(),
        "ring_seconds": RING_SECONDS,
        "time_limit_seconds": TIME_LIMIT_SECONDS,
    });
    let ask = Invocation::new(CREATE, json!({"values": values})).key(format!("itsm-page:{incident}:{position}"));
    let made = k.call_tx(&crate::keys::handle(k)?, &sys(ctx), tx, &ask).await?.result;
    let call = made["id"].as_str().and_then(|v| v.parse::<Uuid>().ok()).ok_or_else(|| Error::internal("Telecom made a call without an id"))?;
    let patch = json!({"itv_paging": "Paging", "itv_position": position, "itv_call": call.to_string(), "itv_paged": person});
    k.set_values_tx(&sys(ctx), tx, "Incident", incident, obj(patch)).await?;
    let author = if ctx.email.is_empty() { person.clone() } else { ctx.email.to_lowercase() };
    note(k, ctx, tx, incident, &author, format!("Called {person} (number {position} on the roster)")).await?;
    Ok(json!({"paged": person, "position": position, "paging": "Paging"}))
}

/// The action `page_on_call` on an incident.
pub struct PageHook;

#[async_trait]
impl DocHook for PageHook {
    fn name(&self) -> &'static str {
        "itsm.voice"
    }

    async fn action(&self, hc: &mut HookCtx<'_>, name: &str, doc: &Doc, _params: &Value) -> Result<Option<Value>> {
        if name != "page_on_call" {
            return Ok(None);
        }
        // Who may call is the desk's, as for declaring a major incident; an action carrying no effects cannot name its roles in the
        // package, so the handler checks them.
        if !(hc.ctx.is_admin || hc.ctx.is_system || hc.ctx.roles.iter().any(|r| r == "Service Desk" || r == "Change Manager")) {
            return Err(Error::Forbidden("only the Service Desk or a Change Manager calls the on-call engineer".into()));
        }
        let incident = id(doc, "id").ok_or_else(|| Error::internal("an incident without an id"))?;
        page(hc.kernel, hc.ctx, hc.tx, incident, true).await.map(Some)
    }
}

/// What a call's event asks of the incident that waits on it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Heard {
    /// The person pressed 1.
    Take,
    /// They passed it on, or the call did not reach them.
    Next,
}

/// What an event of Telecom's means for a paged incident, if anything.
fn heard(topic: &str, payload: &Value) -> Option<Heard> {
    match (topic, payload["event"].as_str(), payload["state"].as_str()) {
        ("telecom.call_step", Some("acknowledged"), _) => Some(Heard::Take),
        ("telecom.call_step", Some("passed_on"), _) => Some(Heard::Next),
        ("telecom.call_status", _, Some("Busy" | "No Answer" | "Failed" | "Canceled")) => Some(Heard::Next),
        _ => None,
    }
}

/// Hears Telecom's events about the calls that page incidents.
pub struct CallEvents;

#[async_trait]
impl EventSink for CallEvents {
    async fn on_event(&self, k: &Kernel, ev: &Event) -> Result<()> {
        let Some(what) = heard(&ev.topic, &ev.payload) else { return Ok(()) };
        // What the simulator did counts only in a sandbox: a simulated press in production takes nothing.
        if ev.payload["simulated"] == json!(true) && ev.payload["sandbox"] != json!(true) {
            return Ok(());
        }
        let Some(call) = ev.payload["call"].as_str().and_then(|v| v.parse::<Uuid>().ok()) else { return Ok(()) };
        let ctx = Ctx::system(ev.tenant_id, k.registry.schema(ev.tenant_id).await?);
        let mut tx = k.db.system_tenant_tx(ev.tenant_id).await?;
        // Only the call this incident waits on, and once: its row is locked, and a repeat of the event or one of an earlier
        // call finds the incident moved on.
        let waiting: Option<Uuid> = sqlx::query_scalar("select id from e_incident where tenant_id = $1 and itv_call = $2 and itv_paging = 'Paging' for update")
            .bind(ev.tenant_id)
            .bind(call)
            .fetch_optional(&mut *tx)
            .await?;
        let Some(incident) = waiting else { return Ok(()) };
        match what {
            Heard::Take => take(k, &ctx, &mut tx, incident, call).await?,
            Heard::Next => {
                page(k, &ctx, &mut tx, incident, false).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }
}

/// A press of 1: the incident is taken through its own action, by the person called when they are in its group.
async fn take(k: &Kernel, ctx: &Ctx, tx: &mut Tx, incident: Uuid, call: Uuid) -> Result<()> {
    let inc = k.get_tx(&sys(ctx), tx, "Incident", incident, true).await?;
    let person = s(&inc, "itv_paged").unwrap_or_default().to_string();
    if matches!(s(&inc, "status"), Some("New" | "In Progress")) {
        let member: bool = match id(&inc, "assignment_group") {
            Some(group) if !person.is_empty() => {
                sqlx::query_scalar(
                    "select exists (select 1 from e_it_group__members m where m.tenant_id = $1 and m.parent_id = $2 and lower(m.member) = lower($3))",
                )
                .bind(ctx.tenant)
                .bind(group)
                .bind(&person)
                .fetch_one(&mut **tx)
                .await?
            }
            _ => false,
        };
        let params = if member { json!({"by": person}) } else { json!({}) };
        k.invoke_tx(&sys(ctx), tx, &Invocation::new(ACKNOWLEDGE, json!({"id": incident, "params": params})).key(format!("itsm-take:{call}"))).await?;
        let who = if person.is_empty() { SYSTEM_AUTHOR.to_string() } else { person.clone() };
        note(k, ctx, tx, incident, &who, format!("{who} pressed 1 on the call and took it")).await?;
        k.set_values_tx(&sys(ctx), tx, "Incident", incident, obj(json!({"itv_paging": "Taken"}))).await?;
    } else {
        // Resolved or closed while the phone rang: nothing is taken, and no one else is called.
        k.set_values_tx(&sys(ctx), tx, "Incident", incident, obj(json!({"itv_paging": "Stopped"}))).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_is_valid_json_with_the_steps_it_names() {
        let steps: Vec<Value> = serde_json::from_str(SCRIPT).expect("json");
        let names: Vec<&str> = steps.iter().filter_map(|s| s["name"].as_str()).collect();
        assert_eq!(names, ["hello", "ask", "taken", "thanks", "passed", "bye"]);
        assert_eq!(steps[1]["gather"]["on"], json!({"1": "taken", "2": "passed"}));
    }

    #[test]
    fn only_these_events_move_a_page() {
        assert_eq!(heard("telecom.call_step", &json!({"event": "acknowledged"})), Some(Heard::Take));
        assert_eq!(heard("telecom.call_step", &json!({"event": "passed_on"})), Some(Heard::Next));
        assert_eq!(heard("telecom.call_step", &json!({"event": "started"})), None);
        for state in ["Busy", "No Answer", "Failed", "Canceled"] {
            assert_eq!(heard("telecom.call_status", &json!({"state": state})), Some(Heard::Next), "{state}");
        }
        for state in ["Ringing", "In Progress", "Completed"] {
            assert_eq!(heard("telecom.call_status", &json!({"state": state})), None, "{state}");
        }
    }
}
