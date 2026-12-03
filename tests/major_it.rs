//! A major incident's bridge, its update reminder and its review, against a real PostgreSQL
//! (`FERRUM_ITSM_TEST_DATABASE_URL`, default `postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_test`; reset first).

use chrono::{Duration, Utc};
use ferrum_kernel::capability::Invocation;
use ferrum_kernel::tenant::NewTenant;
use ferrum_kernel::{Ctx, Db, DbConfig, Doc, Error, HookRegistry, Kernel, KernelSettings, ListQuery};
use ferrum_meta::Catalog;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

const REMINDER: &str = "IT Services: major incident update due";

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
        let id = self.k.create_user(&self.admin, email, email, Some("Correct-Horse-9"), &roles, false).await.expect("user");
        let s = self.k.login("itmajor", email, "Correct-Horse-9").await.expect("login");
        self.k.load_ctx(self.tenant, id, Some(s.token_version), "it".into()).await.expect("ctx")
    }
    async fn get(&self, entity: &str, id: Uuid) -> Doc {
        self.k.get(&self.admin, entity, id, false).await.unwrap_or_else(|e| panic!("get {entity}: {e:?}"))
    }
    async fn count(&self, sql: &str, id: Option<Uuid>) -> i64 {
        let mut tx = self.k.db.tenant_tx(self.tenant).await.unwrap();
        let q = sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).bind(self.tenant);
        let n = match id {
            Some(id) => q.bind(id).fetch_one(&mut *tx).await.unwrap(),
            None => q.fetch_one(&mut *tx).await.unwrap(),
        };
        tx.commit().await.unwrap();
        n
    }
    async fn reviews(&self, incident: Uuid) -> Vec<Doc> {
        let q = ListQuery { filters: ferrum_kernel::query::parse_filters(&json!({"incident": incident.to_string()})).unwrap(), ..Default::default() };
        self.k.list(&self.admin, "MajorReview", &q).await.unwrap().rows
    }
    /// An incident on a service with one subscriber, raised by `desk`.
    async fn incident(&self, desk: &Ctx, title: &str) -> Uuid {
        let svc = uid(&self
            .k
            .insert(
                &self.admin,
                "ConfigurationItem",
                obj(json!({"ci_name": format!("{title} service"), "ci_type": "Business Service", "subscribers": [{"subscriber": "boss@acme.test"}]})),
            )
            .await
            .unwrap()["id"]);
        uid(&self.k.insert(desk, "Incident", obj(json!({"title": title, "service": svc.to_string()}))).await.unwrap()["id"])
    }
}

#[test]
fn a_major_incident_s_bridge_reminder_and_review() {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().thread_stack_size(16 << 20).build().unwrap();
    rt.block_on(async { tokio::spawn(scenario()).await.unwrap() });
}

async fn scenario() {
    let url = std::env::var("FERRUM_ITSM_TEST_DATABASE_URL").unwrap_or_else(|_| "postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_test".into());
    let db = Db::connect(DbConfig { url, max_connections: 16, ..Default::default() }).await.expect("connect");
    sqlx::raw_sql("drop schema if exists public cascade; create schema public;").execute(&db.pool).await.expect("reset");
    let mut packages = ferrum_domain::packages().expect("platform packages");
    packages.extend(
        ferrum_app_itsm::packages()
            .expect("app packages")
            .into_iter()
            .filter(|p| p.name() != ferrum_app_itsm::CONNECTOR_PACKAGE && p.name() != ferrum_app_itsm::VOICE_PACKAGE),
    );
    let catalog = Catalog::from_packages(packages).expect("catalog");
    let mut hooks = HookRegistry::default();
    ferrum_domain::register(&mut hooks);
    hooks.app("itsm", &[], ferrum_app_itsm::register);
    let k = Kernel::boot(db, catalog, hooks, KernelSettings::default(), None).await.expect("boot");
    ferrum_domain::maintenance(&k).await.expect("partitions");
    let tenant = k
        .create_tenant(NewTenant {
            slug: "itmajor".into(),
            name: "Acme IT".into(),
            admin_email: "admin@acme.test".into(),
            admin_password: "Correct-Horse-9".into(),
            admin_name: None,
            packages: vec!["itsm".into()],
            settings: Some(json!({"timezone": "UTC"})),
        })
        .await
        .expect("tenant");
    let session = k.login("itmajor", "admin@acme.test", "Correct-Horse-9").await.expect("login");
    let admin = k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");
    let t = T { k: k.clone(), tenant, admin };
    let desk = t.user("desk@acme.test", &["Service Desk"]).await;

    a_bridge_is_kept_with_the_declaration(&t, &desk).await;
    a_bridge_that_is_not_https_declares_nothing(&t, &desk).await;
    open_review_makes_one_review(&t, &desk).await;
    a_second_review_by_hand_is_refused(&t, &desk).await;
    no_review_for_an_open_or_ordinary_incident(&t, &desk).await;
    a_published_review_says_its_cause(&t, &desk).await;
    a_requester_cannot_start_a_review(&t, &desk).await;
    the_reminder_is_made_once(&t).await;
    the_reminder_tells_the_manager_when_due(&t, &desk).await;
    a_deleted_reminder_stays_deleted(&t).await;
}

