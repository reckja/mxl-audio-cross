//! IS-04 Node API and IS-05 Connection API (single endpoints).
use super::resources::{Kind, API_VERSION, CONNECTION_VERSION, TRANSPORT_MXL};
use super::{ids, lock, Activation, Conn, Leg, Shared};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, MethodRouter};
use axum::{Json, Router};
use serde_json::{json, Value};
use std::sync::Arc;
use uuid::Uuid;

type Ctx = State<Arc<Shared>>;

fn err(code: u16, msg: &str) -> Response {
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (
        status,
        Json(json!({"code": code, "error": msg, "debug": null})),
    )
        .into_response()
}

fn ok(v: Value) -> Response {
    (StatusCode::OK, Json(v)).into_response()
}

/// Register a path with and without trailing slash.
fn both(r: Router<Arc<Shared>>, path: &str, h: MethodRouter<Arc<Shared>>) -> Router<Arc<Shared>> {
    r.route(path, h.clone()).route(&format!("{path}/"), h)
}

pub(crate) fn router(shared: Arc<Shared>) -> Router {
    let node = format!("/x-nmos/node/{API_VERSION}");
    let conn = format!("/x-nmos/connection/{CONNECTION_VERSION}");
    let mut r = Router::new();
    r = both(
        r,
        "/x-nmos",
        get(|| async { ok(json!(["node/", "connection/"])) }),
    );
    r = both(
        r,
        "/x-nmos/node",
        get(|| async { ok(json!([format!("{API_VERSION}/")])) }),
    );
    r = both(
        r,
        &node,
        get(|| async {
            ok(json!([
                "self/",
                "sources/",
                "flows/",
                "devices/",
                "senders/",
                "receivers/"
            ]))
        }),
    );
    r = both(r, &format!("{node}/self"), get(node_self));
    r = both(r, &format!("{node}/{{coll}}"), get(node_list));
    r = both(r, &format!("{node}/{{coll}}/{{id}}"), get(node_get));
    r = both(
        r,
        "/x-nmos/connection",
        get(|| async { ok(json!([format!("{CONNECTION_VERSION}/")])) }),
    );
    // TODO_ IS-05 bulk endpoints are not implemented, so only `single/` is listed.
    r = both(r, &conn, get(|| async { ok(json!(["single/"])) }));
    r = both(
        r,
        &format!("{conn}/single"),
        get(|| async { ok(json!(["senders/", "receivers/"])) }),
    );
    r = both(r, &format!("{conn}/single/{{kind}}"), get(conn_list));
    r = both(
        r,
        &format!("{conn}/single/{{kind}}/{{id}}"),
        get(conn_index),
    );
    r = both(
        r,
        &format!("{conn}/single/{{kind}}/{{id}}/constraints"),
        get(conn_constraints),
    );
    r = both(
        r,
        &format!("{conn}/single/{{kind}}/{{id}}/staged"),
        get(conn_staged).patch(conn_patch),
    );
    r = both(
        r,
        &format!("{conn}/single/{{kind}}/{{id}}/active"),
        get(conn_active),
    );
    r = both(
        r,
        &format!("{conn}/single/{{kind}}/{{id}}/transporttype"),
        get(|| async { ok(json!(TRANSPORT_MXL)) }),
    );
    // Senders only. MXL has no transport file, so the answer is 404 (IS-05).
    r = both(
        r,
        &format!("{conn}/single/{{kind}}/{{id}}/transportfile"),
        get(|| async { err(404, "no transport file for this transport") }),
    );
    r.with_state(shared)
}

fn kind_of_coll(c: &str) -> Option<Kind> {
    Some(match c {
        "devices" => Kind::Device,
        "sources" => Kind::Source,
        "flows" => Kind::Flow,
        "senders" => Kind::Sender,
        "receivers" => Kind::Receiver,
        _ => return None,
    })
}

async fn node_self(State(s): Ctx) -> Response {
    let store = lock(&s.store);
    match store.items.get(&s.node_id()) {
        Some(it) => ok(it.body.clone()),
        None => err(404, "no node"),
    }
}

async fn node_list(State(s): Ctx, Path(coll): Path<String>) -> Response {
    let Some(kind) = kind_of_coll(&coll) else {
        return err(404, "unknown collection");
    };
    let store = lock(&s.store);
    ok(Value::Array(
        store
            .items
            .values()
            .filter(|i| i.kind == kind)
            .map(|i| i.body.clone())
            .collect(),
    ))
}

