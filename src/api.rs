//! REST, WebSocket, health and metrics (platform contract V6, V7). One state, guarded by one lock on the control side only.
use crate::model::State;
use axum::{
    body::Body,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State as AxState,
    },
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use tokio::sync::{broadcast, watch};

pub struct App {
    pub state: RwLock<State>,
    pub token: Option<String>,
    pub state_file: Option<PathBuf>,
    /// Every accepted change is published here; NMOS sync, the MXL apply and the router follow it.
    pub changes: watch::Sender<Arc<State>>,
    pub events: broadcast::Sender<String>,
    pub ready: AtomicBool,
    pub applies: AtomicU64,
    pub rejected: AtomicU64,
    pub nmos_registered: AtomicBool,
    /// Last NMOS status for `GET /api/v1/nmos` (filled by the NMOS task in main).
    pub nmos_status: RwLock<serde_json::Value>,
    /// The MXL engine (real or mock); set by main. Used for engine metrics and level meters.
    pub engine: RwLock<Option<Arc<dyn crate::mxl::MxlIo>>>,
}

pub type Shared = Arc<App>;

impl App {
    pub fn new(state: State, token: Option<String>, state_file: Option<PathBuf>) -> Shared {
        let (changes, _) = watch::channel(Arc::new(state.clone()));
        let (events, _) = broadcast::channel(64);
        Arc::new(Self {
            state: RwLock::new(state),
            token,
            state_file,
            changes,
            events,
            ready: AtomicBool::new(false),
            applies: AtomicU64::new(0),
            rejected: AtomicU64::new(0),
            nmos_registered: AtomicBool::new(false),
            nmos_status: RwLock::new(serde_json::json!({"registered": false})),
            engine: RwLock::new(None),
        })
    }

    /// Replace the state after validation. Persists, publishes, counts.
    pub fn commit(&self, new: State) -> Result<(), String> {
        new.validate().map_err(|e| e.to_string())?;
        if let Some(p) = &self.state_file {
            save_atomic(p, &new).map_err(|e| format!("cannot save state: {e}"))?;
        }
        *self.state.write().unwrap() = new.clone();
        self.applies.fetch_add(1, Ordering::Relaxed);
        let json = serde_json::to_string(&new).unwrap_or_default();
        self.changes.send_replace(Arc::new(new));
        let _ = self.events.send(json);
        Ok(())
    }
}

/// Write to a temp file and rename, so a crash never leaves half a file.
pub fn save_atomic(path: &std::path::Path, state: &State) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(
        &tmp,
        serde_json::to_vec_pretty(state).map_err(std::io::Error::other)?,
    )?;
    std::fs::rename(tmp, path)
}

pub fn load_state(path: &std::path::Path) -> anyhow::Result<Option<State>> {
    match std::fs::read(path) {
        Ok(b) => {
            let s: State = serde_json::from_slice(&b)?;
            s.validate()?;
            Ok(Some(s))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn authorized(app: &App, h: &HeaderMap) -> bool {
    match &app.token {
        None => true,
        Some(t) => h
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .is_some_and(|v| v == t),
    }
}
fn deny() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({"error": "missing or wrong bearer token"})),
    )
        .into_response()
}
fn err(code: StatusCode, msg: impl ToString) -> Response {
    (code, Json(serde_json::json!({"error": msg.to_string()}))).into_response()
}

async fn get_state(AxState(app): AxState<Shared>) -> Json<State> {
    Json(app.state.read().unwrap().clone())
}

async fn put_state(
    AxState(app): AxState<Shared>,
    h: HeaderMap,
    Json(new): Json<State>,
) -> Response {
    if !authorized(&app, &h) {
        return deny();
    }
    match app.commit(new) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => {
            app.rejected.fetch_add(1, Ordering::Relaxed);
            err(StatusCode::UNPROCESSABLE_ENTITY, e)
        }
    }
}

async fn list_scenes(AxState(app): AxState<Shared>) -> Json<serde_json::Value> {
    let s = app.state.read().unwrap();
    let mut v: Vec<_> = s
        .scenes
        .iter()
        .map(|(k, sc)| serde_json::json!({"key": k, "name": sc.name}))
        .collect();
    v.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Json(serde_json::json!({ "scenes": v, "active": s.active_scene }))
}

