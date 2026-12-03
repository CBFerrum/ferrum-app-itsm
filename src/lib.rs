//! IT service management (FERRUM-ECOSYSTEM-002, -003): configuration items and their
//! dependencies, a service catalog, incidents by priority with their targets, problems, and changes
//! with approval, conflicts, freezes and impact.
//!
//! * `cmdb`: configuration items whose dependencies never loop, and what a change to one affects.
//! * `desk`: catalog requests approved by someone else, incidents by the impact and urgency matrix
//!   with their targets and breaches, and problems that resolve their incidents.
//! * `changes`: standard, normal and emergency changes, decided by a Change Manager who did not
//!   raise them, kept out of freezes and off each other's items.
//! * `discovery`: what scanners, cloud inventories and agents find, reported to an intake and
//!   matched to the items they are; items no longer reported marked for a person to look into.
//! * `forms`: the connector with Forms (`itsm_forms`): a resolved incident's caller asked how satisfied they are, and
//!   the score kept on the incident.
//! * `page`: an incident's assignment group paged in the app (as a push) and by text, by hand or once when it becomes
//!   major.
//! * `people_hr`: the connector with HR (`itsm_hr`): the caller as HR knows them, read as the person looking.
//! * `assets`: the connector with Assets (`itsm_assets`): items linked to the fixed assets they
//!   are, with who holds them, where, and their warranty.
//!
//! This app's own design, after the practices ITIL describes; no code was copied
//! (docs/PROVENANCE.md). Hooks are registered per entity, so a workspace without the `itsm`
//! package never runs them.

mod assets;
mod changes;
mod cmdb;
mod defaults;
mod desk;
mod discovery;
mod forms;
mod keys;
mod notes;
mod page;
mod people_hr;
mod releases;
mod reports;
mod voice;

use chrono::{DateTime, Utc};
use ferrum_domain::reports::ReportSource;
use ferrum_domain::util::s;
use ferrum_kernel::{Ctx, Doc, HookRegistry, Kernel, Result};
use serde_json::Value;
use std::sync::Arc;
use uuid::Uuid;

include!(concat!(env!("OUT_DIR"), "/packages.rs"));
include!(concat!(env!("OUT_DIR"), "/ui.rs"));

/// This app's manifest (`app.yaml`).
pub const MANIFEST: &str = include_str!("../app.yaml");

/// This app's metadata packages, embedded at build time.
pub fn packages() -> std::result::Result<Vec<ferrum_meta::Package>, ferrum_meta::MetaError> {
    ferrum_meta::catalog::load_embedded(EMBEDDED)
}

/// Registers this app's document hooks and its discovery intake. The connector's hook on
/// configuration items runs only where `itsm_assets` is installed, and the paging of `itsm_telecom` only where it is.
///
/// Call it inside the platform's registration of the app, `hooks.app("itsm", …)`: it takes its own handle there, which
/// places the paging call through Telecom's operation (`keys.rs`).
pub fn register(hooks: &mut HookRegistry) {
    let site: Arc<dyn ferrum_kernel::Site> = Arc::new(discovery::DiscoverySite);
    keys::remember(&site, hooks.vault());
    hooks
        .register("ConfigurationItem", Arc::new(cmdb::CiHook))
        .register("DiscoverySource", Arc::new(discovery::SourceHook))
        .register("CatalogRequest", Arc::new(desk::RequestHook))
        .register("ServiceOffering", Arc::new(desk::OfferingHook))
        .register("RequestTask", Arc::new(desk::TaskHook))
        .register("Incident", Arc::new(desk::IncidentHook))
        .register("Problem", Arc::new(desk::ProblemHook))
        .register("ItNote", Arc::new(notes::NoteHook))
        .register("ItChange", Arc::new(changes::ChangeHook))
        .register("ChangeFreeze", Arc::new(changes::FreezeHook))
        .register("Release", Arc::new(releases::ReleaseHook));
    hooks.scoped(&[CONNECTOR_PACKAGE.to_string()], |h| {
        h.register("ConfigurationItem", Arc::new(assets::AssetLinkHook));
    });
    // Paging by a call: the action on an incident and what Telecom says of the call, only where the connector is installed.
    hooks.scoped(&[VOICE_PACKAGE.to_string()], |h| {
        h.register("Incident", Arc::new(voice::PageHook));
        h.add_event_sink(Arc::new(voice::CallEvents));
    });
    // The score of a satisfaction survey Forms says was answered, kept on its incident, only where the connector is installed.
    hooks.scoped(&[FORMS_PACKAGE.to_string()], |h| {
        h.add_event_sink(Arc::new(forms::CsatSink));
    });
    // The caller as HR knows them, read as the person looking, only where the connector is installed.
    hooks.scoped(&[HR_PACKAGE.to_string()], |h| {
        h.register("Incident", Arc::new(people_hr::CallerInHr)).register("CatalogRequest", Arc::new(people_hr::CallerInHr));
    });
    hooks.add_site("itsm", site);
}

/// The connector with Assets' package.
pub const CONNECTOR_PACKAGE: &str = "itsm_assets";

/// The manifest of the connector app with Assets (`connectors/assets/app.yaml`): its package is
/// `itsm_assets`, its code this crate's. It ships with IT Services.
pub const CONNECTOR_MANIFEST: &str = include_str!("../connectors/assets/app.yaml");

/// The connector with Telecom's package: paging the on-call engineer by a call.
pub const VOICE_PACKAGE: &str = voice::PACKAGE;

