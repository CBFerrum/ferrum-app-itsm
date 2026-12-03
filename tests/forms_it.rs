//! A resolved incident's satisfaction survey through Forms (S11-C6), against a real PostgreSQL
//! (`FERRUM_ITSM_FORMS_TEST_DATABASE_URL`, default `postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_forms_test`; reset
//! first) with the real Forms app: one invitation per resolution, the CSAT score kept on the incident by Forms' event (the
//! latest revision only), and an incident resolved as before where the survey is refused or the connector is missing.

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
    desk: Ctx,
}

impl T {
    async fn get(&self, id: Uuid) -> Doc {
        self.k.get(&self.admin, "Incident", id, false).await.unwrap_or_else(|e| panic!("get an incident: {e:?}"))
    }

    /// IT Services Settings, as an administrator sets them.
    async fn settings(&self, values: Value) {
        let found = self.k.list(&self.admin, "ItsmSettings", &ListQuery::default()).await.unwrap().rows;
        match found.first() {
            Some(s) => {
                self.k.update(&self.admin, "ItsmSettings", uid(&s["id"]), obj(values), None).await.expect("settings");
            }
            None => {
                self.k.insert(&self.admin, "ItsmSettings", obj(values)).await.expect("settings");
            }
        }
    }

    /// A published survey with a CSAT metric read from its rating question.
    async fn survey(&self, title: &str, publish: bool) -> Uuid {
        let form = json!({"title": title, "kind": "Survey", "min_fill_seconds": 0, "survey_metric": "CSAT", "metric_question": "csat",
                          "survey_cooldown_days": 0,
                          "questions": [{"key": "csat", "label": "How satisfied are you?", "question_type": "rating", "required": true}]});
        let form = uid(&self.k.insert(&self.admin, "Form", obj(form)).await.expect("form")["id"]);
        if publish {
            self.k.run_action(&self.admin, "Form", form, "publish", json!({})).await.expect("published");
        }
        form
    }

    async fn incident(&self, title: &str, caller: &str) -> Uuid {
        let v = json!({"title": title, "caller_email": caller, "caller_name": "Eve"});
        uid(&self.k.insert(&self.desk, "Incident", obj(v)).await.expect("incident")["id"])
    }

    async fn resolve(&self, id: Uuid, how: &str) {
        self.k.update(&self.desk, "Incident", id, obj(json!({"status": "Resolved", "resolution": how})), None).await.expect("resolved");
    }

