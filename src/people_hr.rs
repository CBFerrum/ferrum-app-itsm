//! The caller as HR knows them (itsm-5, the connector `itsm_hr`): on an incident or a catalog request, a person who may read
//! HR's directory sees the caller's name, department, designation and manager as HR has them. Nothing of HR is copied onto
//! IT Services' records: the values are read when the record is looked at, through HR's own query operations at the
//! platform's gate (`uses` in the package), always with the VIEWER's context, so HR answers only what that person may read
//! (DECISIONS 19 Nov, "Reads for a caller are made as the caller").

use crate::keys;
use async_trait::async_trait;
use ferrum_domain::util::{id, s};
use ferrum_kernel::capability::Invocation;
use ferrum_kernel::{Doc, DocHook, Error, HookCtx, Result};
use serde_json::{Value, json};

/// The connector's package; its action exists, and this hook runs, only where it is installed.
pub(crate) const PACKAGE: &str = "itsm_hr";
const FIND: &str = "hr.company.find_employee";
const PEOPLE: &str = "hr.company.people";
/// The most companies looked through, and the most people one directory read brings.
const COMPANIES: u32 = 20;
const DIRECTORY: i64 = 5000;

/// The read-only action `caller_in_hr` on Incident and CatalogRequest.
pub struct CallerInHr;

#[async_trait]
impl DocHook for CallerInHr {
    fn name(&self) -> &'static str {
        "itsm.caller_in_hr"
    }

    async fn action(&self, hc: &mut HookCtx<'_>, name: &str, doc: &Doc, _params: &Value) -> Result<Option<Value>> {
        if name != "caller_in_hr" {
            return Ok(None);
        }
        caller(hc, doc).await.map(Some)
    }
}

/// HR's refusal to this viewer: they are told nothing of HR, as if HR did not know the caller.
fn not_answered(e: &Error) -> bool {
    matches!(e, Error::Forbidden(_) | Error::NotFound(_))
}

async fn caller(hc: &mut HookCtx<'_>, doc: &Doc) -> Result<Value> {
    let unknown = || json!({"known": false});
    let Some(email) = s(doc, "caller_email").map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty()) else { return Ok(unknown()) };
    let handle = keys::handle(hc.kernel)?;
    // The companies this viewer may read, oldest first; the first whose HR has an employee signing in with the address wins.
    let companies = match hc.kernel.find_tx(hc.ctx, hc.tx, "Company", &[], Some("created_at asc"), COMPANIES).await {
        Ok(c) => c,
        Err(e) if not_answered(&e) => return Ok(unknown()),
        Err(e) => return Err(e),
    };
    let mut found = None;
    for company in companies.iter().filter_map(|c| id(c, "id")) {
        let ask = Invocation::new(FIND, json!({"id": company, "params": {"email": email}}));
        let answer = match hc.kernel.call_tx(&handle, hc.ctx, hc.tx, &ask).await {
            Ok(r) => r.result,
            Err(e) if not_answered(&e) => return Ok(unknown()),
            Err(e) => return Err(e),
        };
        if let Some(employee) = answer["employee"].as_str().filter(|e| !e.is_empty()) {
            found = Some((company, employee.to_string()));
            break;
        }
    }
    let Some((company, employee)) = found else { return Ok(unknown()) };
    // ponytail: one directory read per look (at most 5000 small rows); one call when HR offers a one-person lookup.
    let ask = Invocation::new(PEOPLE, json!({"id": company, "params": {"limit": DIRECTORY}}));
    let people = match hc.kernel.call_tx(&handle, hc.ctx, hc.tx, &ask).await {
        Ok(r) => r.result,
        Err(e) if not_answered(&e) => return Ok(unknown()),
        Err(e) => return Err(e),
    };
    // No row: the employee is not active, and HR's directory does not show them.
    let Some(p) = people["people"].as_array().into_iter().flatten().find(|p| p["employee"].as_str() == Some(employee.as_str())) else {
        return Ok(unknown());
    };
    Ok(json!({"known": true, "name": p["name"], "department": p["department"], "designation": p["designation"], "manager": p["manager"]}))
}