async fn declare(t: &T, who: &Ctx, inc: Uuid, params: Value) -> Result<Value, Error> {
    t.k.run_action(who, "Incident", inc, "declare_major", params).await
}

async fn a_bridge_is_kept_with_the_declaration(t: &T, desk: &Ctx) {
    let inc = t.incident(desk, "Mail down").await;
    declare(t, desk, inc, json!({"plan": "Hourly to everyone", "bridge": "https://meet.example/x"})).await.expect("declared");
    let d = t.get("Incident", inc).await;
    assert_eq!((d["major_declared"].as_bool(), d["bridge_url"].as_str()), (Some(true), Some("https://meet.example/x")));
}

async fn a_bridge_that_is_not_https_declares_nothing(t: &T, desk: &Ctx) {
    let inc = t.incident(desk, "Wiki down").await;
    let before = t.count("select count(*) from outbox where tenant_id = $1", None).await;
    let r = declare(t, desk, inc, json!({"plan": "Hourly", "bridge": "javascript:alert(1)"})).await;
    assert!(format!("{r:?}").contains("https address"), "{r:?}");
    let d = t.get("Incident", inc).await;
    assert!(d["major_declared"].as_bool() != Some(true) && d["bridge_url"].is_null(), "{d:?}");
    assert_eq!(t.count("select count(*) from outbox where tenant_id = $1", None).await, before, "no message queued");
}

/// A declared major incident, resolved.
async fn resolved_major(t: &T, desk: &Ctx, title: &str) -> Uuid {
    let inc = t.incident(desk, title).await;
    declare(t, desk, inc, json!({"plan": "Hourly", "manager": "lead@acme.test"})).await.expect("declared");
    t.k.run_action(desk, "Incident", inc, "end_major", json!({"resolution": "Restarted the cluster"})).await.expect("resolved");
    inc
}

async fn open_review_makes_one_review(t: &T, desk: &Ctx) {
    let inc = resolved_major(t, desk, "VPN down").await;
    t.k.invoke(desk, Invocation::new("itsm.incident.open_review", json!({"id": inc})).key("r1")).await.expect("started");
    let found = t.reviews(inc).await;
    assert_eq!(found.len(), 1);
    let r = &found[0];
    assert_eq!(
        (r["summary"].as_str(), r["owner"].as_str(), r["status"].as_str()),
        (Some("Restarted the cluster"), Some("lead@acme.test"), Some("Draft")),
        "{r:?}"
    );
    open_review_twice_is_one_review(t, desk, inc).await;
}

/// The one review of an incident is held by the table too: a second one made by hand is refused, whatever the action does.
async fn a_second_review_by_hand_is_refused(t: &T, desk: &Ctx) {
    let inc = resolved_major(t, desk, "Resolver down").await;
    t.k.invoke(desk, Invocation::new("itsm.incident.open_review", json!({"id": inc})).key("r-hand")).await.expect("started");
    let again = t.k.insert(&t.admin, "MajorReview", obj(json!({"incident": inc.to_string()}))).await;
    assert!(again.is_err(), "a second review of one incident: {again:?}");
    assert_eq!(t.reviews(inc).await.len(), 1);
}

async fn open_review_twice_is_one_review(t: &T, desk: &Ctx, inc: Uuid) {
    t.k.invoke(desk, Invocation::new("itsm.incident.open_review", json!({"id": inc})).key("r2")).await.expect("answered");
    assert_eq!(t.reviews(inc).await.len(), 1, "the one it had");
}

