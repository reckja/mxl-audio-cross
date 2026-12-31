//! Tests with an in-process mock registry and the router driven by `oneshot`.
use super::resources::test_state;
use super::*;
use axum::body::Body;
use axum::extract::{Path, State as AxState};
use axum::http::{Request, StatusCode};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use http_body_util::BodyExt;
use serde_json::json;
use std::sync::atomic::AtomicBool;
use tower::ServiceExt;

#[derive(Default)]
struct Mock {
    log: Mutex<Vec<String>>,
    forget: AtomicBool,
    receivers: Mutex<Vec<Value>>,
}

impl Mock {
    fn log(&self) -> Vec<String> {
        lock(&self.log).clone()
    }
    fn clear(&self) {
        lock(&self.log).clear();
    }
}

async fn start_mock() -> (Arc<Mock>, u16) {
    let mock = Arc::new(Mock::default());
    let reg = "/x-nmos/registration/v1.3";
    let q = "/x-nmos/query/v1.3";
    let app = Router::new()
        .route(
            &format!("{reg}/resource"),
            post(|AxState(m): AxState<Arc<Mock>>, Json(b): Json<Value>| async move {
                lock(&m.log).push(format!("POST {}", b["type"].as_str().unwrap_or("?")));
                // Keep the label for assertions.
                lock(&m.log).push(format!("label {}", b["data"]["label"].as_str().unwrap_or("")));
                (StatusCode::CREATED, Json(b["data"].clone()))
            }),
        )
        .route(
            &format!("{reg}/health/nodes/{{id}}"),
            post(|AxState(m): AxState<Arc<Mock>>| async move {
                lock(&m.log).push("HEARTBEAT".into());
                if m.forget.swap(false, Ordering::SeqCst) {
                    StatusCode::NOT_FOUND
                } else {
                    StatusCode::OK
                }
            }),
        )
        .route(
            &format!("{reg}/resource/{{plural}}/{{id}}"),
            delete(|AxState(m): AxState<Arc<Mock>>, Path((p, _id)): Path<(String, String)>| async move {
                lock(&m.log).push(format!("DELETE {p}"));
                StatusCode::NO_CONTENT
            }),
        )
        .route(&format!("{q}/receivers"), get(|AxState(m): AxState<Arc<Mock>>| async move { Json(Value::Array(lock(&m.receivers).clone())) }))
        .route(&format!("{q}/senders/{{id}}"), get(|Path(id): Path<String>| async move { Json(json!({"id": id, "label": "Remote / Sender"})) }))
        .with_state(mock.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (mock, port)
}

fn cfg_with(port: Option<u16>) -> NmosConfig {
    let mut c = NmosConfig::local("test-seed", "192.0.2.10".parse().unwrap(), 3212);
    c.mxl_domain_id = Some("domain-example".into());
    if let Some(p) = port {
        c.registry = Some(("127.0.0.1".into(), p));
        c.query = Some(("127.0.0.1".into(), p));
    }
    c
}

fn posts(log: &[String]) -> Vec<&str> {
    log.iter().filter_map(|l| l.strip_prefix("POST ")).collect()
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(
            body.map(|b| Body::from(b.to_string()))
                .unwrap_or_else(Body::empty),
        )
        .unwrap();
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn rcv_id() -> Uuid {
    ids::receiver("test-seed", "in-a")
}
fn snd_id() -> Uuid {
    ids::sender("test-seed", "out-a")
}

#[tokio::test]
async fn registration_order_and_changes_only() {
    let (mock, port) = start_mock().await;
    let node = NmosNode::new(cfg_with(Some(port)));
    assert!(!node.is_registered());
    node.sync(&test_state()).await.unwrap();
    assert!(node.is_registered());
    assert_eq!(
        posts(&mock.log()),
        ["node", "device", "source", "flow", "sender", "receiver"]
    );

    // Same state again: nothing is pushed.
    mock.clear();
    node.sync(&test_state()).await.unwrap();
    assert!(mock.log().is_empty());

    // Rename: only the receiver and the sender (labels) change, with a new version.
    let before = lock(&node.inner.store).items[&rcv_id()].body["version"].clone();
    let mut st = test_state();
    st.inputs[0].nmos.sink = "Renamed / Receiver".into();
    node.sync(&st).await.unwrap();
    assert_eq!(posts(&mock.log()), ["receiver"]);
    assert!(mock.log().contains(&"label Renamed / Receiver".to_string()));
    let after = lock(&node.inner.store).items[&rcv_id()].body["version"].clone();
    assert_ne!(before, after);

    // Channel count change keeps the id.
    mock.clear();
    let c = st.inputs[0].channels[0].clone();
    st.inputs[0].channels.push(c);
    node.sync(&st).await.unwrap();
    assert_eq!(posts(&mock.log()), ["receiver"]);
    assert!(lock(&node.inner.store).items.contains_key(&rcv_id()));
}

#[tokio::test]
async fn removed_output_is_deleted_in_registry() {
    let (mock, port) = start_mock().await;
    let node = NmosNode::new(cfg_with(Some(port)));
    node.sync(&test_state()).await.unwrap();
    mock.clear();
    let mut st = test_state();
    st.outputs.clear();
    node.sync(&st).await.unwrap();
    let log = mock.log();
    assert_eq!(
        log.iter()
            .filter(|l| l.starts_with("DELETE"))
            .cloned()
            .collect::<Vec<_>>(),
        ["DELETE senders", "DELETE flows", "DELETE sources"]
    );
}

#[tokio::test]
async fn heartbeat_and_reregister_on_404() {
    let (mock, port) = start_mock().await;
    let node = NmosNode::new(cfg_with(Some(port)));
    node.sync(&test_state()).await.unwrap();
    mock.clear();
    node.inner.heartbeat_once().await;
    assert_eq!(mock.log(), ["HEARTBEAT"]);
    mock.forget.store(true, Ordering::SeqCst);
    node.inner.heartbeat_once().await;
    let log = mock.log();
    assert_eq!(log[1], "HEARTBEAT");
    assert_eq!(
        posts(&log),
        ["node", "device", "source", "flow", "sender", "receiver"]
    );
    assert!(node.is_registered());
}

#[tokio::test]
async fn shutdown_deletes_node() {
    let (mock, port) = start_mock().await;
    let node = NmosNode::new(cfg_with(Some(port)));
    node.sync(&test_state()).await.unwrap();
    mock.clear();
    node.shutdown().await;
    assert_eq!(mock.log(), ["DELETE nodes"]);
    assert!(!node.is_registered());
}

#[tokio::test]
async fn heartbeat_task_stops_on_shutdown_signal() {
    let (mock, port) = start_mock().await;
    let node = NmosNode::new(cfg_with(Some(port)));
    node.sync(&test_state()).await.unwrap();
    let (tx, rx) = watch::channel(false);
    let n2 = node.clone();
    let h = tokio::spawn(async move { n2.run_heartbeat(rx).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    tx.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(2), h)
        .await
        .unwrap()
        .unwrap();
    drop(mock);
}

#[tokio::test]
async fn works_without_registry() {
    let node = NmosNode::new(cfg_with(None));
    node.sync(&test_state()).await.unwrap();
    assert!(!node.is_registered());
    node.shutdown().await;
    assert!(node.subscriptions().await.is_err());
    let (st, v) = call(&node.api_router(), "GET", "/x-nmos/node/v1.3/self", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["id"], ids::node("test-seed").to_string());
}

#[tokio::test]
async fn node_api_lists_resources() {
    let node = NmosNode::new(cfg_with(None));
    node.sync(&test_state()).await.unwrap();
    let app = node.api_router();
    for (coll, n) in [
        ("devices", 1),
        ("sources", 1),
        ("flows", 1),
        ("senders", 1),
        ("receivers", 1),
    ] {
        let (st, v) = call(&app, "GET", &format!("/x-nmos/node/v1.3/{coll}/"), None).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(v.as_array().unwrap().len(), n, "{coll}");
        assert!(v[0]["version"].as_str().unwrap().contains(':'));
    }
    let (st, v) = call(
        &app,
        "GET",
        &format!("/x-nmos/node/v1.3/receivers/{}", rcv_id()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["format"], "urn:x-nmos:format:audio");
    let (st, _) = call(
        &app,
        "GET",
        &format!("/x-nmos/node/v1.3/senders/{}", rcv_id()),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn is05_stage_and_activate_receiver() {
    let (mock, port) = start_mock().await;
    let node = NmosNode::new(cfg_with(Some(port)));
    node.sync(&test_state()).await.unwrap();
    let app = node.api_router();
    let mut events = node.subscribe_activations();
    let base = format!("/x-nmos/connection/v1.1/single/receivers/{}", rcv_id());
    let remote = Uuid::from_u128(42);

    // Staging does not activate.
    let patch = json!({"sender_id": remote.to_string(), "master_enable": true, "transport_params": [{"mxl_domain_id": "d1", "mxl_flow_id": "f1"}]});
    let (st, v) = call(&app, "PATCH", &format!("{base}/staged"), Some(patch)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["sender_id"], remote.to_string());
    assert!(events.try_recv().is_err());
    let (_, active) = call(&app, "GET", &format!("{base}/active"), None).await;
    assert_eq!(active["master_enable"], false);
    assert_eq!(active["sender_id"], Value::Null);

    // Immediate activation.
    mock.clear();
    let (st, v) = call(
        &app,
        "PATCH",
        &format!("{base}/staged"),
        Some(json!({"activation": {"mode": "activate_immediate"}})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["activation"]["mode"], "activate_immediate");
    assert!(v["activation"]["activation_time"]
        .as_str()
        .unwrap()
        .contains(':'));
    let ev = events.try_recv().unwrap();
    assert_eq!(
        ev,
        Activation {
            input_key: "in-a".into(),
            sender_id: Some(remote),
            mxl_domain_id: Some("d1".into()),
            mxl_flow_id: Some("f1".into()),
            master_enable: true
        }
    );
    let (_, active) = call(&app, "GET", &format!("{base}/active"), None).await;
    assert_eq!(active["transport_params"][0]["mxl_flow_id"], "f1");
    assert_eq!(active["master_enable"], true);
    let (_, staged) = call(&app, "GET", &format!("{base}/staged"), None).await;
    assert_eq!(staged["activation"]["mode"], Value::Null);

    // IS-04 shows the subscription and the registry got the new version.
    let (_, r) = call(
        &app,
        "GET",
        &format!("/x-nmos/node/v1.3/receivers/{}", rcv_id()),
        None,
    )
    .await;
    assert_eq!(r["subscription"]["sender_id"], remote.to_string());
    assert_eq!(r["subscription"]["active"], true);
    assert_eq!(posts(&mock.log()), ["receiver"]);
}

#[tokio::test]
async fn is05_rejects_bad_requests() {
    let node = NmosNode::new(cfg_with(None));
    node.sync(&test_state()).await.unwrap();
    let app = node.api_router();
    let base = format!(
        "/x-nmos/connection/v1.1/single/receivers/{}/staged",
        rcv_id()
    );
    for bad in [
        json!({"sender_id": "nope"}),
        json!({"master_enable": "yes"}),
        json!({"bogus": 1}),
        json!({"activation": {"mode": "activate_scheduled_absolute"}}),
        json!({"transport_params": [{}, {}]}),
        json!({"transport_params": [{"x": 1}]}),
    ] {
        let (st, v) = call(&app, "PATCH", &base, Some(bad)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        assert_eq!(v["code"], 400);
    }
    let (st, _) = call(
        &app,
        "PATCH",
        &format!(
            "/x-nmos/connection/v1.1/single/receivers/{}/staged",
            Uuid::from_u128(7)
        ),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = call(
        &app,
        "GET",
        &format!(
            "/x-nmos/connection/v1.1/single/senders/{}/transportfile",
            snd_id()
        ),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn is05_sender_reports_mxl_params_and_master_enable() {
    let node = NmosNode::new(cfg_with(None));
    node.sync(&test_state()).await.unwrap();
    let app = node.api_router();
    let base = format!("/x-nmos/connection/v1.1/single/senders/{}", snd_id());
    let (_, active) = call(&app, "GET", &format!("{base}/active"), None).await;
    assert_eq!(
        active["transport_params"][0]["mxl_domain_id"],
        "domain-example"
    );
    assert_eq!(
        active["transport_params"][0]["mxl_flow_id"],
        ids::flow("test-seed", "out-a").to_string()
    );
    assert_eq!(active["master_enable"], true);
    let (st, _) = call(
        &app,
        "PATCH",
        &format!("{base}/staged"),
        Some(json!({"master_enable": false, "activation": {"mode": "activate_immediate"}})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, s) = call(
        &app,
        "GET",
        &format!("/x-nmos/node/v1.3/senders/{}", snd_id()),
        None,
    )
    .await;
    assert_eq!(s["subscription"]["active"], false);
    let (_, active) = call(&app, "GET", &format!("{base}/active"), None).await;
    assert_eq!(active["master_enable"], false);
    assert_eq!(
        active["transport_params"][0]["mxl_flow_id"],
        ids::flow("test-seed", "out-a").to_string()
    );
}

#[tokio::test]
async fn subscriptions_from_query_api() {
    let (mock, port) = start_mock().await;
    let remote = Uuid::from_u128(42);
    *lock(&mock.receivers) = vec![
        json!({"id": rcv_id().to_string(), "subscription": {"sender_id": remote.to_string(), "active": true}}),
        json!({"id": Uuid::from_u128(9).to_string(), "subscription": {"sender_id": remote.to_string(), "active": true}}),
    ];
    let node = NmosNode::new(cfg_with(Some(port)));
    node.sync(&test_state()).await.unwrap();
    let subs = node.subscriptions().await.unwrap();
    assert_eq!(subs.len(), 1);
    assert_eq!(
        subs["in-a"],
        SenderRef {
            id: remote,
            label: "Remote / Sender".into()
        }
    );
}

#[tokio::test]
async fn unreachable_registry_keeps_local_state() {
    // Port 1 on loopback: nothing listens.
    let node = NmosNode::new(cfg_with(Some(1)));
    assert!(node.sync(&test_state()).await.is_err());
    assert!(!node.is_registered());
    assert!(lock(&node.inner.store).items.contains_key(&rcv_id()));
}
