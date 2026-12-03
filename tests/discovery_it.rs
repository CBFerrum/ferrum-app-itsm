//! Discovery through a declared operation, from registered sources, against a real PostgreSQL
//! (`FERRUM_ITSM_TEST_DATABASE_URL`, default `postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_test`; reset first):
//! the intake only calls `itsm.discovery_source.report_item`, an agent calls it too, a source must be registered and
//! active, the stronger source keeps an item, relations are added once and a later item is linked on a second pass, a
//! repeat under its key does nothing, two reports of one new item make one, a source may retire what it no longer
//! sees, and a workspace whose tools reported before gets their sources.

use chrono::{Duration, Utc};
use ferrum_kernel::capability::Invocation;
use ferrum_kernel::tenant::NewTenant;
use ferrum_kernel::{Ctx, Db, DbConfig, Doc, Error, HookRegistry, Kernel, KernelSettings, ListQuery, SiteRequest};
use ferrum_meta::Catalog;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

const OP: &str = "itsm.discovery_source.report_item";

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
        let s = self.k.login("itdiscovery", email, "Correct-Horse-9").await.expect("login");
        self.k.load_ctx(self.tenant, id, Some(s.token_version), "it".into()).await.expect("ctx")
    }
    /// A registered source.
    async fn source(&self, name: &str, extra: Value) -> Uuid {
        let mut v = json!({"source_name": name});
        v.as_object_mut().unwrap().extend(extra.as_object().cloned().unwrap_or_default());
        uid(&self.k.insert(&self.admin, "DiscoverySource", obj(v)).await.unwrap_or_else(|e| panic!("source {name}: {e:?}"))["id"])
    }
    /// The item named `name`, with its relations, as the administrator reads it.
    async fn item(&self, name: &str) -> Option<Doc> {
        let q = ListQuery { filters: ferrum_kernel::query::parse_filters(&json!({"ci_name": name})).unwrap(), ..Default::default() };
        let row = self.k.list(&self.admin, "ConfigurationItem", &q).await.unwrap().rows.into_iter().next()?;
        Some(self.k.get(&self.admin, "ConfigurationItem", uid(&row["id"]), false).await.unwrap())
    }
    async fn count(&self, sql: &str) -> i64 {
        let mut tx = self.k.db.tenant_tx(self.tenant).await.unwrap();
        let n = sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).bind(self.tenant).fetch_one(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        n
    }
}

/// A discovery report, as a tool posts it to `/api/app/itsm/discovery`, from `who`, under `key` when given.
async fn report(t: &T, who: &Ctx, key: Option<&str>, body: Value) -> Result<Value, Error> {
    let site = t.k.hooks.site("itsm").cloned().expect("IT Services' endpoints");
    let mut headers = serde_json::Map::new();
    if let Some(key) = key {
        headers.insert("idempotency-key".into(), json!(key));
    }
    let req = SiteRequest {
        tenant: t.tenant,
        user: Some(who.clone()),
        method: "POST".into(),
        path: "/discovery".into(),
        query: Default::default(),
        headers,
        body: serde_json::to_vec(&body).unwrap(),
        client_ip: "10.0.0.2".into(),
    };
    let r = site.handle(&t.k, req).await?;
    Ok(serde_json::from_slice(&r.body).unwrap())
}

fn item(key: &str, name: &str, extra: Value) -> Value {
    let mut v = json!({"key": key, "name": name});
    v.as_object_mut().unwrap().extend(extra.as_object().cloned().unwrap_or_default());
    v
}

#[test]
fn discovery_through_the_gate() {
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
            slug: "itdiscovery".into(),
            name: "Acme IT".into(),
            admin_email: "admin@acme.test".into(),
            admin_password: "Correct-Horse-9".into(),
            admin_name: None,
            packages: vec!["itsm".into()],
            settings: Some(json!({"timezone": "UTC"})),
        })
        .await
        .expect("tenant");
    let session = k.login("itdiscovery", "admin@acme.test", "Correct-Horse-9").await.expect("login");
    let admin = k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");
    let t = T { k: k.clone(), tenant, admin };
    let agent = t.user("scanner@acme.test", &["Discovery Agent"]).await;

    the_route_only_calls_the_operation(&t, &agent).await;
    an_agent_reports_one_item_by_the_operation(&t, &agent).await;
    an_unknown_source_is_refused(&t, &agent).await;
    a_source_switched_off_is_refused(&t, &agent).await;
    the_stronger_source_keeps_the_item(&t, &agent).await;
    depends_on_and_connects_to_are_added_once(&t, &agent).await;
    a_relation_to_a_later_item_is_linked_on_the_second_pass(&t, &agent).await;
    a_report_sent_again_under_its_key_changes_nothing(&t, &agent).await;
    two_reports_of_one_new_item_at_once_make_one(&t, &agent).await;
    a_source_and_its_key_name_one_item_in_the_table(&t).await;
    a_requester_cannot_report(&t).await;
    a_role_that_only_reads_sources_cannot_report(&t).await;
    an_agent_cannot_change_a_source(&t, &agent).await;
    an_old_workspace_gets_its_sources(&t, &agent).await;
    a_source_that_retires_retires(&t, &agent).await;
}

