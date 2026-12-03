//! The service dashboard IT Services ships (S8-A-ITSM, `FERRUM_ITSM_TEST_DATABASE_URL`, reset first): it arrives with Studio
//! as standard items, each figure read with the viewer's own rights, the group filter narrowing what has the field. Modelled
//! on Helpdesk's `tests/dashboard_it.rs`.

use chrono::{Duration, Utc};
use ferrum_kernel::capability::Invocation;
use ferrum_kernel::tenant::NewTenant;
use ferrum_kernel::{Ctx, Db, DbConfig, Doc, HookRegistry, Kernel, KernelSettings};
use ferrum_meta::Catalog;
use ferrum_studio::builder;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

const PASSWORD: &str = "Correct-Horse-9";

fn obj(v: Value) -> Doc {
    v.as_object().cloned().unwrap()
}

fn uid(v: &Value) -> Uuid {
    v.as_str().unwrap_or_else(|| panic!("not an id: {v}")).parse().unwrap()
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

#[test]
fn itsm_items_install_and_show_with_a_service_desk_persons_rights() {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().thread_stack_size(16 << 20).build().unwrap();
    rt.block_on(async { tokio::spawn(scenario()).await.unwrap() });
}

async fn kernel_with_studio() -> Arc<Kernel> {
    let url = std::env::var("FERRUM_ITSM_TEST_DATABASE_URL").unwrap_or_else(|_| "postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_test".into());
    let db = Db::connect(DbConfig { url: url.clone(), max_connections: 16, ..Default::default() }).await.expect("connect");
    sqlx::raw_sql("drop schema if exists vault cascade; drop schema if exists public cascade; create schema public;").execute(&db.pool).await.expect("reset");
    ferrum_kernel::vault::open(&db, opener(&url), false).await.expect("the vault");
    let studio: Vec<String> = ferrum_studio::packages().expect("Studio's packages").iter().map(|p| p.name().to_string()).collect();
    let mut packages = ferrum_domain::packages().expect("platform packages");
    packages.extend(ferrum_studio::packages().expect("Studio's packages"));
    // IT Services alone: its connectors need their apps, which this suite does not run.
    packages.extend(
        ferrum_app_itsm::packages()
            .expect("app packages")
            .into_iter()
            .filter(|p| p.name() != ferrum_app_itsm::CONNECTOR_PACKAGE && p.name() != ferrum_app_itsm::VOICE_PACKAGE),
    );
    let mut hooks = HookRegistry::default();
    ferrum_domain::register(&mut hooks);
    hooks.app("studio", &studio, ferrum_studio::register).own("studio", &studio);
    hooks.app("itsm", &[], ferrum_app_itsm::register);
    let k = Kernel::boot(db, Catalog::from_packages(packages).expect("catalog"), hooks, KernelSettings::default(), None).await.expect("boot");
    ferrum_domain::maintenance(&k).await.expect("partitions");
    k
}

async fn user(k: &Kernel, admin: &Ctx, tenant: Uuid, email: &str, roles: &[&str]) -> Ctx {
    let roles: Vec<String> = roles.iter().map(|r| r.to_string()).collect();
    let id = k.create_user(admin, email, email, Some(PASSWORD), &roles, false).await.expect("user");
    k.load_ctx(tenant, id, None, "it".into()).await.expect("ctx")
}

/// The dashboard as `ctx` reads it through the operation agents and pages use, by the layout's `i`; `values` the filter values.
async fn board(k: &Kernel, ctx: &Ctx, id: Uuid, values: Value) -> Result<BTreeMap<String, Value>, ferrum_kernel::Error> {
    let params = json!({"dashboard": id.to_string(), "values": values.to_string(), "fresh": true});
    let data = k.invoke(ctx, Invocation::new("studio.dashboard.data", json!({"params": params}))).await?.result;
    Ok(data["items"].as_array().unwrap().iter().map(|i| (i["i"].as_str().unwrap().to_string(), i["widget"].clone())).collect())
}

/// A card's figure as text.
fn figure(seen: &BTreeMap<String, Value>, i: &str) -> String {
    let v = &seen.get(i).unwrap_or_else(|| panic!("{i} is on the dashboard: {seen:?}"))["value"];
    v.as_str().map_or_else(|| v.to_string(), String::from)
}

/// The sum of a chart's measure over its rows.
fn total(seen: &BTreeMap<String, Value>, i: &str) -> f64 {
    let data = &seen.get(i).unwrap_or_else(|| panic!("{i} is on the dashboard: {seen:?}"))["data"];
    let measure = data["columns"].as_array().and_then(|c| c.iter().find(|x| x["role"] == "measure")).and_then(|c| c["name"].as_str()).unwrap_or("count");
    data["rows"].as_array().into_iter().flatten().map(|r| r[measure].as_f64().or_else(|| r[measure].as_str().and_then(|t| t.parse().ok())).unwrap_or(0.0)).sum()
}

async fn scenario() {
    let k = kernel_with_studio().await;
    // Installing is the first assertion: a bad item fails it, naming the item.
    let tenant = k
        .create_tenant(NewTenant {
            slug: "itdash".into(),
            name: "Acme IT".into(),
            admin_email: "admin@acme.test".into(),
            admin_password: PASSWORD.into(),
            admin_name: None,
            packages: vec!["itsm".into(), "studio".into()],
            settings: Some(json!({"timezone": "UTC"})),
        })
        .await
        .expect("IT Services and Studio install together, every item passing Studio's own checks");
    let session = k.login("itdash", "admin@acme.test", PASSWORD).await.expect("login");
    let admin = k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");

    // The eight items, standard and the package's.
    let mut shipped = 0;
    for (kind, n) in [("NumberCard", 3), ("DashboardChart", 4), ("Dashboard", 1)] {
        let listed = builder::list(&k, &admin, kind, None, None, Some("itsm")).await.unwrap();
        let rows = listed["rows"].as_array().unwrap();
        assert_eq!(rows.len(), n, "{kind}: {listed}");
        assert!(rows.iter().all(|r| r["is_standard"] == json!(true)), "{kind} standard: {listed}");
        shipped += rows.len();
    }
    assert_eq!(shipped, 8, "the eight items exist");
    let listed = builder::list(&k, &admin, "Dashboard", None, None, Some("itsm")).await.unwrap();
    let row = &listed["rows"][0];
    assert_eq!(row["label"].as_str(), Some("ITSM service"));
    let id = uid(&row["id"]);

    // Three open incidents: one P1 on a critical item (major), whose resolution target is missed five hours on; two others.
    let core = uid(&k.insert(&admin, "ConfigurationItem", obj(json!({"ci_name": "Core network", "criticality": "Critical"}))).await.unwrap()["id"]);
    let network = uid(&k.insert(&admin, "ItGroup", obj(json!({"group_name": "Network", "members": [{"member": "ann@acme.test"}]}))).await.unwrap()["id"]);
    let apps = uid(&k.insert(&admin, "ItGroup", obj(json!({"group_name": "Apps", "members": [{"member": "bob@acme.test"}]}))).await.unwrap()["id"]);
    let incident = |title: &'static str, extra: Value| {
        let (k, admin) = (k.clone(), admin.clone());
        async move {
            let mut v = json!({"title": title});
            v.as_object_mut().unwrap().extend(obj(extra));
            k.insert(&admin, "Incident", obj(v)).await.expect("incident")
        }
    };
    let down =
        incident("Core switch down", json!({"ci": core.to_string(), "impact": "High", "urgency": "High", "assignment_group": network.to_string()})).await;
    assert_eq!((down["priority"].as_str(), down["major"].as_bool()), (Some("P1"), Some(true)), "{down:?}");
    incident("Printer jam", json!({"assignment_group": apps.to_string()})).await;
    incident("Mail slow", json!({"impact": "Low", "urgency": "Low"})).await;
    k.sweep_targets_at(Utc::now() + Duration::hours(5)).await.unwrap();
    // Two open requests, one for each group.
    let offer = uid(&k.insert(&admin, "ServiceOffering", obj(json!({"offering_name": "Badge"}))).await.unwrap()["id"]);
    for group in [network, apps] {
        k.insert(&admin, "CatalogRequest", obj(json!({"offering": offer.to_string(), "assignment_group": group.to_string()}))).await.expect("request");
    }

    // A Service Desk person reads the exact figures; nothing errs.
    let desk = user(&k, &admin, tenant, "desk@acme.test", &["Service Desk", "Studio User"]).await;
    let seen = board(&k, &desk, id, json!({})).await.expect("the desk reads its dashboard");
    assert_eq!((figure(&seen, "open"), figure(&seen, "missed"), figure(&seen, "major")), ("3".into(), "1".into(), "1".into()), "{seen:?}");
    for (i, w) in &seen {
        assert!(w.get("error").is_none_or(Value::is_null), "{i} has no error: {w}");
    }
    for chart in ["priority", "opened", "changes", "requests"] {
        assert!(seen.contains_key(chart), "{chart} is drawn");
    }
    assert_eq!(total(&seen, "requests"), 2.0, "both open requests");

    // A person with only Requester (and Studio's own role, so the gate lets them ask) is not told it exists.
    let asker = user(&k, &admin, tenant, "ann.req@acme.test", &["Requester", "Studio User"]).await;
    let e = board(&k, &asker, id, json!({})).await.expect_err("not shared with a Requester");
    assert_eq!(e.code(), "not_found", "its existence is not disclosed");

    a_group_filter_narrows_the_incident_cards(&k, &admin, tenant, id, network, &seen).await;
}

/// The dashboard's filter `assignment_group` lands on each widget's field of that name: the incident cards and the request
/// chart narrow to the group; the change chart, whose entity has no such field, is unchanged.
async fn a_group_filter_narrows_the_incident_cards(k: &Kernel, admin: &Ctx, tenant: Uuid, id: Uuid, network: Uuid, whole: &BTreeMap<String, Value>) {
    // (A second person of the desk, as the first one's figures are kept for a few seconds.)
    let desk2 = user(k, admin, tenant, "desk2@acme.test", &["Service Desk", "Studio User"]).await;
    let part = board(k, &desk2, id, json!({"assignment_group": network.to_string()})).await.expect("filtered");
    assert_eq!(figure(&part, "open"), "1", "the Network group's one open incident: {part:?}");
    assert_eq!((figure(&part, "missed"), figure(&part, "major")), ("1".into(), "1".into()));
    assert_eq!(total(&part, "requests"), 1.0, "the request chart narrows too");
    assert_eq!(total(&part, "changes"), total(whole, "changes"), "changes have no group: unchanged");
}