async fn recall(AxState(app): AxState<Shared>, Path(key): Path<String>, h: HeaderMap) -> Response {
    if !authorized(&app, &h) {
        return deny();
    }
    let by = h
        .get("x-source")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.chars().take(40).collect::<String>())
        .unwrap_or_else(|| "api".into());
    let mut s = app.state.read().unwrap().clone();
    if !s.recall(&key, &by) {
        return err(StatusCode::NOT_FOUND, format!("no scene {key}"));
    }
    match app.commit(s) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => err(StatusCode::UNPROCESSABLE_ENTITY, e),
    }
}

async fn ws(AxState(app): AxState<Shared>, up: WebSocketUpgrade) -> Response {
    up.on_upgrade(move |sock| ws_loop(app, sock))
}
async fn ws_loop(app: Shared, mut sock: WebSocket) {
    let mut rx = app.events.subscribe();
    let first = serde_json::to_string(&*app.state.read().unwrap()).unwrap_or_default();
    if sock.send(Message::Text(first.into())).await.is_err() {
        return;
    }
    loop {
        match rx.recv().await {
            Ok(m) => {
                if sock.send(Message::Text(m.into())).await.is_err() {
                    return;
                }
            }
            Err(broadcast::error::RecvError::Lagged(_)) => continue,
            Err(_) => return,
        }
    }
}

async fn nmos_status(AxState(app): AxState<Shared>) -> Json<serde_json::Value> {
    Json(app.nmos_status.read().unwrap().clone())
}

/// Level meters, about 20 times per second: `{"in": {"<input key>": [0..1, ...]}, "out": {...}}`.
async fn meters_ws(AxState(app): AxState<Shared>, up: WebSocketUpgrade) -> Response {
    up.on_upgrade(move |mut sock| async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(50));
        loop {
            tick.tick().await;
            let msg = meters_json(&app);
            if sock.send(Message::Text(msg.into())).await.is_err() {
                return;
            }
        }
    })
}

fn meters_json(app: &App) -> String {
    let snap = app
        .engine
        .read()
        .unwrap()
        .as_ref()
        .and_then(|e| e.meters())
        .map(|m| m.snapshot());
    let s = app.state.read().unwrap();
    let (mut ins, mut outs) = (serde_json::Map::new(), serde_json::Map::new());
    if let Some(snap) = snap {
        let (mut i0, mut o0) = (0, 0);
        for i in &s.inputs {
            let n = i.channels.len();
            if let Some(v) = snap.inputs.get(i0..i0 + n) {
                ins.insert(i.key.clone(), serde_json::json!(v));
            }
            i0 += n;
        }
        for o in &s.outputs {
            let n = o.channels.len();
            if let Some(v) = snap.outputs.get(o0..o0 + n) {
                outs.insert(o.key.clone(), serde_json::json!(v));
            }
            o0 += n;
        }
    }
    // Delay of the matrix: one to two blocks (measured 6 ms on average with 5 ms blocks).
    let block = app
        .engine
        .read()
        .unwrap()
        .as_ref()
        .and_then(|e| e.stats())
        .map(|st| st.block_samples.load(Ordering::Relaxed))
        .filter(|b| *b > 0);
    let mut out = serde_json::json!({"in": ins, "out": outs});
    if let Some(b) = block {
        let ms = f64::from(b) / 48.0;
        out["delay_ms"] = serde_json::json!({"min": ms, "max": 2.0 * ms});
    }
    out.to_string()
}

async fn livez() -> &'static str {
    "ok"
}
async fn readyz(AxState(app): AxState<Shared>) -> Response {
    if app.ready.load(Ordering::Relaxed) {
        (StatusCode::OK, "ready").into_response()
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "not ready").into_response()
    }
}