    /// The invitations of `form`: (event key, recipient, subject entity, subject id), in the order made.
    async fn invitations(&self, form: Uuid) -> Vec<(String, String, String, String)> {
        let mut tx = self.k.db.tenant_tx(self.tenant).await.unwrap();
        let rows = sqlx::query_as(
            "select event_key, recipient_email::text, subject_entity, subject_id from e_form_invitation where tenant_id = $1 and form = $2 order by created_at",
        )
        .bind(self.tenant)
        .bind(form)
        .fetch_all(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        rows
    }

    /// Forms says a survey about an incident was answered, as its event does: ids and the score, never an answer.
    async fn answered(&self, incident: Uuid, metric: &str, score: &str, revision: i64) {
        let payload = json!({"form": Uuid::now_v7(), "invitation": Uuid::now_v7(), "response": Uuid::now_v7(), "revision": revision,
                             "subject_entity": "Incident", "subject_id": incident.to_string(), "event_key": format!("csat:{incident}:0"),
                             "metric": metric, "metric_score": score});
        let mut tx = self.k.db.tenant_tx(self.tenant).await.unwrap();
        ferrum_kernel::outbox::enqueue(&mut tx, self.tenant, "forms.survey_answered", Some("FormResponse"), None, payload).await.expect("enqueued");
        tx.commit().await.unwrap();
        while self.k.dispatch_outbox_once().await.unwrap_or(0) > 0 {}
    }

    /// The score kept on the incident, as a number.
    async fn csat(&self, incident: Uuid) -> Option<f64> {
        let v = self.get(incident).await["itf_csat"].clone();
        v.as_f64().or_else(|| v.as_str().and_then(|t| t.parse().ok()))
    }
}

#[test]
fn satisfaction_surveys() {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().thread_stack_size(16 << 20).build().unwrap();
    rt.block_on(async { tokio::spawn(scenario()).await.unwrap() });
}

async fn scenario() {
    let url = std::env::var("FERRUM_ITSM_FORMS_TEST_DATABASE_URL").unwrap_or_else(|_| "postgres://ferrum:ferrum@localhost:5432/ferrum_itsm_forms_test".into());
    let db = Db::connect(DbConfig { url, max_connections: 16, ..Default::default() }).await.expect("connect");
    sqlx::raw_sql("drop schema if exists public cascade; create schema public;").execute(&db.pool).await.expect("reset");
    let mut packages = ferrum_domain::packages().expect("platform packages");
    packages
        .extend(ferrum_app_itsm::packages().expect("app packages").into_iter().filter(|p| p.name() == "itsm" || p.name() == ferrum_app_itsm::FORMS_PACKAGE));
    packages.extend(ferrum_app_forms::packages().expect("Forms' packages"));
    let catalog = Catalog::from_packages(packages).expect("catalog");
    let mut hooks = HookRegistry::default();
    ferrum_domain::register(&mut hooks);
    // IT Services' own packages, as the server says an app owns them: its call through `uses` is granted by them.
    hooks.app("itsm", &[], ferrum_app_itsm::register);
    let itsm_packages: Vec<String> = ferrum_app_itsm::packages().unwrap().iter().map(|p| p.name().to_string()).collect();
    hooks.own("itsm", &itsm_packages);
    hooks.app("forms", &[], ferrum_app_forms::register);
    let forms_packages: Vec<String> = ferrum_app_forms::packages().unwrap().iter().map(|p| p.name().to_string()).collect();
    hooks.own("forms", &forms_packages);
    let k = Kernel::boot(db, catalog, hooks, KernelSettings::default(), None).await.expect("boot");
    ferrum_domain::maintenance(&k).await.expect("partitions");
    let tenant = k
        .create_tenant(NewTenant {
            slug: "itforms".into(),
            name: "Acme IT".into(),
            admin_email: "admin@acme.test".into(),
            admin_password: PASSWORD.into(),
            admin_name: None,
            packages: vec!["itsm".into(), "forms".into(), ferrum_app_itsm::FORMS_PACKAGE.into()],
            settings: Some(json!({"timezone": "UTC"})),
        })
        .await
        .expect("tenant");
    let session = k.login("itforms", "admin@acme.test", PASSWORD).await.expect("login");
    let admin = k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");
    let id = k.create_user(&admin, "desk@acme.test", "desk@acme.test", Some(PASSWORD), &["Service Desk".to_string()], false).await.expect("user");
    let desk = k.load_ctx(tenant, id, None, "it".into()).await.expect("ctx");
    let t = T { k: k.clone(), tenant, admin, desk };

    let incident = a_resolved_incident_gets_one_csat(&t).await;
    the_score_comes_back_by_event(&t, incident).await;
    a_refused_survey_never_stops_the_resolution(&t).await;
    itsm_without_forms_resolves_as_before(&t).await;
}

/// The design's test: one invitation per resolution, for the caller, about the incident.
async fn a_resolved_incident_gets_one_csat(t: &T) -> Uuid {
    let form = t.survey("After your incident", true).await;
    t.settings(json!({"itf_survey_form": form.to_string()})).await;
    let inc = t.incident("Laptop will not boot", "eve@acme.test").await;
    assert!(t.invitations(form).await.is_empty(), "nothing asked before it is resolved");
    t.resolve(inc, "Replaced the disk").await;
    let made = t.invitations(form).await;
    assert_eq!(made, vec![(format!("csat:{inc}:0"), "eve@acme.test".into(), "Incident".into(), inc.to_string())], "one invitation for the caller");
    assert_eq!(t.get(inc).await["itf_resolutions"], json!(1));
    // Saved again while resolved: no second invitation (the status-change check).
    t.k.update(&t.desk, "Incident", inc, obj(json!({"resolution": "Replaced the disk and the cable"})), None).await.expect("saved again");
    assert_eq!(t.invitations(form).await.len(), 1, "saving the resolved incident again asks no one");
    // Not resolved after all, then resolved again: asked again, under the next count (the counter).
    t.k.run_action(&t.desk, "Incident", inc, "reject_resolution", json!({"note": "Still dead"})).await.expect("reopened");
    t.resolve(inc, "Replaced the board").await;
    let made = t.invitations(form).await;
    assert_eq!(made.len(), 2, "a second resolution, a second invitation: {made:?}");
    assert_eq!(made[1].0, format!("csat:{inc}:1"));
    inc
}

/// The design's test: the score comes back by Forms' event, once, the latest revision only.
async fn the_score_comes_back_by_event(t: &T, inc: Uuid) {
    t.answered(inc, "CSAT", "4", 1).await;
    assert_eq!(t.csat(inc).await, Some(4.0));
    t.answered(inc, "CSAT", "4", 1).await;
    assert_eq!((t.csat(inc).await, t.get(inc).await["itf_survey_revision"].clone()), (Some(4.0), json!(1)), "the same answer again changes nothing");
    t.answered(inc, "CSAT", "2", 2).await;
    assert_eq!(t.csat(inc).await, Some(2.0), "a later revision replaces it");
    t.answered(inc, "CSAT", "5", 1).await;
    assert_eq!(t.csat(inc).await, Some(2.0), "a late revision 1 never overwrites revision 2");
    t.answered(inc, "NPS", "9", 3).await;
    assert_eq!(t.csat(inc).await, Some(2.0), "a metric other than CSAT changes nothing");
}

async fn a_refused_survey_never_stops_the_resolution(t: &T) {
    let draft = t.survey("Not published", false).await;
    t.settings(json!({"itf_survey_form": draft.to_string()})).await;
    let inc = t.incident("Printer offline", "sam@acme.test").await;
    t.resolve(inc, "Turned it on").await;
    assert_eq!(t.get(inc).await["status"], "Resolved", "the form is Draft: resolved all the same");
    assert!(t.invitations(draft).await.is_empty(), "no invitation");
}

async fn itsm_without_forms_resolves_as_before(t: &T) {
    let tenant =
        t.k.create_tenant(NewTenant {
            slug: "italone".into(),
            name: "Alone".into(),
            admin_email: "admin@alone.test".into(),
            admin_password: PASSWORD.into(),
            admin_name: None,
            packages: vec!["itsm".into()],
            settings: Some(json!({"timezone": "UTC"})),
        })
        .await
        .expect("a workspace without the connector");
    let session = t.k.login("italone", "admin@alone.test", PASSWORD).await.expect("login");
    let admin = t.k.load_ctx(tenant, session.user, Some(session.token_version), "it".into()).await.expect("ctx");
    let inc = uid(&t.k.insert(&admin, "Incident", obj(json!({"title": "Plain", "caller_email": "cy@alone.test"}))).await.expect("incident")["id"]);
    t.k.update(&admin, "Incident", inc, obj(json!({"status": "Resolved", "resolution": "Done"})), None).await.expect("resolved as before");
    assert!(admin.schema.entity("Incident").unwrap().field("itf_csat").is_none(), "no field of the connector");
}