/// The manifest of the connector app with Telecom (`connectors/telecom/app.yaml`): its package is `itsm_telecom`, its code
/// this crate's (`voice.rs`). It ships with IT Services.
pub const TELECOM_CONNECTOR_MANIFEST: &str = include_str!("../connectors/telecom/app.yaml");

/// The connector with Forms' package: a resolved incident's caller asked how satisfied they are.
pub const FORMS_PACKAGE: &str = forms::PACKAGE;

/// The manifest of the connector app with Forms (`connectors/forms/app.yaml`): its package is `itsm_forms`, its code this
/// crate's (`forms.rs`). It ships with IT Services.
pub const FORMS_CONNECTOR_MANIFEST: &str = include_str!("../connectors/forms/app.yaml");

/// The connector with HR's package: the caller as HR knows them.
pub const HR_PACKAGE: &str = people_hr::PACKAGE;

/// The manifest of the connector app with HR (`connectors/hr/app.yaml`): its package is `itsm_hr`, its code this crate's
/// (`people_hr.rs`). It ships with IT Services.
pub const HR_CONNECTOR_MANIFEST: &str = include_str!("../connectors/hr/app.yaml");

/// This app's reports (listed in its menu, `packages/itsm/package.yaml`).
pub fn reports() -> Vec<Arc<dyn ReportSource>> {
    vec![Arc::new(reports::ItsmReports)]
}

/// One workspace's upkeep, which the platform runs about once a minute where ITSM is installed, on whichever replica is
/// free, and may run again: the working calendar the targets count on made when absent, and once the notifications and
/// seed rows a workspace upgraded from an earlier release lacks; items their discovery source no longer reports marked
/// not seen; and, with the connector, what items show of their asset kept.
pub async fn maintenance(k: &Kernel, tenant: Uuid) -> Result<()> {
    maintenance_at(k, tenant, Utc::now()).await
}

/// [`maintenance`] as of `now`.
pub async fn maintenance_at(k: &Kernel, tenant: Uuid, now: DateTime<Utc>) -> Result<()> {
    let schema = k.registry.schema(tenant).await?;
    let connected = schema.packages.iter().any(|p| p == CONNECTOR_PACKAGE);
    let ctx = Ctx::system(tenant, schema);
    let upgraded = defaults::upgraded(k, &ctx).await?;
    defaults::ensure_defaults(k, &ctx).await?;
    defaults::ensure_board(k, &ctx, upgraded).await?;
    defaults::ensure_update_due(k, &ctx).await?;
    defaults::ensure_major_chat(k, &ctx).await?;
    let mut tx = k.db.tenant_tx(tenant).await?;
    defaults::ensure_calendar(&mut tx, tenant).await?;
    discovery::ensure_sources(k, &ctx, &mut tx).await?;
    discovery::mark_missing(k, &ctx, &mut tx, now).await?;
    if connected {
        assets::refresh(k, &ctx, &mut tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// A document from JSON.
pub(crate) fn obj(v: Value) -> Doc {
    v.as_object().cloned().unwrap_or_default()
}

/// A date and time field.
pub(crate) fn at(doc: &Doc, k: &str) -> Option<DateTime<Utc>> {
    s(doc, k).and_then(|v| DateTime::parse_from_rfc3339(v).ok()).map(|t| t.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_interface_is_a_release_the_platform_takes() {
        let m = ferrum_apps::AppManifest::parse(MANIFEST).expect("app.yaml");
        assert_eq!(m.routes(), vec![("itsm".to_string(), vec![])]);
        let files = UI.iter().map(|(p, b)| (p.to_string(), b.to_vec())).collect();
        let ui = ferrum_apps::ui::prepare("itsm", files).expect("ui/dist is an interface release");
        assert!(UI.iter().any(|(p, _)| *p == "index.html") && !UI.iter().any(|(p, _)| p.starts_with('.')), "{}", ui.digest);
        let connector = ferrum_apps::AppManifest::parse(CONNECTOR_MANIFEST).expect("connectors/assets/app.yaml");
        assert_eq!(connector.packages, vec![CONNECTOR_PACKAGE.to_string()]);
        let voice = ferrum_apps::AppManifest::parse(TELECOM_CONNECTOR_MANIFEST).expect("connectors/telecom/app.yaml");
        assert_eq!((voice.id.as_str(), voice.packages.clone()), ("itsm-telecom", vec![VOICE_PACKAGE.to_string()]));
        assert!(packages().expect("packages").iter().any(|p| p.manifest.package == VOICE_PACKAGE), "its package ships in the crate");
        let forms = ferrum_apps::AppManifest::parse(FORMS_CONNECTOR_MANIFEST).expect("connectors/forms/app.yaml");
        assert_eq!((forms.id.as_str(), forms.packages.clone()), ("itsm-forms", vec![FORMS_PACKAGE.to_string()]));
        assert!(packages().expect("packages").iter().any(|p| p.manifest.package == FORMS_PACKAGE), "its package ships in the crate");
        let hr = ferrum_apps::AppManifest::parse(HR_CONNECTOR_MANIFEST).expect("connectors/hr/app.yaml");
        assert_eq!((hr.id.as_str(), hr.packages.clone()), ("itsm-hr", vec![HR_PACKAGE.to_string()]));
        assert!(packages().expect("packages").iter().any(|p| p.manifest.package == HR_PACKAGE), "its package ships in the crate");
    }
}
