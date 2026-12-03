//! The caller as HR knows them (itsm-5, the connector `itsm_hr`), against a real PostgreSQL
//! (`FERRUM_ITSM_HR_TEST_DATABASE_URL`, default `postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_hr_test`; reset first)
//! with the real HR app: read as the person looking, through HR's own operations, nothing of HR kept on the incident.

use ferrum_kernel::capability::Invocation;
use ferrum_kernel::tenant::NewTenant;
use ferrum_kernel::{Ctx, Db, DbConfig, Doc, HookRegistry, Kernel, KernelSettings, ListQuery};
use ferrum_meta::Catalog;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

const PASSWORD: &str = "Correct-Horse-9";

fn obj(v: Value) -> Doc {
    v.as_object().cloned().unwrap()
}

fn uid(v: &Value) -> Uuid {
    v.as_str().unwrap_or_else(|| panic!("not an id: {v}")).parse().unwrap()
}

struct T {
    k: Arc<Kernel>,
    tenant: Uuid,
    admin: Ctx,
}

impl T {
    async fn user(&self, email: &str, roles: &[&str]) -> Ctx {
        let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
        let id = self.k.create_user(&self.admin, email, email, Some(PASSWORD), &roles, false).await.expect("user");
        self.k.load_ctx(self.tenant, id, None, "it".into()).await.expect("ctx")
    }

    async fn insert(&self, entity: &str, v: Value) -> Uuid {
        uid(&self.k.insert(&self.admin, entity, obj(v)).await.unwrap_or_else(|e| panic!("insert {entity}: {e:?}"))["id"])
    }

    /// What `who` is told of the caller of `entity` `id`.
    async fn caller(&self, who: &Ctx, entity: &str, id: Uuid) -> Value {
        let capability = if entity == "Incident" { "itsm.incident.caller_in_hr" } else { "itsm.catalog_request.caller_in_hr" };
        self.k.invoke(who, Invocation::new(capability, json!({"id": id}))).await.unwrap_or_else(|e| panic!("caller_in_hr for {}: {e:?}", who.email)).result
    }
}

#[test]
fn the_caller_as_hr_knows_them() {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().thread_stack_size(16 << 20).build().unwrap();
    rt.block_on(async { tokio::spawn(scenario()).await.unwrap() });
}

async fn scenario() {
    let url = std::env::var("FERRUM_ITSM_HR_TEST_DATABASE_URL").unwrap_or_else(|_| "postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_hr_test".into());
    let db = Db::connect(DbConfig { url, max_connections: 16, ..Default::default() }).await.expect("connect");
    sqlx::raw_sql("drop schema if exists public cascade; create schema public;").execute(&db.pool).await.expect("reset");
    let mut packages = ferrum_domain::packages().expect("platform packages");
    packages.extend(ferrum_app_itsm::packages().expect("app packages").into_iter().filter(|p| p.name() == "itsm" || p.name() == ferrum_app_itsm::HR_PACKAGE));
    // HR alone: its connectors need their apps.
    packages.extend(ferrum_app_hr::packages().expect("HR's packages").into_iter().filter(|p| p.name() == "hr"));
    let catalog = Catalog::from_packages(packages).expect("catalog");
    let mut hooks = HookRegistry::default();
    ferrum_domain::register(&mut hooks);
    // IT Services' own packages, as the server says an app owns them: its calls through `uses` are granted by them.
    hooks.app("itsm", &[], ferrum_app_itsm::register);
    let itsm_packages: Vec<String> = ferrum_app_itsm::packages().unwrap().iter().map(|p| p.name().to_string()).collect();
    hooks.own("itsm", &itsm_packages);
    hooks.app("hr", &[], ferrum_app_hr::register);
    hooks.own("hr", &["hr".to_string()]);
    let k = Kernel::boot(db, catalog, hooks, KernelSettings::default(), None).await.expect("boot");
    ferrum_domain::maintenance(&k).await.expect("partitions");
    let tenant = k
        .create_tenant(NewTenant {
            slug: "ithr".into(),
            name: "Acme IT".into(),
            admin_email: "admin@acme.test".into(),
            admin_password: PASSWORD.into(),
            admin_name: None,
            packages: vec!["itsm".into(), "hr".into(), ferrum_app_itsm::HR_PACKAGE.into()],
            settings: Some(json!({"timezone": "UTC"})),
        })
        .await
        .expect("tenant");
    let session = k.login("ithr", "admin@acme.test", PASSWORD).await.expect("login");
    let admin = k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");
    let t = T { k: k.clone(), tenant, admin };

    // HR's records: a company, a department, a designation, Asha who signs in as asha@acme.test, and her manager.
    let currency = k.list(&t.admin, "Currency", &ListQuery { limit: Some(1), ..Default::default() }).await.unwrap().rows.remove(0);
    let company = t.insert("Company", json!({"company_name": "Acme Pvt Ltd", "abbr": "ACME", "default_currency": currency["id"]})).await;
    let finance = t.insert("Department", json!({"department_name": "Finance", "company": company.to_string()})).await;
    let accountant = t.insert("Designation", json!({"designation_name": "Accountant"})).await;
    let manager =
        t.insert("Employee", json!({"first_name": "Ravi", "last_name": "Menon", "company": company.to_string(), "date_of_joining": "2024-01-02"})).await;
    t.user("asha@acme.test", &["Requester"]).await;
    t.insert(
        "Employee",
        json!({"first_name": "Asha", "last_name": "Rao", "company": company.to_string(), "date_of_joining": "2025-04-01", "user": "asha@acme.test",
               "department": finance.to_string(), "designation": accountant.to_string(), "reports_to": manager.to_string()}),
    )
    .await;

    let desk_hr = t.user("desk.hr@acme.test", &["Service Desk", "HR User"]).await;
    let desk = t.user("desk@acme.test", &["Service Desk"]).await;
    let incident =
        uid(&k.insert(&desk, "Incident", obj(json!({"title": "Expense tool fails", "caller_email": "asha@acme.test"}))).await.expect("incident")["id"]);
    let offer = t.insert("ServiceOffering", json!({"offering_name": "Second monitor"})).await;
    let request =
        uid(&k.insert(&desk, "CatalogRequest", obj(json!({"offering": offer.to_string(), "caller_email": "asha@acme.test"}))).await.expect("request")["id"]);

    a_desk_person_who_reads_hr_sees_the_caller_as_hr_knows_them(&t, &desk_hr, incident, request).await;
    a_desk_person_without_hr_rights_sees_nothing_of_hr(&t, &desk, incident).await;
    nothing_of_hr_is_stored_on_the_incident(&t, incident).await;
    a_caller_hr_does_not_know_is_not_known(&t, &desk, &desk_hr).await;
    without_hr_the_incident_opens_as_before(&t).await;
}