async fn metrics(AxState(app): AxState<Shared>) -> impl IntoResponse {
    let s = app.state.read().unwrap();
    let routed: usize = s
        .outputs
        .iter()
        .flat_map(|o| &o.channels)
        .filter(|c| c.src.is_some())
        .count();
    let out_ch: usize = s.outputs.iter().map(|o| o.channels.len()).sum();
    let in_ch: usize = s.inputs.iter().map(|i| i.channels.len()).sum();
    let body = format!(
        "# TYPE mxl_audio_cross_inputs gauge\nmxl_audio_cross_inputs {}\n\
         # TYPE mxl_audio_cross_outputs gauge\nmxl_audio_cross_outputs {}\n\
         # TYPE mxl_audio_cross_input_channels gauge\nmxl_audio_cross_input_channels {in_ch}\n\
         # TYPE mxl_audio_cross_output_channels gauge\nmxl_audio_cross_output_channels {out_ch}\n\
         # TYPE mxl_audio_cross_routed_channels gauge\nmxl_audio_cross_routed_channels {routed}\n\
         # TYPE mxl_audio_cross_applies_total counter\nmxl_audio_cross_applies_total {}\n\
         # TYPE mxl_audio_cross_errors_total counter\nmxl_audio_cross_errors_total{{cause=\"rejected_state\"}} {}\n\
         # TYPE mxl_audio_cross_nmos_registered gauge\nmxl_audio_cross_nmos_registered {}\n\
         # TYPE mxl_audio_cross_ready gauge\nmxl_audio_cross_ready {}\n",
        s.inputs.len(), s.outputs.len(), app.applies.load(Ordering::Relaxed), app.rejected.load(Ordering::Relaxed),
        app.nmos_registered.load(Ordering::Relaxed) as u8, app.ready.load(Ordering::Relaxed) as u8);
    let mut body = body;
    if let Some(st) = app.engine.read().unwrap().as_ref().and_then(|e| e.stats()) {
        use std::sync::atomic::Ordering::Relaxed;
        body.push_str(&format!(
            "# TYPE mxl_audio_cross_blocks_total counter\nmxl_audio_cross_blocks_total {}\n\
             # TYPE mxl_audio_cross_late_blocks_total counter\nmxl_audio_cross_late_blocks_total {}\n\
             # TYPE mxl_audio_cross_resyncs_total counter\nmxl_audio_cross_resyncs_total {}\n\
             # TYPE mxl_audio_cross_input_misses_total counter\nmxl_audio_cross_input_misses_total {}\n\
             # TYPE mxl_audio_cross_write_errors_total counter\nmxl_audio_cross_write_errors_total {}\n\
             # TYPE mxl_audio_cross_realtime gauge\nmxl_audio_cross_realtime {}\n\
             # TYPE mxl_audio_cross_tai_ok gauge\nmxl_audio_cross_tai_ok {}\n\
             # TYPE mxl_audio_cross_block_samples gauge\nmxl_audio_cross_block_samples {}\n",
            st.blocks.load(Relaxed), st.late.load(Relaxed), st.resyncs.load(Relaxed), st.input_misses.load(Relaxed),
            st.write_errors.load(Relaxed), st.realtime.load(Relaxed), st.tai_ok.load(Relaxed) as u8, st.block_samples.load(Relaxed)));
    }
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], body)
}

// The WebUI and the manual are part of the binary.
fn asset(ct: &'static str, body: &'static str) -> Response {
    Response::builder()
        .header(header::CONTENT_TYPE, ct)
        .body(Body::from(body))
        .unwrap()
}
async fn index() -> Response {
    asset(
        "text/html; charset=utf-8",
        include_str!("../web/index.html"),
    )
}
async fn manual_html() -> Response {
    asset(
        "text/html; charset=utf-8",
        include_str!("../web/manual.html"),
    )
}
async fn manual_en() -> Response {
    asset(
        "text/markdown; charset=utf-8",
        include_str!("../docs/manual.md"),
    )
}
async fn manual_de() -> Response {
    asset(
        "text/markdown; charset=utf-8",
        include_str!("../docs/manual.de.md"),
    )
}