async fn no_review_for_an_open_or_ordinary_incident(t: &T, desk: &Ctx) {
    let open = t.incident(desk, "Printer down").await;
    declare(t, desk, open, json!({"plan": "Daily"})).await.unwrap();
    let r = t.k.run_action(desk, "Incident", open, "open_review", Value::Null).await;
    assert!(matches!(r, Err(Error::Invalid(_))), "an open major incident: {r:?}");
    let ordinary = t.incident(desk, "Mouse broken").await;
    t.k.update(desk, "Incident", ordinary, obj(json!({"status": "Resolved", "resolution": "New mouse"})), None).await.unwrap();
    let r = t.k.run_action(desk, "Incident", ordinary, "open_review", Value::Null).await;
    assert!(matches!(r, Err(Error::Invalid(_))), "never declared: {r:?}");
    assert!(t.reviews(open).await.is_empty() && t.reviews(ordinary).await.is_empty());
}

async fn a_published_review_says_its_cause(t: &T, desk: &Ctx) {
    let inc = resolved_major(t, desk, "DNS down").await;
    t.k.run_action(desk, "Incident", inc, "open_review", Value::Null).await.unwrap();
    let review = uid(&t.reviews(inc).await[0]["id"]);
    let r = t.k.update(desk, "MajorReview", review, obj(json!({"status": "Published"})), None).await;
    assert!(format!("{r:?}").contains("root cause"), "{r:?}");
    t.k.update(
        desk,
        "MajorReview",
        review,
        obj(json!({"status": "Published", "root_cause": "An expired certificate",
        "actions": [{"action": "Watch certificate expiry", "owner": "ops@acme.test", "due_on": "2026-12-01"}]})),
        None,
    )
    .await
    .expect("published with its cause");
}

async fn a_requester_cannot_start_a_review(t: &T, desk: &Ctx) {
    let asker = t.user("asker@acme.test", &["Requester"]).await;
    let inc = resolved_major(t, desk, "Phones down").await;
    let r = t.k.run_action(&asker, "Incident", inc, "open_review", Value::Null).await;
    assert!(matches!(r, Err(Error::Forbidden(_) | Error::NotFound(_))), "{r:?}");
    assert!(t.reviews(inc).await.is_empty());
}

async fn the_reminder_is_made_once(t: &T) {
    ferrum_app_itsm::maintenance_at(&t.k, t.tenant, Utc::now()).await.expect("upkeep");
    let n = t.count(&format!("select count(*) from automation where tenant_id = $1 and name = '{REMINDER}'"), None).await;
    assert_eq!(n, 1);
    let settings = t.k.list(&t.admin, "ItsmSettings", &Default::default()).await.unwrap().rows;
    assert_eq!(settings[0]["update_due_made"], json!(true));
    ferrum_app_itsm::maintenance_at(&t.k, t.tenant, Utc::now()).await.expect("upkeep again");
    assert_eq!(t.count(&format!("select count(*) from automation where tenant_id = $1 and name = '{REMINDER}'"), None).await, 1, "none other");
}

async fn the_reminder_tells_the_manager_when_due(t: &T, desk: &Ctx) {
    let lead = t.user("lead.major@acme.test", &["Service Desk"]).await;
    let due = Utc::now() + Duration::minutes(30);
    let open = t.incident(desk, "Storage slow").await;
    declare(t, desk, open, json!({"plan": "Half-hourly", "manager": "lead.major@acme.test", "next_update_by": due.to_rfc3339()})).await.unwrap();
    let ended = t.incident(desk, "Backup failed").await;
    declare(t, desk, ended, json!({"plan": "Daily", "manager": "lead.major@acme.test", "next_update_by": due.to_rfc3339()})).await.unwrap();
    t.k.run_action(desk, "Incident", ended, "end_major", json!({"resolution": "Rerun"})).await.unwrap();
    let later = Utc::now() + Duration::hours(1);
    while t.k.scan_schedules_at(later, ferrum_kernel::schedule::PAGE).await.unwrap() {}
    while t.k.dispatch_outbox_once().await.unwrap_or(0) > 0 {}
    let told = |inc: Uuid| async move {
        t.count("select count(*) from notification where tenant_id = $1 and record_id = $2 and title like 'The next update on %'", Some(inc)).await
    };
    assert_eq!(told(open).await, 1, "the manager of the open one, once");
    assert_eq!(told(ended).await, 0, "none for one resolved");
    let _ = lead;
}

async fn a_deleted_reminder_stays_deleted(t: &T) {
    // An administrator deletes it (Admin, Automations deletes the row, as here).
    let mut tx = t.k.db.tenant_tx(t.tenant).await.unwrap();
    sqlx::query("delete from automation where tenant_id = $1 and name = $2").bind(t.tenant).bind(REMINDER).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    ferrum_app_itsm::maintenance_at(&t.k, t.tenant, Utc::now()).await.expect("upkeep");
    assert_eq!(t.count(&format!("select count(*) from automation where tenant_id = $1 and name = '{REMINDER}'"), None).await, 0);
}