async fn a_desk_person_who_reads_hr_sees_the_caller_as_hr_knows_them(t: &T, desk_hr: &Ctx, incident: Uuid, request: Uuid) {
    let seen = t.caller(desk_hr, "Incident", incident).await;
    assert_eq!(
        seen,
        json!({"known": true, "name": "Asha Rao", "department": "Finance", "designation": "Accountant", "manager": "Ravi Menon"}),
        "the caller as HR knows her"
    );
    assert_eq!(t.caller(desk_hr, "CatalogRequest", request).await, seen, "the same on her catalog request");
}

/// Read as the viewer: a desk person HR does not answer is told nothing (the handler calling as the system would tell them).
async fn a_desk_person_without_hr_rights_sees_nothing_of_hr(t: &T, desk: &Ctx, incident: Uuid) {
    assert_eq!(t.caller(desk, "Incident", incident).await, json!({"known": false}));
}

async fn nothing_of_hr_is_stored_on_the_incident(t: &T, incident: Uuid) {
    let doc = t.k.get(&t.admin, "Incident", incident, false).await.unwrap();
    assert!(!doc.keys().any(|k| k.starts_with("ith_")), "no field of the connector on the incident: {doc:?}");
    let package = ferrum_app_itsm::packages().unwrap().into_iter().find(|p| p.name() == ferrum_app_itsm::HR_PACKAGE).unwrap();
    for o in &package.manifest.overlays {
        assert!(o.ops.iter().all(|op| !matches!(op, ferrum_meta::OverlayOp::AddField { .. })), "the package declares no field on {}", o.entity);
    }
    assert!(package.entities.is_empty(), "and no entity");
}

async fn a_caller_hr_does_not_know_is_not_known(t: &T, desk: &Ctx, desk_hr: &Ctx) {
    let stranger = uid(&t.k.insert(desk, "Incident", obj(json!({"title": "Guest Wi-Fi", "caller_email": "guest@outside.test"}))).await.unwrap()["id"]);
    assert_eq!(t.caller(desk_hr, "Incident", stranger).await, json!({"known": false}));
}

async fn without_hr_the_incident_opens_as_before(t: &T) {
    let tenant =
        t.k.create_tenant(NewTenant {
            slug: "itnohr".into(),
            name: "Alone".into(),
            admin_email: "admin@alone.test".into(),
            admin_password: PASSWORD.into(),
            admin_name: None,
            packages: vec!["itsm".into()],
            settings: Some(json!({"timezone": "UTC"})),
        })
        .await
        .expect("a workspace without the connector");
    let session = t.k.login("itnohr", "admin@alone.test", PASSWORD).await.expect("login");
    let admin = t.k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");
    let inc = uid(&t.k.insert(&admin, "Incident", obj(json!({"title": "Plain", "caller_email": "cy@alone.test"}))).await.expect("incident")["id"]);
    t.k.get(&admin, "Incident", inc, false).await.expect("it opens as before");
    assert!(t.k.capability(&admin, "itsm.incident.caller_in_hr").is_err(), "no action in the catalog");
}