async fn the_route_only_calls_the_operation(t: &T, agent: &Ctx) {
    t.source("route-scan", json!({})).await;
    let r = report(t, agent, None, json!({"source": "route-scan", "items": [item("r-1", "route-one", json!({})), item("r-2", "route-two", json!({}))]}))
        .await
        .expect("taken in");
    assert_eq!((&r["created"], &r["updated"]), (&json!(2), &json!(0)), "{r}");
    let receipts = t.count(&format!("select count(*) from logic_effect where tenant_id = $1 and capability = '{OP}'")).await;
    assert_eq!(receipts, 2, "one receipt of the operation per item");
}

async fn an_agent_reports_one_item_by_the_operation(t: &T, agent: &Ctx) {
    let src = t.source("agent-scan", json!({})).await;
    let call = |key: &str| {
        Invocation::new(OP, json!({"id": src, "params": {"key": "a-1", "name": "agent-one", "type": "Server", "details": "{\"os\": \"Debian 13\"}"}})).key(key)
    };
    let first = t.k.invoke(agent, call("a1")).await.expect("reported");
    assert_eq!((&first.result["created"], &first.result["entity"]), (&json!(true), &json!("ConfigurationItem")), "{:?}", first.result);
    let ci = t.item("agent-one").await.expect("made");
    assert_eq!((ci["discovered_by"].as_str(), ci["discovered"]["os"].as_str(), ci["status"].as_str()), (Some("agent-scan"), Some("Debian 13"), Some("Live")));
    let again = t.k.invoke(agent, call("a2")).await.expect("reported again");
    assert_eq!(again.result["created"], json!(false));
    assert_eq!(again.result["id"], first.result["id"], "the same item");
    let bad = t.k.invoke(agent, Invocation::new(OP, json!({"id": src, "params": {"key": "a-2", "name": "x", "details": "[1]"}})).key("a3")).await;
    assert!(format!("{bad:?}").contains("details are an object"), "{bad:?}");
    assert!(t.item("x").await.is_none());
}

async fn an_unknown_source_is_refused(t: &T, agent: &Ctx) {
    let r = report(t, agent, None, json!({"source": "nobody-scan", "items": [item("n-1", "never-made", json!({}))]})).await;
    assert!(matches!(&r, Err(Error::Invalid(m)) if m.contains("not a registered discovery source")), "{r:?}");
    assert!(t.item("never-made").await.is_none());
}

async fn a_source_switched_off_is_refused(t: &T, agent: &Ctx) {
    t.source("off-scan", json!({"active": false})).await;
    let r = report(t, agent, None, json!({"source": "off-scan", "items": [item("o-1", "off-one", json!({})), item("o-2", "off-two", json!({}))]}))
        .await
        .expect("answered");
    assert_eq!((&r["created"], &r["updated"]), (&json!(0), &json!(0)), "{r}");
    let refused = r["refused"].as_array().unwrap();
    assert!(refused.len() == 2 && refused.iter().all(|x| x["error"].as_str().unwrap().contains("switched off")), "{r}");
}

async fn the_stronger_source_keeps_the_item(t: &T, agent: &Ctx) {
    t.source("dc-scan", json!({"priority": 5})).await;
    t.source("cloud-scan", json!({"priority": 20})).await;
    t.source("cmdb-agent", json!({"priority": 1})).await;
    report(t, agent, None, json!({"source": "dc-scan", "items": [item("db-1", "db-1", json!({}))]})).await.unwrap();
    let weaker = report(t, agent, None, json!({"source": "cloud-scan", "items": [item("i-9", "db-1", json!({}))]})).await.unwrap();
    assert!(weaker["refused"][0]["error"].as_str().unwrap().contains("reported by dc-scan"), "{weaker}");
    assert_eq!(t.item("db-1").await.unwrap()["discovered_by"], "dc-scan");
    let stronger = report(t, agent, None, json!({"source": "cmdb-agent", "items": [item("c-1", "db-1", json!({}))]})).await.unwrap();
    assert_eq!(stronger["updated"], json!(1), "{stronger}");
    let d = t.item("db-1").await.unwrap();
    assert_eq!((d["discovered_by"].as_str(), d["discovery_key"].as_str()), (Some("cmdb-agent"), Some("c-1")));
}

