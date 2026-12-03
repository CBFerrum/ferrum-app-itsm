//! Paging the on-call engineer by a call (ITSM-VOICE, Ferrum design S17 7.4), against a real PostgreSQL
//! (`FERRUM_ITSM_VOICE_TEST_DATABASE_URL`, default `postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_voice_test`; reset
//! first) with Telecom installed and its simulator open: a call to `+4477009002xx` is answered as the simulator's magic
//! numbers say (206 presses 1, 202 never answers, 207 presses 2).

use ferrum_kernel::capability::Invocation;
use ferrum_kernel::tenant::NewTenant;
use ferrum_kernel::zones::{Credential, Entry, Placed, Zones};
use ferrum_kernel::{Ctx, Db, DbConfig, Doc, Error, HookRegistry, Kernel, KernelSettings, ListQuery};
use ferrum_meta::Catalog;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

const PAGE: &str = "itsm.incident.page_on_call";
const TAKE: &str = "itsm.incident.acknowledge";
const ANN: &str = "+447700900206";
const NOBODY: &str = "+447700900202";
const PASSES: &str = "+447700900207";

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
    desk: Ctx,
    mgr: Ctx,
}

/// `ctx` as a person at a screen, which what only a person decides asks for.
async fn at_screen(k: &Kernel, ctx: &Ctx) -> Ctx {
    let entry = Arc::new(Entry { zones: Arc::new(Zones::default()), placed: Placed::Nowhere, address: "10.1.2.3".into(), credential: Credential::Cookie });
    k.request_ctx_as(ctx.tenant, ctx.user, None, ctx.request_id.clone(), &entry, true).await.expect("at a screen")
}

impl T {
    async fn user(&self, email: &str, roles: &[&str]) -> Ctx {
        let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
        let id = self.k.create_user(&self.admin, email, email, Some("Correct-Horse-9"), &roles, false).await.expect("user");
        let s = self.k.login("itvoice", email, "Correct-Horse-9").await.expect("login");
        self.k.load_ctx(self.tenant, id, Some(s.token_version), "it".into()).await.expect("ctx")
    }

    async fn get(&self, id: Uuid) -> Doc {
        self.k.get(&self.admin, "Incident", id, false).await.unwrap_or_else(|e| panic!("get an incident: {e:?}"))
    }

