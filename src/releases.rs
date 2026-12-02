//! Releases: changes that go out together. A release is planned, scheduled for its window, deployed once every change in
//! it is implemented, or rolled back with why; its four moves are configured actions (`itsm.yaml`). What needs another
//! record is here: a change joins or leaves a release by the release's actions (the change's `release` link, written as
//! the engine: a change is in one release at most), and the save that makes a release Deployed is refused while one of
//! its changes is not implemented. Approval, clashes and freezes stay each change's own.

use crate::obj;
use async_trait::async_trait;
use ferrum_domain::util::{elevated, id, s};
use ferrum_kernel::{Doc, DocHook, Error, HookCtx, Result};
use serde_json::{Value, json};
use uuid::Uuid;

pub struct ReleaseHook;

/// How many changes release `release` holds.
async fn count(hc: &mut HookCtx<'_>, release: Uuid) -> Result<i64> {
    Ok(sqlx::query_scalar("select count(*) from e_it_change where tenant_id = $1 and release = $2")
        .bind(hc.ctx.tenant)
        .bind(release)
        .fetch_one(&mut **hc.tx)
        .await?)
}

#[async_trait]
impl DocHook for ReleaseHook {
    fn name(&self) -> &'static str {
        "itsm.release"
    }

    async fn validate_change(&self, hc: &mut HookCtx<'_>, old: Option<&Doc>, doc: &Doc) -> Result<()> {
        if s(doc, "status") != Some("Deployed") || old.is_some_and(|o| s(o, "status") == Some("Deployed")) {
            return Ok(());
        }
        let me = id(doc, "id").ok_or_else(|| Error::internal("a release without an id"))?;
        let changes: Vec<(String, Option<String>)> =
            sqlx::query_as("select status, number from e_it_change where tenant_id = $1 and release = $2 order by number")
                .bind(hc.ctx.tenant)
                .bind(me)
                .fetch_all(&mut **hc.tx)
                .await?;
        if changes.is_empty() {
            return Err(Error::invalid("a release deploys changes: add one first"));
        }
        let waiting: Vec<String> =
            changes.into_iter().filter(|(st, _)| !matches!(st.as_str(), "Implemented" | "Closed")).map(|(_, n)| n.unwrap_or_default()).collect();
        if !waiting.is_empty() {
            return Err(Error::invalid(format!("{} of its changes are not implemented yet: {}", waiting.len(), waiting.join(", "))));
        }
        Ok(())
    }

    async fn action(&self, hc: &mut HookCtx<'_>, name: &str, doc: &Doc, params: &Value) -> Result<Option<Value>> {
        if !matches!(name, "add_change" | "remove_change") {
            return Ok(None);
        }
        let me = id(doc, "id").ok_or_else(|| Error::internal("a release without an id"))?;
        let change: Uuid = params.get("change").and_then(Value::as_str).and_then(|v| v.parse().ok()).ok_or_else(|| Error::field("change", "names a change"))?;
        // As the caller may read it, locked: a change they may not read is not found, and two releases take turns.
        let c = hc.kernel.get_tx(hc.ctx, hc.tx, "ItChange", change, true).await?;
        let theirs = id(&c, "release");
        let value = if name == "add_change" {
            if let Some(st @ ("Closed" | "Rejected" | "Failed")) = s(&c, "status") {
                return Err(Error::field("change", format!("is {st}: only a change still to be done joins a release")));
            }
            if let Some(other) = theirs.filter(|o| *o != me) {
                let held: Option<(String, Option<String>)> = sqlx::query_as("select status, number from e_release where tenant_id = $1 and id = $2")
                    .bind(hc.ctx.tenant)
                    .bind(other)
                    .fetch_optional(&mut **hc.tx)
                    .await?;
                if let Some((_, number)) = held.filter(|(st, _)| st != "Cancelled") {
                    return Err(Error::field("change", format!("is in {} already", number.unwrap_or_default())));
                }
            }
            json!(me)
        } else {
            if theirs != Some(me) {
                return Err(Error::field("change", "is not in this release"));
            }
            Value::Null
        };
        hc.kernel.set_values_tx(&elevated(hc.ctx), hc.tx, "ItChange", change, obj(json!({"release": value}))).await?;
        Ok(Some(json!({"change": change, "changes": count(hc, me).await?})))
    }
}