fn kinds(d: &Doc) -> Vec<(String, String)> {
    d["relations"].as_array().unwrap().iter().map(|r| (r["kind"].as_str().unwrap().to_string(), r["target"].as_str().unwrap().to_string())).collect()
}

async fn depends_on_and_connects_to_are_added_once(t: &T, agent: &Ctx) {
    t.source("rel-scan", json!({})).await;
    let items = json!([
        item("lb", "load-balancer", json!({})),
        item("pg", "postgres-1", json!({})),
        item("app", "orders-app", json!({"depends_on": "pg", "connects_to": "lb"}))
    ]);
    let first = report(t, agent, None, json!({"source": "rel-scan", "items": items})).await.unwrap();
    assert!(first["refused"].as_array().unwrap().is_empty(), "{first}");
    let (pg, lb) =
        (t.item("postgres-1").await.unwrap()["id"].as_str().unwrap().to_string(), t.item("load-balancer").await.unwrap()["id"].as_str().unwrap().to_string());
    let app = t.item("orders-app").await.unwrap();
    assert_eq!(kinds(&app), vec![("Depends On".to_string(), pg.clone()), ("Connects To".to_string(), lb.clone())]);
    let src =
        t.k.list(
            &t.admin,
            "DiscoverySource",
            &ListQuery { filters: ferrum_kernel::query::parse_filters(&json!({"source_name": "rel-scan"})).unwrap(), ..Default::default() },
        )
        .await
        .unwrap()
        .rows[0]["id"]
            .clone();
    let again =
        t.k.invoke(
            agent,
            Invocation::new(OP, json!({"id": src, "params": {"key": "app", "name": "orders-app", "depends_on": "pg", "connects_to": "lb"}})).key("rel-again"),
        )
        .await
        .unwrap();
    assert_eq!(again.result["relations"], json!({"depends_on": "already", "connects_to": "already"}));
    assert_eq!(kinds(&t.item("orders-app").await.unwrap()).len(), 2, "added once");
}

async fn a_relation_to_a_later_item_is_linked_on_the_second_pass(t: &T, agent: &Ctx) {
    t.source("late-scan", json!({})).await;
    let items = json!([
        item("guest", "guest-vm", json!({"runs_on": "host"})),
        item("host", "host-9", json!({})),
        item("lost", "lost-vm", json!({"runs_on": "nowhere"}))
    ]);
    let r = report(t, agent, None, json!({"source": "late-scan", "items": items})).await.unwrap();
    let host = t.item("host-9").await.unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(kinds(&t.item("guest-vm").await.unwrap()), vec![("Runs On".to_string(), host)], "{r}");
    let refused = r["refused"].as_array().unwrap();
    assert!(refused.len() == 1 && refused[0]["key"] == "lost" && refused[0]["error"] == "runs_on: late-scan reports no item nowhere", "{r}");
}

async fn a_report_sent_again_under_its_key_changes_nothing(t: &T, agent: &Ctx) {
    t.source("key-scan", json!({})).await;
    let body = json!({"source": "key-scan", "items": [item("k-1", "keyed-one", json!({"location": "DC2"}))]});
    report(t, agent, Some("tool-run-1"), body.clone()).await.unwrap();
    let seen = t.item("keyed-one").await.unwrap()["last_seen_at"].clone();
    let again = report(t, agent, Some("tool-run-1"), body).await.unwrap();
    assert_eq!((&again["created"], &again["updated"], &again["repeated"]), (&json!(0), &json!(0), &json!(1)), "the repeat is counted, not done: {again}");
    assert_eq!(t.item("keyed-one").await.unwrap()["last_seen_at"], seen, "nothing done twice");
}

async fn two_reports_of_one_new_item_at_once_make_one(t: &T, agent: &Ctx) {
    let src = t.source("race-scan", json!({})).await;
    let call = |key: &str| Invocation::new(OP, json!({"id": src, "params": {"key": "race-1", "name": "raced-one"}})).key(key);
    let (a, b) = tokio::join!(t.k.invoke(agent, call("race-a")), t.k.invoke(agent, call("race-b")));
    let made = [a.expect("one"), b.expect("other")].iter().filter(|r| r.result["created"] == json!(true)).count();
    assert_eq!(made, 1, "one of them made it, the other found it");
    assert_eq!(t.count("select count(*) from e_configuration_item where tenant_id = $1 and ci_name = 'raced-one'").await, 1);
}

/// What a source calls an item is that item's alone: the table says so, beside the source's row lock.
async fn a_source_and_its_key_name_one_item_in_the_table(t: &T) {
    let n = t
        .count(
            "select count(*) from pg_indexes where $1::uuid is not null and tablename = 'e_configuration_item' and indexdef ilike 'create unique%' \
             and indexdef like '%discovered_by%' and indexdef like '%discovery_key%'",
        )
        .await;
    assert_eq!(n, 1, "a unique index on (source, key)");
}

