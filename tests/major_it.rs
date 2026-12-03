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

/// What opens the tests' vault: the database password of `url`, with Argon2id kept cheap for tests.
fn opener(url: &str) -> ferrum_kernel::vault::Opener {
    ferrum_kernel::vault::Opener {
        database_url: url.to_string(),
        file: "/nonexistent/root.key".into(),
        kdf: ferrum_kernel::vault::Kdf { m_kib: 64, t: 1, p: 1 },
        ..Default::default()
    }
}

async fn scenario() {
    let url = std::env::var("FERRUM_ITSM_TEST_DATABASE_URL").unwrap_or_else(|_| "postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_test".into());
    let db = Db::connect(DbConfig { url: url.clone(), max_connections: 16, ..Default::default() }).await.expect("connect");
    sqlx::raw_sql("drop schema if exists vault cascade; drop schema if exists public cascade; create schema public;").execute(&db.pool).await.expect("reset");
    ferrum_kernel::vault::open(&db, opener(&url), false).await.expect("the vault");
    let mut packages = ferrum_domain::packages().expect("platform packages");
    packages.extend(ferrum_app_itsm::packages().expect("app packages").into_iter().filter(|p| p.name() == "itsm"));
    let catalog = Catalog::from_packages(packages).expect("catalog");
    let mut hooks = HookRegistry::default();
    ferrum_domain::register(&mut hooks);
    hooks.app("itsm", &[], ferrum_app_itsm::register);
    // The chat test's stand-in service listens on this machine.
    let settings = KernelSettings { webhooks_allow_private: true, ..Default::default() };
    let k = Kernel::boot(db, catalog, hooks, settings, None).await.expect("boot");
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

    // A major incident posted to the team's chat (S14-8b).
    let chat = StandIn::start();
    take_up_teams(&t, &chat).await;
    a_major_incident_is_posted_to_chat_once(&t, &desk, &chat).await;
    no_chat_connection_posts_nothing(&t, &desk, &chat).await;
}

/// A chat service standing in for Teams: it takes each POST and keeps its body, answering 200.
struct StandIn {
    port: u16,
    posts: Arc<std::sync::Mutex<Vec<Value>>>,
}

impl StandIn {
    fn start() -> StandIn {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().unwrap().port();
        let posts = Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = posts.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { continue };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                // The head, then as much body as it says.
                let (head_end, length) = loop {
                    let n = s.read(&mut chunk).unwrap_or(0);
                    if n == 0 {
                        break (buf.len(), 0);
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
                        let length = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                        break (i + 4, length);
                    }
                };
                while buf.len() < head_end + length {
                    let n = s.read(&mut chunk).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                let body = &buf[head_end.min(buf.len())..];
                kept.lock().unwrap().push(serde_json::from_slice(body).unwrap_or_else(|_| json!(String::from_utf8_lossy(body))));
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 11\r\nconnection: close\r\n\r\n{\"ok\":true}");
            }
        });
        StandIn { port, posts }
    }

    fn posts(&self) -> Vec<Value> {
        self.posts.lock().unwrap().clone()
    }
}

/// A connection named `chat_teams`, as Comms' description has it (one operation `post` with `text`, `open_url`,
/// `open_label`), pointed at the stand-in.
async fn take_up_teams(t: &T, chat: &StandIn) {
    let body = r#"{"text": {{ inputs.text | json }}, "open_url": {{ inputs.open_url | json }}, "open_label": {{ inputs.open_label | json }}}"#;
    let description = json!({"apps": ["itsm"], "base": format!("http://127.0.0.1:{}", chat.port),
        "operations": {"post": {"method": "POST", "path": "/teams", "inputs": ["text", "open_url", "open_label"], "body": body}}});
    let input: ferrum_kernel::connections::ConnectionInput =
        serde_json::from_value(json!({"name": "chat_teams", "label": "Teams", "description": description, "enabled": true})).unwrap();
    t.k.save_connection_def(&t.admin, None, &input).await.expect("the chat connection");
}

impl T {
    /// Hands the events out and runs the jobs due, until nothing more happens.
    async fn settle(&self) {
        for _ in 0..10 {
            let mut ran = 0;
            while let Ok(n) = self.k.dispatch_outbox_once().await {
                if n == 0 {
                    break;
                }
                ran += n;
            }
            while let Ok(n) = self.k.run_jobs_once(4).await {
                if n == 0 {
                    break;
                }
                ran += n;
            }
            if ran == 0 {
                return;
            }
        }
    }

    async fn settings(&self, values: Value) {
        let found = self.k.list(&self.admin, "ItsmSettings", &ListQuery::default()).await.unwrap().rows;
        self.k.update(&self.admin, "ItsmSettings", uid(&found[0]["id"]), obj(values), None).await.expect("settings");
    }
}

async fn a_major_incident_is_posted_to_chat_once(t: &T, desk: &Ctx, chat: &StandIn) {
    let refused = t.k.list(&t.admin, "ItsmSettings", &ListQuery::default()).await.unwrap().rows;
    let r =
        t.k.update(&t.admin, "ItsmSettings", uid(&refused[0]["id"]), obj(json!({"chat_connection": "chat_teams", "open_base": "http://it.acme.test"})), None)
            .await;
    assert!(format!("{r:?}").contains("https address"), "a link to the incident needs the workspace's https address: {r:?}");
    t.settings(json!({"chat_connection": "chat_teams", "open_base": "https://it.acme.test"})).await;
    ferrum_app_itsm::maintenance_at(&t.k, t.tenant, Utc::now()).await.expect("upkeep makes the chat automations");
    t.settle().await;
    let before = chat.posts().len();
    let inc = t.incident(desk, "Checkout down").await;
    declare(t, desk, inc, json!({"plan": "Every half hour"})).await.expect("declared");
    t.settle().await;
    let number = t.get("Incident", inc).await["number"].as_str().unwrap().to_string();
    let posts = chat.posts();
    assert_eq!(posts.len(), before + 1, "one post: {posts:?}");
    let post = &posts[before];
    let text = post["text"].as_str().unwrap_or_default();
    assert!(text.contains(&number) && text.contains("Checkout down"), "the text names the number and the title: {post}");
    assert!(post["open_url"].as_str().is_some_and(|u| u.ends_with(&format!("/open/Incident/{inc}"))), "{post}");
    t.k.update(desk, "Incident", inc, obj(json!({"description": "Card payments time out"})), None).await.expect("a later save");
    t.settle().await;
    assert_eq!(chat.posts().len(), before + 1, "a later save posts nothing");
}

async fn no_chat_connection_posts_nothing(t: &T, desk: &Ctx, chat: &StandIn) {
    t.settings(json!({"chat_connection": ""})).await;
    let before = chat.posts().len();
    let inc = t.incident(desk, "Search down").await;
    declare(t, desk, inc, json!({"plan": "Hourly"})).await.expect("declared");
    t.settle().await;
    assert_eq!(chat.posts().len(), before, "no chat connection named: nothing posted");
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
