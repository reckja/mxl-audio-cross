use anyhow::{Context, Result};
use mxl_audio_cross::{
    api,
    config::Config,
    engine::Router,
    model::State,
    mxl::{self, MxlIo},
    mxl_config::MxlConfig,
    mxl_real::RealMxl,
    nmos::{NmosConfig, NmosNode},
};
use std::future::IntoFuture;
use std::net::SocketAddr;
use std::sync::{atomic::Ordering, Arc};
use std::time::Duration;

/// Exit codes of the platform contract: 75 port cannot be bound, 78 bad configuration, 143 SIGTERM.
const EXIT_PORT: i32 = 75;
const EXIT_CONFIG: i32 = 78;
const EXIT_SIGTERM: i32 = 143;

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("mxl-audio-cross {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let cfg = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("configuration error: {e:#}");
            std::process::exit(EXIT_CONFIG)
        }
    };
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(cfg.log_level.clone()))
        .init();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let code = rt.block_on(run(cfg)).unwrap_or_else(|e| {
        tracing::error!("{e:#}");
        1
    });
    std::process::exit(code);
}

async fn run(cfg: Config) -> Result<i32> {
    std::fs::create_dir_all(&cfg.state_dir)
        .with_context(|| format!("cannot create {}", cfg.state_dir.display()))?;
    let state_file = cfg.state_dir.join("state.json");
    let state = api::load_state(&state_file)
        .context("cannot read state.json")?
        .unwrap_or_else(State::default);
    let app = api::App::new(state.clone(), cfg.api_token.clone(), Some(state_file));
    let router = Router::new(&state);

    // NMOS: every input is a receiver, every output a sender; changes go to the registry at once (V3, V4).
    let ncfg = match NmosConfig::from_env() {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("NMOS configuration: {e:#}");
            return Ok(EXIT_CONFIG);
        }
    };
    let mcfg = match MxlConfig::from_env(&ncfg.seed) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("MXL configuration: {e:#}");
            return Ok(EXIT_CONFIG);
        }
    };
    // MXL_ENABLED=true: the real libmxl and the audio thread. Otherwise the mock, so the container starts without libmxl.
    let (mxl, engine): (
        Arc<dyn MxlIo>,
        Option<Arc<mxl_audio_cross::audio::EngineStats>>,
    ) = if mcfg.enabled {
        match RealMxl::new(mcfg) {
            Ok((m, stats)) => (m, Some(stats)),
            Err(e) => {
                tracing::error!("MXL start failed: {e:#}");
                return Ok(EXIT_CONFIG);
            }
        }
    } else {
        tracing::warn!("MXL_ENABLED is not true: no audio moves (mock)");
        (Arc::new(mxl::MockMxl::default()), None)
    };
    *app.engine.write().unwrap() = Some(mxl.clone());
    if let Err(e) = apply_mxl(&mxl, &state).await {
        tracing::error!("MXL apply failed: {e:#}");
    }
    let nmos_port = ncfg.port;
    let node_has_registry = ncfg.registry.is_some();
    let registry_label = ncfg.registry.as_ref().map(|(h, p)| format!("{h}:{p}"));
    let node = NmosNode::new(ncfg);
    if let Err(e) = node.sync(&state).await {
        tracing::warn!("NMOS registration failed, will retry: {e:#}");
    }
    app.nmos_registered
        .store(node.is_registered(), Ordering::Relaxed);
    // Every few seconds: ask the registry what is connected to our receivers and publish the status.
    {
        let (app, node) = (app.clone(), node.clone());
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let registered = node.is_registered();
                let subs = if registered {
                    node.subscriptions().await.ok()
                } else {
                    None
                };
                let mut s = app.state.read().unwrap().clone();
                let mut changed = false;
                if let Some(subs) = &subs {
                    for i in &mut s.inputs {
                        let (sender, st) = match subs.get(&i.key) {
                            Some(r) => (r.label.clone(), "active"),
                            None => (String::new(), "none"),
                        };
                        if i.nmos.sender != sender || i.nmos.state != st {
                            i.nmos.sender = sender;
                            i.nmos.state = st.into();
                            changed = true;
                        }
                        if i.follow_sender() {
                            changed = true;
                        }
                    }
                }
                *app.nmos_status.write().unwrap() = serde_json::json!({
                    "registered": registered,
                    "registry": registry_label,
                    "connections": subs.map(|m| m.into_iter().map(|(k, r)| serde_json::json!({"input": k, "sender_id": r.id.to_string(), "sender": r.label})).collect::<Vec<_>>()),
                });
                if changed {
                    let _ = app.commit(s);
                }
            }
        });
    }
    let (hb_tx, hb_rx) = tokio::sync::watch::channel(false);
    {
        let n = node.clone();
        tokio::spawn(async move { n.run_heartbeat(hb_rx).await });
    }
    {
        // An IS-05 activation connects an input receiver to an MXL flow.
        let (m, mut acts) = (mxl.clone(), node.subscribe_activations());
        tokio::spawn(async move {
            while let Ok(a) = acts.recv().await {
                // Opening a flow touches files: not on the async threads.
                let m = m.clone();
                let res = tokio::task::spawn_blocking(move || {
                    m.attach_input(
                        &a.input_key,
                        a.mxl_domain_id.as_deref(),
                        a.mxl_flow_id.as_deref(),
                    )
                })
                .await;
                match res {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => tracing::error!("MXL attach failed: {e:#}"),
                    Err(e) => tracing::error!("MXL attach task failed: {e}"),
                }
            }
        });
    }
    let nmos_listener =
        match tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], nmos_port))).await {
            Ok(l) => l,
            Err(e) => {
                tracing::error!("cannot bind NMOS port {nmos_port}: {e}");
                return Ok(EXIT_PORT);
            }
        };
    tokio::spawn(axum::serve(nmos_listener, node.api_router()).into_future());

    // Follow every accepted change: swap the routing table, then the MXL writers.
    let mut changes = app.changes.subscribe();
    let (r2, m2, n2, a2) = (router.clone(), mxl.clone(), node.clone(), app.clone());
    tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let s = changes.borrow_and_update().clone();
            r2.apply(&s);
            if let Err(e) = apply_mxl(&m2, &s).await {
                tracing::error!("MXL apply failed: {e:#}");
            }
            if let Err(e) = n2.sync(&s).await {
                tracing::warn!("NMOS sync failed: {e:#}");
            }
            a2.nmos_registered
                .store(n2.is_registered(), Ordering::Relaxed);
        }
    });

    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.web_port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("cannot bind port {}: {e}", cfg.web_port);
            return Ok(EXIT_PORT);
        }
    };
    // V7: ready once the outputs are served and, with a registry configured, the node is registered.
    {
        let (app, node, needs_registry) = (app.clone(), node.clone(), node_has_registry);
        let engine = engine.clone();
        tokio::spawn(async move {
            loop {
                let mxl_up = engine
                    .as_ref()
                    .is_none_or(|e| e.running.load(Ordering::Relaxed));
                app.ready.store(
                    mxl_up && (!needs_registry || node.is_registered()),
                    Ordering::Relaxed,
                );
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }
    tracing::info!("listening on port {}", cfg.web_port);
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(
        axum::serve(listener, api::router(app.clone()))
            .with_graceful_shutdown(async move {
                let _ = rx.await;
            })
            .into_future(),
    );

    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
    tracing::info!("shutting down");
    app.ready.store(false, Ordering::Relaxed);
    let _ = tx.send(());
    let _ = hb_tx.send(true);
    node.shutdown().await; // deregisters the node (V8)
    {
        // Stops the audio thread, releases the flows, removes the own domain with MXL_CLEANUP_ON_EXIT.
        let m = mxl.clone();
        let _ = tokio::task::spawn_blocking(move || m.shutdown()).await;
    }
    let _ = tokio::time::timeout(Duration::from_secs(cfg.shutdown_timeout_s), server).await;
    Ok(EXIT_SIGTERM)
}

/// Apply the routing state to MXL (opens and closes flows: off the async threads).
async fn apply_mxl(mxl: &Arc<dyn MxlIo>, state: &State) -> Result<()> {
    let (m, s) = (mxl.clone(), state.clone());
    tokio::task::spawn_blocking(move || m.apply_state(&s))
        .await
        .context("MXL apply task")?
}
