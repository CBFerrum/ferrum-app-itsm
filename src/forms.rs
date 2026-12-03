//! Satisfaction surveys through Forms (S11-C6, `design/S11-S12-forms-sign.md` C6), where the connector `itsm_forms` is
//! installed: when an incident is resolved, its caller is asked by the published survey IT Services Settings name, and the
//! CSAT score Forms reports is kept on the incident. Forms is asked through its own operation (`uses` in the package, the
//! platform's gate, in the incident's transaction); there is no Rust dependency on it. Without the connector, or while no
//! survey is named, an incident is resolved as before, and a survey Forms refuses never stops a resolution.
//!
//! One invitation per resolution: the key is the incident and how many times it was resolved before
//! (`csat:{incident}:{n}`, I-1's gate key for IT Services), so an incident reopened and resolved again is asked again.

use crate::{keys, obj};
use async_trait::async_trait;
use ferrum_domain::util::{id, s, sys};
use ferrum_kernel::capability::Invocation;
use ferrum_kernel::outbox::{Event, first_time};
use ferrum_kernel::{Ctx, Doc, Error, EventSink, HookCtx, Kernel, Result};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::str::FromStr;
use uuid::Uuid;

/// The connector's package; nothing here runs where it is not installed.
pub(crate) const PACKAGE: &str = "itsm_forms";
/// Forms' operation that invites a person to a survey about a record (I-1).
const SEND: &str = "forms.form.send_survey";

/// Asks the caller of `incident` how satisfied they are when this save resolved it. Called at the end of the Incident hook's
/// `after_save`.
pub(crate) async fn ask(hc: &mut HookCtx<'_>, incident: &Doc, old: Option<&Doc>) -> Result<()> {
    let resolved = s(incident, "status") == Some("Resolved") && old.is_none_or(|o| s(o, "status") != Some("Resolved"));
    if !resolved || !hc.ctx.schema.packages.iter().any(|p| p == PACKAGE) {
        return Ok(());
    }
    let (Some(number), Some(email)) = (id(incident, "id"), s(incident, "caller_email")) else { return Ok(()) };
    let system = sys(hc.ctx);
    let settings = hc.kernel.find_tx(&system, hc.tx, "ItsmSettings", &[], None, 1).await?;
    let Some(form) = settings.first().and_then(|d| id(d, "itf_survey_form")) else { return Ok(()) };
    let n = incident.get("itf_resolutions").and_then(Value::as_i64).unwrap_or(0);
    let key = format!("csat:{number}:{n}");
    let params = json!({"event_key": key, "recipient_email": email, "recipient_name": s(incident, "caller_name"),
                        "subject_entity": "Incident", "subject_id": number.to_string(), "delivery": "Email"});
    let invite = Invocation::new(SEND, json!({"id": form.to_string(), "params": params})).key(key);
    // A survey never stops a resolution: whatever Forms refuses, or fails, leaves its own writes out and the incident resolved.
    sqlx::query("savepoint itsm_survey").execute(&mut **hc.tx).await?;
    match hc.kernel.call_tx(&keys::handle(hc.kernel)?, &system, hc.tx, &invite).await {
        Ok(_) => {
            sqlx::query("release savepoint itsm_survey").execute(&mut **hc.tx).await?;
        }
        Err(e) => {
            sqlx::query("rollback to savepoint itsm_survey").execute(&mut **hc.tx).await?;
            tracing::warn!(%number, "the satisfaction survey for a resolved incident was not sent: {e}");
        }
    }
    hc.kernel.set_values_tx(&system, hc.tx, "Incident", number, obj(json!({"itf_resolutions": n + 1}))).await?;
    Ok(())
}

/// Keeps the CSAT score of an answered survey about an incident on it, once per event, the latest revision of the answer
/// only (an older or repeated one changes nothing).
pub struct CsatSink;

#[async_trait]
impl EventSink for CsatSink {
    fn name(&self) -> &'static str {
        "csat"
    }

    async fn on_event(&self, k: &Kernel, ev: &Event) -> Result<()> {
        if ev.topic != "forms.survey_answered" || ev.payload["subject_entity"] != "Incident" {
            return Ok(());
        }
        let Some(incident) = ev.payload["subject_id"].as_str().and_then(|v| v.parse::<Uuid>().ok()) else { return Ok(()) };
        let ctx = Ctx::system(ev.tenant_id, k.registry.schema(ev.tenant_id).await?);
        let mut tx = k.db.tenant_tx(ev.tenant_id).await?;
        if !first_time(&mut tx, ev.tenant_id, "itsm.survey", ev.id).await? {
            return Ok(());
        }
        // The incident, its row locked: two revisions arriving together are applied in order of their number.
        let held = match k.get_tx(&ctx, &mut tx, "Incident", incident, true).await {
            Ok(d) => d,
            Err(Error::NotFound(_)) => {
                tx.commit().await?;
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        let score = ev.payload["metric_score"].as_str().and_then(|v| Decimal::from_str(v).ok());
        let revision = ev.payload["revision"].as_i64();
        let (Some(score), Some(revision)) = (score.filter(|_| ev.payload["metric"] == "CSAT"), revision) else {
            tx.commit().await?;
            return Ok(());
        };
        // An older answer never overwrites a newer one.
        if held.get("itf_survey_revision").and_then(Value::as_i64).is_some_and(|r| revision <= r) {
            tx.commit().await?;
            return Ok(());
        }
        let values = obj(json!({"itf_csat": score.normalize().to_string(), "itf_survey_revision": revision}));
        k.set_values_tx(&ctx, &mut tx, "Incident", incident, values).await?;
        tx.commit().await?;
        Ok(())
    }
}
