//! Releases that group changes, against a real PostgreSQL (`FERRUM_ITSM_CHANGE_TEST_DATABASE_URL`, default
//! `postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_change_test`; reset first): changes join one release, it is
//! scheduled for its window, deployed only when its changes are implemented, rolled back with why, and the change
//! calendar names it.

use ferrum_kernel::capability::Invocation;
use ferrum_kernel::tenant::NewTenant;
use ferrum_kernel::{Ctx, Db, DbConfig, Doc, Error, HookRegistry, Kernel, KernelSettings};
use ferrum_meta::Catalog;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// A role that may change releases but reads no change.
const BLIND: &str = "package: itsm_blind\nversion: 0.1.0\ndepends: [itsm]\nroles:\n  - name: Release Clerk\n    permissions:\n      \
- {entity: Release, read: true, write: true, create: true}\n";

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
    ci: Uuid,
    standard: Uuid,
}

impl T {
    async fn user(&self, email: &str, roles: &[&str]) -> Ctx {
        let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
        let id = self.k.create_user(&self.admin, email, email, Some("Correct-Horse-9"), &roles, false).await.expect("user");
        let s = self.k.login("itrelease", email, "Correct-Horse-9").await.expect("login");
        self.k.load_ctx(self.tenant, id, Some(s.token_version), "it".into()).await.expect("ctx")
    }
    async fn get(&self, entity: &str, id: Uuid) -> Doc {
        self.k.get(&self.admin, entity, id, false).await.unwrap_or_else(|e| panic!("get {entity}: {e:?}"))
    }
    async fn act(&self, ctx: &Ctx, entity: &str, id: Uuid, action: &str, params: Value) -> Result<Value, Error> {
        self.k.run_action(ctx, entity, id, action, params).await
    }
    /// A standard change, approved in advance (the workspace decides by one manager, as one upgraded from 0.3 does).
    async fn change(&self, desk: &Ctx, title: &str, day: &str) -> Uuid {
        let c = self
            .k
            .insert(
                desk,
                "ItChange",
                obj(json!({"title": title, "ci": self.ci.to_string(), "change_type": self.standard.to_string(),
                       "planned_start": format!("{day}T02:00:00Z"), "planned_end": format!("{day}T03:00:00Z")})),
            )
            .await
            .unwrap();
        let c = uid(&c["id"]);
        self.act(desk, "ItChange", c, "submit_change", Value::Null).await.expect("approved in advance");
        c
    }
    async fn release(&self, mgr: &Ctx, name: &str, window: bool) -> Uuid {
        let mut v = json!({"release_name": name, "release_plan": "Deploy in order", "rollback_plan": "Restore"});
        if window {
            v["planned_start"] = json!("2031-05-01T01:00:00Z");
            v["planned_end"] = json!("2031-05-01T05:00:00Z");
        }
        uid(&self.k.insert(mgr, "Release", obj(v)).await.unwrap()["id"])
    }
    async fn add(&self, who: &Ctx, release: Uuid, change: Uuid) -> Result<Value, Error> {
        self.act(who, "Release", release, "add_change", json!({"change": change.to_string()})).await
    }
}

#[test]
fn releases_that_group_changes() {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().thread_stack_size(16 << 20).build().unwrap();
    rt.block_on(async { tokio::spawn(scenario()).await.unwrap() });
}