async fn a_requester_cannot_report(t: &T) {
    let asker = t.user("asker@acme.test", &["Requester"]).await;
    let r = report(t, &asker, None, json!({"source": "route-scan", "items": [item("q-1", "asked-one", json!({}))]})).await;
    assert!(matches!(&r, Err(Error::Forbidden(_))), "{r:?}");
    let src = t.k.list(&t.admin, "DiscoverySource", &Default::default()).await.unwrap().rows[0]["id"].clone();
    let r = t.k.invoke(&asker, Invocation::new(OP, json!({"id": src, "params": {"key": "q-2", "name": "asked-two"}})).key("q2")).await;
    assert!(r.is_err(), "{r:?}");
    assert!(t.item("asked-one").await.is_none() && t.item("asked-two").await.is_none());
}

/// The handler's own role check, which the gate's right to read a source does not give: a workspace's role that may read sources
/// (an auditor's) reads them and reports nothing.
async fn a_role_that_only_reads_sources_cannot_report(t: &T) {
    let read = ferrum_meta::PermissionDef { entity: "DiscoverySource".into(), read: true, ..Default::default() };
    t.k.set_role_permission(&t.admin, "Source Auditor", &read).await.expect("a role that reads sources");
    let auditor = t.user("auditor@acme.test", &["Source Auditor"]).await;
    let src = t.k.list(&auditor, "DiscoverySource", &Default::default()).await.expect("it reads them").rows[0]["id"].clone();
    let r = t.k.invoke(&auditor, Invocation::new(OP, json!({"id": src, "params": {"key": "au-1", "name": "audited-one"}})).key("au1")).await;
    assert!(matches!(&r, Err(Error::Forbidden(_))), "{r:?}");
    assert!(t.item("audited-one").await.is_none());
}

async fn an_agent_cannot_change_a_source(t: &T, agent: &Ctx) {
    let src = t.source("strong-scan", json!({"priority": 50})).await;
    let r = t.k.update(agent, "DiscoverySource", src, obj(json!({"priority": 1})), None).await;
    assert!(matches!(&r, Err(Error::Forbidden(_))), "{r:?}");
    let r = t.k.insert(agent, "DiscoverySource", obj(json!({"source_name": "own-scan"}))).await;
    assert!(matches!(&r, Err(Error::Forbidden(_))), "{r:?}");
    assert_eq!(t.k.get(&t.admin, "DiscoverySource", src, false).await.unwrap()["priority"], json!(50));
}

async fn an_old_workspace_gets_its_sources(t: &T, agent: &Ctx) {
    let ci = uid(&t.k.insert(&t.admin, "ConfigurationItem", obj(json!({"ci_name": "legacy-box"}))).await.unwrap()["id"]);
    let mut tx = t.k.db.tenant_tx(t.tenant).await.unwrap();
    sqlx::query("select set_config('ferrum.system', 'on', true)").execute(&mut *tx).await.unwrap();
    sqlx::query("update e_configuration_item set discovered_by = 'legacy', discovery_key = 'lb-1', last_seen_at = now() where id = $1")
        .bind(ci)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    ferrum_app_itsm::maintenance_at(&t.k, t.tenant, Utc::now()).await.expect("upkeep");
    assert_eq!(t.count("select count(*) from e_discovery_source where tenant_id = $1 and source_name = 'legacy'").await, 1);
    let r = report(t, agent, None, json!({"source": "legacy", "items": [item("lb-1", "legacy-box", json!({"location": "DC9"}))]})).await.unwrap();
    assert_eq!(r["updated"], json!(1), "{r}");
    ferrum_app_itsm::maintenance_at(&t.k, t.tenant, Utc::now()).await.expect("upkeep again");
    assert_eq!(t.count("select count(*) from e_discovery_source where tenant_id = $1 and source_name = 'legacy'").await, 1, "once");
}

async fn a_source_that_retires_retires(t: &T, agent: &Ctx) {
    t.source("retire-scan", json!({"on_missing": "Retire", "missing_days": 2})).await;
    report(t, agent, None, json!({"source": "retire-scan", "items": [item("x-1", "short-lived", json!({}))]})).await.unwrap();
    ferrum_app_itsm::maintenance_at(&t.k, t.tenant, Utc::now() + Duration::days(3)).await.expect("upkeep");
    let d = t.item("short-lived").await.unwrap();
    assert_eq!(d["status"], "Retired", "its source retires what it no longer sees");
    assert!(d["missing_since"].is_string());
    assert_eq!(t.item("keyed-one").await.unwrap()["status"], "Live", "another source's item keeps its seven days");
}