    async fn count(&self, sql: &str, bind: Option<Uuid>) -> i64 {
        let mut tx = self.k.db.tenant_tx(self.tenant).await.unwrap();
        let q = sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).bind(self.tenant);
        let n = match bind {
            Some(b) => q.bind(b).fetch_one(&mut *tx).await.unwrap(),
            None => q.fetch_one(&mut *tx).await.unwrap(),
        };
        tx.commit().await.unwrap();
        n
    }

    /// A group with `members` and a roster of `(number, person)` in order.
    async fn group(&self, name: &str, members: &[&str], roster: &[(&str, &str)]) -> Uuid {
        let rows: Vec<Value> = members.iter().map(|m| json!({"member": m})).collect();
        let group = uid(&self.k.insert(&self.admin, "ItGroup", obj(json!({"group_name": name, "members": rows}))).await.unwrap()["id"]);
        for (i, (phone, person)) in roster.iter().enumerate() {
            let made = json!({"it_group": group.to_string(), "position": i as i64 + 1, "person": person, "phone": phone});
            self.k.insert(&self.admin, "OnCallPerson", obj(made)).await.unwrap_or_else(|e| panic!("roster: {e:?}"));
        }
        group
    }

    async fn incident(&self, title: &str, group: Uuid) -> Uuid {
        uid(&self.k.insert(&self.desk, "Incident", obj(json!({"title": title, "assignment_group": group.to_string()}))).await.unwrap()["id"])
    }

    async fn page(&self, who: &Ctx, incident: Uuid, key: &str) -> Result<Value, Error> {
        let inv = Invocation::new(PAGE, json!({"id": incident, "params": {}})).key(key);
        Ok(self.k.invoke(who, inv).await?.result)
    }

    /// Runs the jobs due and hands the events out to their sinks, until nothing more happens.
    async fn settle(&self) {
        for _ in 0..10 {
            let mut tx = self.k.db.system_tx().await.expect("tx");
            sqlx::query("update job set run_at = now() where id in (select id from job where status = 'queued' and run_at > now() for update skip locked)")
                .execute(&mut *tx)
                .await
                .expect("jobs due");
            tx.commit().await.expect("commit");
            let mut ran = 0;
            while let Ok(n) = self.k.run_jobs_once(4).await {
                if n == 0 {
                    break;
                }
                ran += n;
            }
            while let Ok(n) = self.k.dispatch_outbox_once().await {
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

    /// Moves Telecom's simulated clock, as a Telecom Manager at a screen does, and lets what that sets going happen.
    async fn advance(&self, seconds: i64) {
        let acc = self.k.list(&self.mgr, "TelecomAccount", &ListQuery::default()).await.unwrap().rows.remove(0);
        self.k.run_action(&self.mgr, "TelecomAccount", uid(&acc["id"]), "advance_clock", json!({"seconds": seconds})).await.expect("advance");
        self.settle().await;
    }

    /// An event of Telecom's as the platform would hand it to the sink, made here to say what no simulator run can: a repeat,
    /// or a simulated outcome of a workspace that is not a sandbox.
    async fn say(&self, topic: &str, call: Uuid, payload: Value) {
        let mut p = obj(json!({"call": call, "seq": 99, "at": "2026-12-02T10:00:00Z", "simulated": true, "sandbox": true}));
        p.extend(obj(payload));
        let mut tx = self.k.db.tenant_tx(self.tenant).await.unwrap();
        ferrum_kernel::outbox::enqueue(&mut tx, self.tenant, topic, Some("TelecomCall"), Some(call), Value::Object(p)).await.expect("enqueued");
        tx.commit().await.unwrap();
        self.settle().await;
    }

    async fn notes(&self, incident: Uuid, like: &str) -> i64 {
        self.count(&format!("select count(*) from e_it_note where tenant_id = $1 and incident = $2 and body like '{like}'"), Some(incident)).await
    }
}

#[test]
fn paging_the_on_call_engineer_by_a_call() {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().thread_stack_size(16 << 20).build().unwrap();
    rt.block_on(async { tokio::spawn(scenario()).await.unwrap() });
}

async fn scenario() {
    ferrum_kernel::env::set(HashMap::from([("FERRUM_TELECOM_SIMULATOR_OPEN".to_string(), Some("true".to_string()))]));
    let url = std::env::var("FERRUM_ITSM_VOICE_TEST_DATABASE_URL").unwrap_or_else(|_| "postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_voice_test".into());
    let db = Db::connect(DbConfig { url, max_connections: 16, ..Default::default() }).await.expect("connect");
    sqlx::raw_sql("drop schema if exists public cascade; create schema public;").execute(&db.pool).await.expect("reset");
    let mut packages = ferrum_domain::packages().expect("platform packages");
    // The other connectors need their apps, which this suite does not install.
    packages
        .extend(ferrum_app_itsm::packages().expect("app packages").into_iter().filter(|p| p.name() == "itsm" || p.name() == ferrum_app_itsm::VOICE_PACKAGE));
    packages.extend(ferrum_app_telecom::packages().expect("telecom packages"));
    let names: Vec<String> = packages.iter().map(|p| p.name().to_string()).collect();
    let catalog = Catalog::from_packages(packages).expect("catalog");
    assert!(catalog.package(ferrum_app_itsm::VOICE_PACKAGE).is_some(), "the connector's package is in the catalog: {names:?}");
    let mut hooks = HookRegistry::default();
    ferrum_domain::register(&mut hooks);
    // IT Services' own packages, as the server says an app owns them: its call through `uses` is granted by them.
    hooks.app("itsm", &[], ferrum_app_itsm::register);
    let itsm_packages: Vec<String> = ferrum_app_itsm::packages().unwrap().iter().map(|p| p.name().to_string()).collect();
    hooks.own("itsm", &itsm_packages);
    hooks.app("telecom", &[], ferrum_app_telecom::register);
    let telecom_packages: Vec<String> = ferrum_app_telecom::packages().unwrap().iter().map(|p| p.name().to_string()).collect();
    hooks.own("telecom", &telecom_packages);
    // Telecom's connect needs the server's own address for its callbacks; nothing here is sent to it.
    let settings = KernelSettings { public_url: Some("http://127.0.0.1:9".into()), webhooks_allow_private: true, ..Default::default() };
    let k = Kernel::boot(db, catalog, hooks, settings, None).await.expect("boot");
    ferrum_domain::maintenance(&k).await.expect("partitions");
    assert!(k.registry.catalog().package(ferrum_app_itsm::VOICE_PACKAGE).is_some(), "the booted kernel's catalog has it too");
    let tenant = k
        .create_tenant(NewTenant {
            slug: "itvoice".into(),
            name: "Acme IT".into(),
            admin_email: "admin@acme.test".into(),
            admin_password: "Correct-Horse-9".into(),
            admin_name: None,
            packages: vec!["itsm".into(), "telecom".into(), ferrum_app_itsm::VOICE_PACKAGE.into()],
            settings: Some(json!({"timezone": "UTC", "messages": {"calling_code": "+44", "trunk_prefix": "0"}})),
        })
        .await
        .expect("tenant");
    let session = k.login("itvoice", "admin@acme.test", "Correct-Horse-9").await.expect("login");
    let admin = k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");
    let mut t = T { k: k.clone(), tenant, admin: admin.clone(), desk: admin.clone(), mgr: admin };
    t.desk = t.user("desk@acme.test", &["Service Desk"]).await;
    let mgr = t.user("telecom@acme.test", &["Telecom Manager"]).await;
    t.mgr = at_screen(&k, &mgr).await;
    // Telecom's simulator, open on this installation, connected by its upkeep; the clock held where the test moves it.
    ferrum_app_telecom::maintenance(&k, tenant).await.expect("telecom's upkeep");
    t.settle().await;
    let acc = k.list(&t.mgr, "TelecomAccount", &ListQuery::default()).await.unwrap().rows.remove(0);
    if acc["default_voice_sender"].is_null() {
        let admin = at_screen(&k, &t.admin).await;
        k.run_action(&admin, "TelecomAccount", uid(&acc["id"]), "connect_channels", json!({"kinds": "text"})).await.expect("connect");
        t.settle().await;
    }
    k.run_action(&t.mgr, "TelecomAccount", uid(&acc["id"]), "freeze_clock", Value::Null).await.expect("freeze");

    pressing_one_acknowledges_the_incident_once(&t).await;
    a_simulated_press_in_production_acknowledges_nothing(&t).await;
    no_answer_pages_the_next_person(&t).await;
    passing_it_on_pages_the_next_and_the_last_says_nobody_is_left(&t).await;
    only_the_desk_pages_and_only_with_a_roster(&t).await;
    acknowledge_is_the_incidents_own_action(&t).await;

    // Paging a group in the app and by text (S2-I1): here, where Telecom's simulator gives the workspace a text channel.
    let paged = a_page_goes_to_push_and_text(&t).await;
    a_second_page_within_a_minute_is_refused(&t, paged).await;
    only_the_desk_pages(&t).await;
    declaring_major_pages_once(&t).await;
}

const PAGE_GROUP: &str = "itsm.incident.page";

impl T {
    async fn page_group(&self, who: &Ctx, incident: Uuid, key: &str) -> Result<Value, Error> {
        Ok(self.k.invoke(who, Invocation::new(PAGE_GROUP, json!({"id": incident, "params": {}})).key(key)).await?.result)
    }

    /// The pages an incident's group was sent: (notifications of kind itsm.page, texts).
    async fn pages(&self, incident: Uuid) -> (i64, i64) {
        self.settle().await;
        let told = self.count("select count(*) from notification where tenant_id = $1 and record_id = $2 and kind = 'itsm.page'", Some(incident)).await;
        let texts = self
            .count("select count(*) from message_send where tenant_id = $1 and record_id = $2 and channel = 'text' and template = 'itsm.page'", Some(incident))
            .await;
        (told, texts)
    }
}

/// The design's test: a group of two, one with a number on the group's roster: two notifications of kind itsm.page, one text.
async fn a_page_goes_to_push_and_text(t: &T) -> Uuid {
    t.user("pa@acme.test", &["Service Desk"]).await;
    t.user("pb@acme.test", &["Service Desk"]).await;
    let group = t.group("Paging", &["pa@acme.test", "pb@acme.test"], &[(ANN, "pa@acme.test")]).await;
    let inc = t.incident("Storage array degraded", group).await;
    let r = t.page_group(&t.desk, inc, "group-page-1").await.expect("paged");
    assert_eq!(r["paged"], json!(2), "{r}");
    assert!(t.get(inc).await["paged_at"].is_string(), "the incident keeps when it was paged");
    assert_eq!(t.pages(inc).await, (2, 1), "two in the app, one by text (the one with a number)");
    inc
}

async fn a_second_page_within_a_minute_is_refused(t: &T, inc: Uuid) {
    let again = t.page_group(&t.desk, inc, "group-page-2").await;
    assert!(matches!(&again, Err(Error::Conflict(m)) if m.contains("a moment ago")), "{again:?}");
    assert_eq!(t.pages(inc).await, (2, 1), "nothing sent twice");
}

async fn only_the_desk_pages(t: &T) {
    let group = t.group("Paging two", &["pa@acme.test"], &[]).await;
    let inc = t.incident("Backup job failed", group).await;
    let requester = t.user("req3@acme.test", &["Requester"]).await;
    let refused = t.page_group(&requester, inc, "group-page-3").await;
    assert!(matches!(refused, Err(Error::Forbidden(_) | Error::NotFound(_))), "a requester does not page: {refused:?}");
    // A role that may change incidents and is not the desk's: the handler's own check refuses it.
    let write = ferrum_meta::PermissionDef { entity: "Incident".into(), read: true, write: true, ..Default::default() };
    t.k.set_role_permission(&t.admin, "Incident Writer", &write).await.expect("a role that changes incidents");
    let writer = t.user("writer@acme.test", &["Incident Writer"]).await;
    let refused = t.page_group(&writer, inc, "group-page-4").await;
    assert!(matches!(&refused, Err(Error::Forbidden(m)) if m.contains("the service desk pages a group")), "{refused:?}");
    assert!(t.get(inc).await["paged_at"].is_null() && t.pages(inc).await == (0, 0), "no one was paged");
}

async fn declaring_major_pages_once(t: &T) {
    let group = t.group("Paging three", &["pa@acme.test", "pb@acme.test"], &[]).await;
    let inc = t.incident("Payments failing", group).await;
    t.k.run_action(&t.desk, "Incident", inc, "declare_major", json!({"plan": "Every half hour"})).await.expect("declared");
    assert!(t.get(inc).await["paged_at"].is_string(), "declaring it major paged the group");
    assert_eq!(t.pages(inc).await.0, 2);
    t.k.update(&t.desk, "Incident", inc, obj(json!({"description": "Card payments time out"})), None).await.expect("a later save");
    assert_eq!(t.pages(inc).await.0, 2, "a later save of the major incident pages no one");
}

async fn pressing_one_acknowledges_the_incident_once(t: &T) {
    let group = t.group("Network", &["ann@acme.test"], &[(ANN, "ann@acme.test")]).await;
    let inc = t.incident("Core switch down", group).await;
    let paged = t.page(&t.desk, inc, "page-1").await.expect("paged");
    assert_eq!((paged["paged"].as_str(), paged["position"].as_i64(), paged["paging"].as_str()), (Some("ann@acme.test"), Some(1), Some("Paging")), "{paged}");
    let d = t.get(inc).await;
    assert_eq!((d["itv_paging"].as_str(), d["status"].as_str()), (Some("Paging"), Some("New")), "called, not yet taken: {d:?}");
    let call = uid(&d["itv_call"]);
    // The same press of the button again, under the same key, makes no second call.
    let again = t.page(&t.desk, inc, "page-1").await.expect("repeated");
    assert!(again.is_object(), "the repeat answers");
    assert_eq!(t.count("select count(*) from e_telecom_call where tenant_id = $1", None).await, 1, "one call");
    t.settle().await;
    t.advance(120).await;
    let d = t.get(inc).await;
    assert_eq!(
        (d["itv_paging"].as_str(), d["status"].as_str(), d["assigned_to"].as_str()),
        (Some("Taken"), Some("In Progress"), Some("ann@acme.test")),
        "{d:?}"
    );
    assert_eq!(t.notes(inc, "%pressed 1%").await, 1);
    // The same event again, as the platform may deliver it twice: nothing is done twice.
    t.say("telecom.call_step", call, json!({"step": "taken", "event": "acknowledged"})).await;
    t.say("telecom.call_step", call, json!({"step": "taken", "event": "acknowledged"})).await;
    assert_eq!(t.notes(inc, "%pressed 1%").await, 1, "one note");
    let receipts = t.count("select count(*) from logic_effect where tenant_id = $1 and capability = 'itsm.incident.acknowledge'", None).await;
    assert_eq!(receipts, 1, "the incident's action ran once for this call");
    assert_eq!(t.get(inc).await["itv_paging"], "Taken");
}

async fn a_simulated_press_in_production_acknowledges_nothing(t: &T) {
    let group = t.group("Apps", &["bob@acme.test"], &[(ANN, "bob@acme.test")]).await;
    let inc = t.incident("Wiki slow", group).await;
    t.page(&t.desk, inc, "page-2").await.expect("paged");
    let call = uid(&t.get(inc).await["itv_call"]);
    // The workspace is not a sandbox: what the simulator played counts for nothing.
    t.say("telecom.call_step", call, json!({"step": "taken", "event": "acknowledged", "sandbox": false})).await;
    let d = t.get(inc).await;
    assert_eq!((d["itv_paging"].as_str(), d["status"].as_str(), d["assigned_to"].is_null()), (Some("Paging"), Some("New"), true), "nothing taken: {d:?}");
    t.say("telecom.call_status", call, json!({"state": "No Answer", "sandbox": false})).await;
    assert_eq!(t.get(inc).await["itv_position"].as_i64(), Some(1), "no one else was called");
    // The same press in a sandbox takes it: the guard is the one difference.
    t.say("telecom.call_step", call, json!({"step": "taken", "event": "acknowledged"})).await;
    let d = t.get(inc).await;
    assert_eq!((d["itv_paging"].as_str(), d["status"].as_str()), (Some("Taken"), Some("In Progress")), "{d:?}");
}

async fn no_answer_pages_the_next_person(t: &T) {
    let group = t.group("Database", &["cy@acme.test", "dee@acme.test"], &[(NOBODY, "cy@acme.test"), (ANN, "dee@acme.test")]).await;
    let inc = t.incident("Orders DB failing over", group).await;
    t.page(&t.desk, inc, "page-3").await.expect("the first is called");
    let first = uid(&t.get(inc).await["itv_call"]);
    t.settle().await;
    t.advance(45).await;
    let d = t.get(inc).await;
    assert_eq!(d["itv_position"].as_i64(), Some(2), "the first did not answer: {d:?}");
    assert_ne!(uid(&d["itv_call"]), first, "a call of its own");
    assert_eq!(d["itv_paged"].as_str(), Some("dee@acme.test"));
    t.advance(120).await;
    let d = t.get(inc).await;
    assert_eq!(
        (d["itv_paging"].as_str(), d["status"].as_str(), d["assigned_to"].as_str()),
        (Some("Taken"), Some("In Progress"), Some("dee@acme.test")),
        "{d:?}"
    );
    // A late word about the first call finds the incident moved on.
    t.say("telecom.call_status", first, json!({"state": "Failed"})).await;
    assert_eq!(t.get(inc).await["itv_paging"], "Taken");
}

async fn passing_it_on_pages_the_next_and_the_last_says_nobody_is_left(t: &T) {
    let group = t.group("Security", &["eve@acme.test"], &[(PASSES, "eve@acme.test")]).await;
    let inc = t.incident("Odd logins", group).await;
    t.page(&t.desk, inc, "page-4").await.expect("called");
    t.settle().await;
    t.advance(120).await;
    let d = t.get(inc).await;
    assert_eq!((d["itv_paging"].as_str(), d["status"].as_str()), (Some("Nobody Left"), Some("New")), "pressing 2 with no one after: {d:?}");
    assert_eq!(t.notes(inc, "Everyone on the roster%").await, 1);
    // Asked again by hand with no one left: refused, and says why.
    let r = t.page(&t.desk, inc, "page-4b").await;
    assert!(format!("{r:?}").contains("everyone on the roster"), "{r:?}");
}

async fn only_the_desk_pages_and_only_with_a_roster(t: &T) {
    let group = t.group("Empty", &["fay@acme.test"], &[]).await;
    let inc = t.incident("Printer jam", group).await;
    let empty = t.page(&t.desk, inc, "page-5").await;
    assert!(format!("{empty:?}").contains("no one to call"), "{empty:?}");
    let requester = t.user("req@acme.test", &["Requester"]).await;
    let refused = t.page(&requester, inc, "page-6").await;
    assert!(refused.is_err(), "a requester does not page: {refused:?}");
    // A role that may change incidents and is not the desk's: the handler's own check refuses it.
    let write = ferrum_meta::PermissionDef { entity: "Incident".into(), read: true, write: true, ..Default::default() };
    t.k.set_role_permission(&t.admin, "Incident Editor", &write).await.expect("a role that changes incidents");
    let editor = t.user("editor@acme.test", &["Incident Editor"]).await;
    let refused = t.page(&editor, inc, "page-6b").await;
    assert!(matches!(refused, Err(Error::Forbidden(_))), "{refused:?}");
    let ungrouped = uid(&t.k.insert(&t.desk, "Incident", obj(json!({"title": "No group"}))).await.unwrap()["id"]);
    let r = t.page(&t.desk, ungrouped, "page-7").await;
    assert!(format!("{r:?}").contains("no assignment group"), "{r:?}");
    assert_eq!(t.count("select count(*) from e_on_call_person where tenant_id = $1", None).await, 5, "the roster is what the groups made");
}

async fn acknowledge_is_the_incidents_own_action(t: &T) {
    let group = t.group("Desktop", &["gus@acme.test"], &[]).await;
    let inc = t.incident("Keyboard dead", group).await;
    let r = t.k.invoke(&t.desk, Invocation::new(TAKE, json!({"id": inc, "params": {"by": "gus@acme.test"}})).key("take-1")).await.expect("taken");
    assert_eq!(r.result["status"], "In Progress");
    let d = t.get(inc).await;
    assert_eq!((d["status"].as_str(), d["assigned_to"].as_str()), (Some("In Progress"), Some("gus@acme.test")));
    let requester = t.user("req2@acme.test", &["Requester"]).await;
    let refused = t.k.invoke(&requester, Invocation::new(TAKE, json!({"id": inc, "params": {}})).key("take-2")).await;
    assert!(refused.is_err(), "a requester cannot take an incident");
}