async fn scenario() {
    let url =
        std::env::var("FERRUM_ITSM_CHANGE_TEST_DATABASE_URL").unwrap_or_else(|_| "postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_change_test".into());
    let db = Db::connect(DbConfig { url, max_connections: 16, ..Default::default() }).await.expect("connect");
    sqlx::raw_sql("drop schema if exists public cascade; create schema public;").execute(&db.pool).await.expect("reset");
    let mut packages = ferrum_domain::packages().expect("platform packages");
    packages.extend(
        ferrum_app_itsm::packages()
            .expect("app packages")
            .into_iter()
            .filter(|p| p.name() != ferrum_app_itsm::CONNECTOR_PACKAGE && p.name() != ferrum_app_itsm::VOICE_PACKAGE),
    );
    let files = std::collections::BTreeMap::from([("package.yaml".to_string(), BLIND.to_string())]);
    packages.push(ferrum_meta::catalog::load_package_files(&files).expect("the test's package"));
    let catalog = Catalog::from_packages(packages).expect("catalog");
    let mut hooks = HookRegistry::default();
    ferrum_domain::register(&mut hooks);
    hooks.app("itsm", &[], ferrum_app_itsm::register);
    let k = Kernel::boot(db, catalog, hooks, KernelSettings::default(), None).await.expect("boot");
    ferrum_domain::maintenance(&k).await.expect("partitions");
    for source in ferrum_app_itsm::reports() {
        ferrum_domain::reports::add_source(source);
    }
    let tenant = k
        .create_tenant(NewTenant {
            slug: "itrelease".into(),
            name: "Acme IT".into(),
            admin_email: "admin@acme.test".into(),
            admin_password: "Correct-Horse-9".into(),
            admin_name: None,
            packages: vec!["itsm".into(), "itsm_blind".into()],
            settings: Some(json!({"timezone": "UTC"})),
        })
        .await
        .expect("tenant");
    let session = k.login("itrelease", "admin@acme.test", "Correct-Horse-9").await.expect("login");
    let admin = k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");
    let ci = uid(&k.insert(&admin, "ConfigurationItem", obj(json!({"ci_name": "Shop", "ci_type": "Business Service"}))).await.unwrap()["id"]);
    let standard = {
        let q = ferrum_kernel::ListQuery { filters: ferrum_kernel::query::parse_filters(&json!({"type_name": "Standard"})).unwrap(), ..Default::default() };
        uid(&k.list(&admin, "ChangeType", &q).await.unwrap().rows[0]["id"])
    };
    let t = T { k: k.clone(), tenant, admin, ci, standard };
    let desk = t.user("desk@acme.test", &["Service Desk"]).await;
    let mgr = t.user("mgr@acme.test", &["Change Manager"]).await;

    every_release_action_says_what_done_means(&t).await;
    a_release_gathers_changes(&t, &desk, &mgr).await;
    a_change_is_in_one_release(&t, &desk, &mgr).await;
    one_change_two_releases_at_once_joins_one(&t, &desk, &mgr).await;
    the_change_is_locked_while_it_joins(&t, &desk, &mgr).await;
    a_closed_change_does_not_join(&t, &desk, &mgr).await;
    a_release_without_a_window_is_not_scheduled(&t, &mgr).await;
    an_empty_release_does_not_deploy(&t, &mgr).await;
    it_deploys_only_when_its_changes_are_implemented(&t, &desk, &mgr).await;
    the_release_field_is_set_only_from_the_release(&t, &desk, &mgr).await;
    the_service_desk_reads_and_does_not_move_a_release(&t, &desk, &mgr).await;
    a_clerk_who_writes_releases_does_not_move_a_release(&t, &mgr).await;
    a_change_the_caller_cannot_read_is_not_found(&t, &desk, &mgr).await;
}

const IDS: [&str; 6] = [
    "itsm.release.schedule_release",
    "itsm.release.mark_deployed",
    "itsm.release.roll_back",
    "itsm.release.cancel_release",
    "itsm.release.add_change",
    "itsm.release.remove_change",
];

async fn every_release_action_says_what_done_means(t: &T) {
    for id in IDS {
        let c = t.k.capability(&t.admin, id).unwrap_or_else(|x| panic!("{id}: {x:?}"));
        assert!(!c.completion.ends_with("is done, committed with this receipt"), "{id}: {}", c.completion);
        assert!(c.output["properties"].is_object(), "{id}: {}", c.output);
    }
}