async fn node_get(State(s): Ctx, Path((coll, id)): Path<(String, Uuid)>) -> Response {
    let Some(kind) = kind_of_coll(&coll) else {
        return err(404, "unknown collection");
    };
    let store = lock(&s.store);
    match store.items.get(&id) {
        Some(it) if it.kind == kind => ok(it.body.clone()),
        _ => err(404, "not found"),
    }
}

fn conn_kind(k: &str) -> Option<Kind> {
    match k {
        "senders" => Some(Kind::Sender),
        "receivers" => Some(Kind::Receiver),
        _ => None,
    }
}

async fn conn_list(State(s): Ctx, Path(kind): Path<String>) -> Response {
    let Some(kind) = conn_kind(&kind) else {
        return err(404, "unknown collection");
    };
    let store = lock(&s.store);
    ok(Value::Array(
        store
            .items
            .iter()
            .filter(|(_, i)| i.kind == kind)
            .map(|(id, _)| json!(format!("{id}/")))
            .collect(),
    ))
}

/// Finds the resource. Returns its kind-specific key.
fn find(store: &super::Store, kind: &str, id: Uuid) -> Option<(Kind, String)> {
    let k = conn_kind(kind)?;
    store
        .items
        .get(&id)
        .filter(|i| i.kind == k)
        .map(|i| (k, i.key.clone()))
}

async fn conn_index(State(s): Ctx, Path((kind, id)): Path<(String, Uuid)>) -> Response {
    let store = lock(&s.store);
    match find(&store, &kind, id) {
        Some((Kind::Sender, _)) => ok(json!([
            "constraints/",
            "staged/",
            "active/",
            "transportfile/",
            "transporttype/"
        ])),
        Some(_) => ok(json!([
            "constraints/",
            "staged/",
            "active/",
            "transporttype/"
        ])),
        None => err(404, "not found"),
    }
}

async fn conn_constraints(State(s): Ctx, Path((kind, id)): Path<(String, Uuid)>) -> Response {
    let store = lock(&s.store);
    if find(&store, &kind, id).is_none() {
        return err(404, "not found");
    }
    // TODO_ constraint schema of the MXL transport parameters (BCP-007-03). Nothing is constrained for now.
    ok(json!([{"mxl_domain_id": {}, "mxl_flow_id": {}}]))
}

fn leg_json(is_receiver: bool, leg: &Leg, s: &Shared, flow_id: Option<Uuid>) -> Value {
    let activation =
        json!({"mode": leg.mode, "requested_time": null, "activation_time": leg.activation_time});
    if is_receiver {
        json!({
            "sender_id": leg.peer,
            "master_enable": leg.master_enable,
            "activation": activation,
            "transport_file": {"data": null, "type": null},
            "transport_params": [{"mxl_domain_id": leg.domain, "mxl_flow_id": leg.flow}]
        })
    } else {
        // Senders report their own domain and flow. Both are read-only.
        json!({
            "receiver_id": leg.peer,
            "master_enable": leg.master_enable,
            "activation": activation,
            "transport_params": [{"mxl_domain_id": s.cfg.mxl_domain_id, "mxl_flow_id": flow_id.map(|f| f.to_string())}]
        })
    }
}

fn conn_of<'a>(store: &'a super::Store, kind: Kind, id: &Uuid) -> Option<&'a Conn> {
    if kind == Kind::Sender {
        store.senders.get(id)
    } else {
        store.receivers.get(id)
    }
}

async fn conn_staged(State(s): Ctx, Path((kind, id)): Path<(String, Uuid)>) -> Response {
    conn_leg(&s, &kind, id, false)
}

async fn conn_active(State(s): Ctx, Path((kind, id)): Path<(String, Uuid)>) -> Response {
    conn_leg(&s, &kind, id, true)
}

fn conn_leg(s: &Shared, kind: &str, id: Uuid, active: bool) -> Response {
    let store = lock(&s.store);
    let Some((k, key)) = find(&store, kind, id) else {
        return err(404, "not found");
    };
    let Some(c) = conn_of(&store, k, &id) else {
        return err(404, "not found");
    };
    let leg = if active { &c.active } else { &c.staged };
    ok(leg_json(
        k == Kind::Receiver,
        leg,
        s,
        Some(ids::flow(&s.cfg.seed, &key)),
    ))
}

fn peer(v: &Value, name: &str) -> Result<Option<Uuid>, String> {
    match v {
        Value::Null => Ok(None),
        Value::String(t) => Uuid::parse_str(t)
            .map(Some)
            .map_err(|_| format!("{name} is not a uuid")),
        _ => Err(format!("{name} must be a string or null")),
    }
}

fn opt_string(v: &Value, name: &str) -> Result<Option<String>, String> {
    match v {
        Value::Null => Ok(None),
        Value::String(t) => Ok(Some(t.clone())),
        _ => Err(format!("{name} must be a string or null")),
    }
}