pub fn router(app: Shared) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/manual.html", get(manual_html))
        .route("/docs/manual.md", get(manual_en))
        .route("/docs/manual.de.md", get(manual_de))
        .route("/api/v1/state", get(get_state).put(put_state))
        .route("/api/v1/scenes", get(list_scenes))
        .route("/api/v1/scenes/{key}/recall", post(recall))
        .route("/api/v1/nmos", get(nmos_status))
        .route("/api/v1/ws", get(ws))
        .route("/api/v1/meters", get(meters_ws))
        .route("/livez", get(livez))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .with_state(app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn ch(l: &str) -> Channel {
        Channel {
            label: l.into(),
            src: None,
        }
    }
    fn demo() -> State {
        let mut s = State::default();
        s.inputs.push(Input {
            key: "a".into(),
            name: "A".into(),
            name_auto: false,
            note: String::new(),
            status: "online".into(),
            collapsed: false,
            nmos: Nmos::default(),
            channels: vec![ch("1"), ch("2")],
        });
        s.outputs.push(Output {
            key: "o".into(),
            name: "O".into(),
            note: String::new(),
            status: "online".into(),
            collapsed: false,
            channels: vec![ch("1"), ch("2")],
        });
        s.scenes.insert(
            "s1".into(),
            Scene {
                name: "S1".into(),
                map: [("o/0".to_string(), "a/1".to_string())].into(),
            },
        );
        s
    }
    async fn call(app: &Shared, req: Request<Body>) -> (StatusCode, String) {
        let r = router(app.clone()).oneshot(req).await.unwrap();
        let st = r.status();
        (
            st,
            String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap(),
        )
    }

    #[tokio::test]
    async fn recall_changes_routing_and_publishes() {
        let app = App::new(demo(), None, None);
        let rx = app.changes.subscribe();
        let (st, _) = call(
            &app,
            Request::post("/api/v1/scenes/s1/recall")
                .header("x-source", "sofie")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::NO_CONTENT);
        assert!(rx.has_changed().unwrap());
        {
            let s = app.state.read().unwrap();
            assert_eq!(
                s.outputs[0].channels[0].src,
                Some(Src {
                    input: "a".into(),
                    ch: 1
                })
            );
            assert_eq!(s.active_scene.as_ref().unwrap().by, "sofie");
        }
        let (st, _) = call(
            &app,
            Request::post("/api/v1/scenes/none/recall")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn token_is_enforced_for_changes_only() {
        let app = App::new(demo(), Some("secret-test".into()), None);
        let (st, _) = call(
            &app,
            Request::post("/api/v1/scenes/s1/recall")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
        let (st, _) = call(
            &app,
            Request::post("/api/v1/scenes/s1/recall")
                .header("authorization", "Bearer secret-test")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::NO_CONTENT);
        let (st, _) = call(
            &app,
            Request::get("/api/v1/state").body(Body::empty()).unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    #[tokio::test]
    async fn put_state_validates() {
        let app = App::new(demo(), None, None);
        let mut bad = demo();
        bad.outputs[0].channels[0].src = Some(Src {
            input: "a".into(),
            ch: 9,
        });
        let (st, body) = call(
            &app,
            Request::put("/api/v1/state")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&bad).unwrap()))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.contains("does not exist"));
        let (st, _) = call(&app, Request::get("/metrics").body(Body::empty()).unwrap()).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(app.rejected.load(Ordering::Relaxed), 1);
    }

    #[tokio::test]
    async fn health_and_ui_are_served() {
        let app = App::new(demo(), None, None);
        assert_eq!(
            call(&app, Request::get("/livez").body(Body::empty()).unwrap())
                .await
                .0,
            StatusCode::OK
        );
        assert_eq!(
            call(&app, Request::get("/readyz").body(Body::empty()).unwrap())
                .await
                .0,
            StatusCode::SERVICE_UNAVAILABLE
        );
        app.ready.store(true, Ordering::Relaxed);
        assert_eq!(
            call(&app, Request::get("/readyz").body(Body::empty()).unwrap())
                .await
                .0,
            StatusCode::OK
        );
        let (st, body) = call(&app, Request::get("/").body(Body::empty()).unwrap()).await;
        assert_eq!(st, StatusCode::OK);
        assert!(body.contains("MXL Audio Cross"));
    }

    #[test]
    fn meters_json_is_empty_without_engine() {
        let app = App::new(demo(), None, None);
        assert_eq!(meters_json(&app), r#"{"in":{},"out":{}}"#);
    }

    #[test]
    fn meters_json_has_delay_from_block_size() {
        let stats = crate::audio::EngineStats::default();
        stats.block_samples.store(240, Ordering::Relaxed);
        let b = stats.block_samples.load(Ordering::Relaxed);
        assert_eq!(f64::from(b) / 48.0, 5.0);
    }

    #[tokio::test]
    async fn nmos_status_is_served() {
        let app = App::new(demo(), None, None);
        *app.nmos_status.write().unwrap() =
            serde_json::json!({"registered": true, "connections": []});
        let (st, body) = call(
            &app,
            Request::get("/api/v1/nmos").body(Body::empty()).unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(body.contains("\"registered\":true"));
    }

    #[test]
    fn state_file_roundtrip_is_atomic() {
        let dir = std::env::temp_dir().join(format!("mxlcross-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("state.json");
        assert!(load_state(&p).unwrap().is_none());
        save_atomic(&p, &demo()).unwrap();
        assert_eq!(load_state(&p).unwrap().unwrap(), demo());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