async fn a_release_gathers_changes(t: &T, desk: &Ctx, mgr: &Ctx) {
    let r = t.release(mgr, "November", true).await;
    let (a, b) = (t.change(desk, "Patch A", "2031-05-01").await, t.change(desk, "Patch B", "2031-05-02").await);
    t.add(mgr, r, a).await.expect("joins");
    let two =
        t.k.invoke(mgr, Invocation::new("itsm.release.add_change", json!({"id": r, "params": {"change": b.to_string()}})).key("g1")).await.expect("joins");
    assert_eq!(two.result["changes"], json!(2));
    for c in [a, b] {
        assert_eq!(t.get("ItChange", c).await["release"], json!(r.to_string()));
    }
}

async fn a_change_is_in_one_release(t: &T, desk: &Ctx, mgr: &Ctx) {
    let (first, second) = (t.release(mgr, "First", true).await, t.release(mgr, "Second", true).await);
    let c = t.change(desk, "Patch C", "2031-05-03").await;
    t.add(mgr, first, c).await.unwrap();
    let number = t.get("Release", first).await["number"].as_str().unwrap().to_string();
    let r = t.add(mgr, second, c).await;
    assert!(format!("{r:?}").contains(&format!("is in {number} already")), "{r:?}");
    t.act(mgr, "Release", first, "remove_change", json!({"change": c.to_string()})).await.expect("taken out");
    assert!(t.get("ItChange", c).await["release"].is_null());
    t.add(mgr, second, c).await.expect("now it joins");
    let r = t.act(mgr, "Release", first, "remove_change", json!({"change": c.to_string()})).await;
    assert!(format!("{r:?}").contains("is not in this release"), "{r:?}");
}

async fn one_change_two_releases_at_once_joins_one(t: &T, desk: &Ctx, mgr: &Ctx) {
    let (x, y) = (t.release(mgr, "Race X", true).await, t.release(mgr, "Race Y", true).await);
    let c = t.change(desk, "Patch R", "2031-05-04").await;
    let (a, b) = tokio::join!(t.add(mgr, x, c), t.add(mgr, y, c));
    assert_eq!([a.is_ok(), b.is_ok()].iter().filter(|ok| **ok).count(), 1, "{a:?} {b:?}");
    let held = t.get("ItChange", c).await["release"].as_str().unwrap().parse::<Uuid>().unwrap();
    assert!(held == x || held == y);
}