/// Applies a PATCH body to a staged leg. Returns the requested activation mode.
fn apply_patch(leg: &mut Leg, body: &Value, is_receiver: bool) -> Result<Option<String>, String> {
    let obj = body.as_object().ok_or("body must be an object")?;
    let peer_key = if is_receiver {
        "sender_id"
    } else {
        "receiver_id"
    };
    let mut mode = None;
    for (k, v) in obj {
        match k.as_str() {
            x if x == peer_key => leg.peer = peer(v, peer_key)?,
            "master_enable" => {
                leg.master_enable = v.as_bool().ok_or("master_enable must be a boolean")?
            }
            "transport_params" => {
                let legs = v.as_array().ok_or("transport_params must be an array")?;
                if legs.len() != 1 {
                    return Err("transport_params must have exactly one leg".into());
                }
                let p = legs[0]
                    .as_object()
                    .ok_or("a transport_params leg must be an object")?;
                for (pk, pv) in p {
                    match pk.as_str() {
                        // On a sender both are read-only and ignored.
                        "mxl_domain_id" => {
                            let d = opt_string(pv, pk)?;
                            if is_receiver {
                                leg.domain = d;
                            }
                        }
                        "mxl_flow_id" => {
                            let f = opt_string(pv, pk)?;
                            if is_receiver {
                                leg.flow = f;
                            }
                        }
                        other => return Err(format!("unknown transport parameter {other}")),
                    }
                }
            }
            "activation" => {
                let a = v.as_object().ok_or("activation must be an object")?;
                match a.get("mode") {
                    None | Some(Value::Null) => {}
                    Some(Value::String(m)) if m == "activate_immediate" => mode = Some(m.clone()),
                    // TODO_ scheduled activations (activate_scheduled_absolute / relative).
                    Some(_) => return Err("only activate_immediate is supported".into()),
                }
                if !matches!(a.get("requested_time"), None | Some(Value::Null)) {
                    return Err("requested_time is not supported".into());
                }
            }
            "transport_file" if is_receiver => {
                // MXL has no transport file. Only nulls are accepted.
                let empty = v
                    .as_object()
                    .is_some_and(|f| f.values().all(Value::is_null));
                if !empty {
                    return Err("this transport has no transport file".into());
                }
            }
            other => return Err(format!("unknown property {other}")),
        }
    }
    Ok(mode)
}

async fn conn_patch(
    State(s): Ctx,
    Path((kind, id)): Path<(String, Uuid)>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Response {
    let Ok(Json(body)) = body else {
        return err(400, "invalid JSON");
    };
    let (resp, event) = {
        let mut store = lock(&s.store);
        let Some((k, key)) = find(&store, &kind, id) else {
            return err(404, "not found");
        };
        let is_receiver = k == Kind::Receiver;
        let Some(mut staged) = conn_of(&store, k, &id).map(|c| c.staged.clone()) else {
            return err(404, "not found");
        };
        let mode = match apply_patch(&mut staged, &body, is_receiver) {
            Ok(m) => m,
            Err(e) => return err(400, &e),
        };
        let activated = mode.is_some();
        let mut event = None;
        let mut shown = staged.clone();
        let mut stored_staged = staged.clone();
        if let Some(m) = mode {
            let now = store.next_version();
            shown.mode = Some(m.clone());
            shown.activation_time = Some(now.clone());
            let mut active = staged;
            active.mode = Some(m);
            active.activation_time = Some(now);
            stored_staged.mode = None;
            stored_staged.activation_time = None;
            if is_receiver {
                event = Some(Activation {
                    input_key: key.clone(),
                    sender_id: active.peer,
                    mxl_domain_id: active.domain.clone(),
                    mxl_flow_id: active.flow.clone(),
                    master_enable: active.master_enable,
                });
            }
            let map = if is_receiver {
                &mut store.receivers
            } else {
                &mut store.senders
            };
            if let Some(c) = map.get_mut(&id) {
                c.active = active;
            }
        }
        let map = if is_receiver {
            &mut store.receivers
        } else {
            &mut store.senders
        };
        if let Some(c) = map.get_mut(&id) {
            c.staged = stored_staged;
        }
        let resp = leg_json(is_receiver, &shown, &s, Some(ids::flow(&s.cfg.seed, &key)));
        if activated {
            store.rebuild(&s.cfg);
        }
        (resp, event)
    };
    if let Some(e) = event {
        // No subscriber is fine.
        let _ = s.tx.send(e);
    }
    if let Err(e) = s.push_changed().await {
        tracing::warn!("nmos push after activation failed: {e:#}");
    }
    ok(resp)
}