/// Adding a change takes its row first, so two releases take turns on it: with the row held elsewhere, the add waits (seen in
/// `pg_stat_activity`), and goes through once it is let go.
async fn the_change_is_locked_while_it_joins(t: &T, desk: &Ctx, mgr: &Ctx) {
    let x = t.release(mgr, "Lock X", true).await;
    let c = t.change(desk, "Patch L", "2031-05-12").await;
    let mut hold = t.k.db.tenant_tx(t.tenant).await.unwrap();
    sqlx::query("select 1 from e_it_change where tenant_id = $1 and id = $2 for update").bind(t.tenant).bind(c).execute(&mut *hold).await.unwrap();
    let join = t.add(mgr, x, c);
    let watch = async {
        let mut seen = false;
        for _ in 0..200 {
            let waiting: i64 =
                sqlx::query_scalar("select count(*) from pg_stat_activity where wait_event_type = 'Lock'").fetch_one(&t.k.db.pool).await.unwrap();
            if waiting > 0 {
                seen = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        hold.commit().await.unwrap();
        seen
    };
    let (joined, seen) = tokio::join!(join, watch);
    assert!(seen, "adding the change waits for whoever holds it");
    joined.expect("and joins once it is let go");
    assert_eq!(t.get("ItChange", c).await["release"], json!(x.to_string()));
}

async fn a_closed_change_does_not_join(t: &T, desk: &Ctx, mgr: &Ctx) {
    let r = t.release(mgr, "Late", true).await;
    let c = t.change(desk, "Patch D", "2031-05-05").await;
    t.act(desk, "ItChange", c, "implement", Value::Null).await.unwrap();
    t.act(desk, "ItChange", c, "close_change", Value::Null).await.unwrap();
    let out = t.add(mgr, r, c).await;
    assert!(matches!(&out, Err(Error::Validation(f)) if f[0].field == "change"), "{out:?}");
}

async fn a_release_without_a_window_is_not_scheduled(t: &T, mgr: &Ctx) {
    let r = t.release(mgr, "Someday", false).await;
    let out = t.act(mgr, "Release", r, "schedule_release", Value::Null).await;
    assert!(format!("{out:?}").contains("a scheduled release has its window"), "{out:?}");
    assert_eq!(t.get("Release", r).await["status"], "Planning");
}

async fn an_empty_release_does_not_deploy(t: &T, mgr: &Ctx) {
    let r = t.release(mgr, "Empty", true).await;
    t.act(mgr, "Release", r, "schedule_release", Value::Null).await.unwrap();
    let out = t.act(mgr, "Release", r, "mark_deployed", Value::Null).await;
    assert!(format!("{out:?}").contains("add one first"), "{out:?}");
    assert_eq!(t.get("Release", r).await["status"], "Scheduled");
}

async fn it_deploys_only_when_its_changes_are_implemented(t: &T, desk: &Ctx, mgr: &Ctx) {
    let r = t.release(mgr, "December", true).await;
    let (a, b) = (t.change(desk, "Patch E", "2031-05-06").await, t.change(desk, "Patch F", "2031-05-07").await);
    t.add(mgr, r, a).await.unwrap();
    t.add(mgr, r, b).await.unwrap();
    t.act(mgr, "Release", r, "schedule_release", Value::Null).await.unwrap();
    t.act(desk, "ItChange", a, "implement", Value::Null).await.unwrap();
    let out = t.act(mgr, "Release", r, "mark_deployed", Value::Null).await;
    let waiting = t.get("ItChange", b).await["number"].as_str().unwrap().to_string();
    assert!(format!("{out:?}").contains(&format!("1 of its changes are not implemented yet: {waiting}")), "{out:?}");
    t.act(desk, "ItChange", b, "implement", Value::Null).await.unwrap();
    t.act(mgr, "Release", r, "mark_deployed", Value::Null).await.expect("deployed");
    let d = t.get("Release", r).await;
    assert_eq!((d["status"].as_str(), d["deployed_at"].is_string()), (Some("Deployed"), true));
    a_deployed_release_keeps_its_changes(t, desk, mgr, r, a).await;
    the_calendar_names_the_release(t, mgr, &d).await;
    roll_back_says_why(t, mgr, r, [a, b]).await;
}

async fn a_deployed_release_keeps_its_changes(t: &T, desk: &Ctx, mgr: &Ctx, r: Uuid, a: Uuid) {
    let c = t.change(desk, "Patch G", "2031-05-08").await;
    assert!(matches!(t.add(mgr, r, c).await, Err(Error::Invalid(_))));
    assert!(matches!(t.act(mgr, "Release", r, "remove_change", json!({"change": a.to_string()})).await, Err(Error::Invalid(_))));
    assert_eq!(t.get("ItChange", a).await["release"], json!(r.to_string()));
}

async fn the_calendar_names_the_release(t: &T, mgr: &Ctx, release: &Doc) {
    let p: HashMap<String, String> = [("from_date", "2031-05-01"), ("to_date", "2031-05-31")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    // The calendar shows scheduled changes: one of the release's, approved and not yet done.
    let r = t.release(mgr, "Calendar", true).await;
    let desk = t.user("desk.cal@acme.test", &["Service Desk"]).await;
    let c = t.change(&desk, "Patch H", "2031-05-09").await;
    t.add(mgr, r, c).await.unwrap();
    let cal = ferrum_domain::reports::run(&t.k, mgr, "itsm_change_calendar", &p).await.expect("the calendar");
    let number = t.get("ItChange", c).await["number"].clone();
    let row = cal["rows"].as_array().unwrap().iter().find(|x| x["number"] == number).cloned().unwrap_or_else(|| panic!("{cal}"));
    assert_eq!(row["release"], t.get("Release", r).await["number"], "{row}");
    let _ = release;
}

async fn roll_back_says_why(t: &T, mgr: &Ctx, r: Uuid, changes: [Uuid; 2]) {
    let out = t.act(mgr, "Release", r, "roll_back", Value::Null).await;
    assert!(matches!(&out, Err(Error::Validation(_) | Error::Invalid(_))) && format!("{out:?}").contains("reason"), "{out:?}");
    assert_eq!(t.get("Release", r).await["status"], "Deployed", "not rolled back without why");
    t.act(mgr, "Release", r, "roll_back", json!({"reason": "Checkout broke"})).await.expect("rolled back");
    let d = t.get("Release", r).await;
    assert_eq!((d["status"].as_str(), d["rollback_reason"].as_str()), (Some("Rolled Back"), Some("Checkout broke")));
    for c in changes {
        assert_eq!(t.get("ItChange", c).await["status"], "Implemented", "each change as it was");
    }
}

async fn the_release_field_is_set_only_from_the_release(t: &T, desk: &Ctx, mgr: &Ctx) {
    let r = t.release(mgr, "Sideways", true).await;
    let c = t.change(desk, "Patch I", "2031-05-10").await;
    for who in [mgr, &t.admin] {
        let _ = t.k.update(who, "ItChange", c, obj(json!({"release": r.to_string()})), None).await;
        assert!(t.get("ItChange", c).await["release"].is_null(), "only Add a Change sets it");
    }
}

async fn the_service_desk_reads_and_does_not_move_a_release(t: &T, desk: &Ctx, mgr: &Ctx) {
    let r = t.release(mgr, "Read only", true).await;
    assert!(t.k.get(desk, "Release", r, false).await.is_ok(), "the desk reads it");
    let out = t.act(desk, "Release", r, "schedule_release", Value::Null).await;
    assert!(matches!(out, Err(Error::Forbidden(_))), "{out:?}");
    assert_eq!(t.get("Release", r).await["status"], "Planning");
}

/// The moves are the Change Manager's: a role that may write releases (the clerk) adds changes and moves none.
async fn a_clerk_who_writes_releases_does_not_move_a_release(t: &T, mgr: &Ctx) {
    let clerk = t.user("clerk2@acme.test", &["Release Clerk"]).await;
    let r = t.release(mgr, "Clerk's", true).await;
    for action in ["schedule_release", "cancel_release"] {
        let out = t.act(&clerk, "Release", r, action, Value::Null).await;
        assert!(matches!(out, Err(Error::Forbidden(_))), "{action}: {out:?}");
    }
    assert_eq!(t.get("Release", r).await["status"], "Planning");
    t.act(mgr, "Release", r, "schedule_release", Value::Null).await.expect("the manager schedules it");
    for (action, params) in [("mark_deployed", Value::Null), ("roll_back", json!({"reason": "no"}))] {
        let out = t.act(&clerk, "Release", r, action, params).await;
        assert!(matches!(out, Err(Error::Forbidden(_))), "{action}: {out:?}");
    }
    assert_eq!(t.get("Release", r).await["status"], "Scheduled");
}

async fn a_change_the_caller_cannot_read_is_not_found(t: &T, desk: &Ctx, mgr: &Ctx) {
    let clerk = t.user("clerk@acme.test", &["Release Clerk"]).await;
    let r = t.release(mgr, "Blind", true).await;
    let c = t.change(desk, "Patch J", "2031-05-11").await;
    let out = t.add(&clerk, r, c).await;
    // A role with no rule on changes at all is refused the read outright (Forbidden); not found is for a record outside a
    // reach the caller has on the entity.
    assert!(matches!(out, Err(Error::Forbidden(_))), "{out:?}");
    assert!(t.get("ItChange", c).await["release"].is_null());
}
