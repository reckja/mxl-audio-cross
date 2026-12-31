//! NMOS node of the function container: IS-04 registration and Node API, IS-05 Connection API.
//!
//! Inputs of the cross are NMOS receivers, outputs are NMOS senders (with one source and one flow each).
//! All ids come from `ids` (UUIDv5 of `NMOS_SEED` and the model key), so they survive restarts and renames.
//!
//! TODO_ IS-04 / IS-05 WebSocket (Query subscriptions, IS-07) on `NMOS_PORT + 1` is not implemented.
//! TODO_ IS-05 bulk endpoints, scheduled activations, DNS-SD, HTTPS and IS-09/BCP-003 are not implemented.
mod api;
mod config;
pub mod ids;
mod registry;
pub mod resources;

pub use config::NmosConfig;

use crate::model::State;
use anyhow::{Context, Result};
use registry::{Heartbeat, RegistryClient};
use resources::{Kind, ReceiverSub, SenderSub};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

const HEARTBEAT_EVERY: Duration = Duration::from_secs(5);

/// An IS-05 activation of a receiver (input). Sent to subscribers of `NmosNode::subscribe_activations`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activation {
    pub input_key: String,
    pub sender_id: Option<Uuid>,
    pub mxl_domain_id: Option<String>,
    pub mxl_flow_id: Option<String>,
    pub master_enable: bool,
}

/// The sender a receiver is connected to, as the registry reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SenderRef {
    pub id: Uuid,
    pub label: String,
}

/// One side (staged or active) of an IS-05 connection.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Leg {
    pub master_enable: bool,
    /// Receivers: `sender_id`. Senders: `receiver_id`.
    pub peer: Option<Uuid>,
    pub domain: Option<String>,
    pub flow: Option<String>,
    pub mode: Option<String>,
    pub activation_time: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Conn {
    pub staged: Leg,
    pub active: Leg,
}

pub(crate) struct Item {
    pub kind: Kind,
    pub key: String,
    hash: u64,
    /// Resource including `version`.
    pub body: Value,
}

pub(crate) struct Store {
    pub state: State,
    pub items: BTreeMap<Uuid, Item>,
    pub senders: BTreeMap<Uuid, Conn>,
    pub receivers: BTreeMap<Uuid, Conn>,
    last_version: (u64, u32),
}

impl Store {
    fn new() -> Self {
        Self {
            state: State::default(),
            items: BTreeMap::new(),
            senders: BTreeMap::new(),
            receivers: BTreeMap::new(),
            last_version: (0, 0),
        }
    }

    /// A new, strictly increasing "sec:nanosec" timestamp.
    pub fn next_version(&mut self) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let mut v = (now.as_secs(), now.subsec_nanos());
        if v <= self.last_version {
            v = (self.last_version.0, self.last_version.1 + 1);
            if v.1 >= 1_000_000_000 {
                v = (v.0 + 1, 0);
            }
        }
        self.last_version = v;
        format!("{}:{}", v.0, v.1)
    }

    /// Rebuild all resources from `state`. Only resources with changed content get a new version.
    pub fn rebuild(&mut self, cfg: &NmosConfig) {
        let seed = cfg.seed.as_str();
        let sender_ids: Vec<Uuid> = self
            .state
            .outputs
            .iter()
            .map(|o| ids::sender(seed, &o.key))
            .collect();
        let receiver_ids: Vec<Uuid> = self
            .state
            .inputs
            .iter()
            .map(|i| ids::receiver(seed, &i.key))
            .collect();
        self.senders.retain(|id, _| sender_ids.contains(id));
        self.receivers.retain(|id, _| receiver_ids.contains(id));
        for id in sender_ids {
            self.senders.entry(id).or_insert_with(|| {
                let leg = Leg {
                    master_enable: true,
                    ..Leg::default()
                };
                Conn {
                    staged: leg.clone(),
                    active: leg,
                }
            });
        }
        for id in receiver_ids {
            self.receivers.entry(id).or_default();
        }
        let subs_s: BTreeMap<Uuid, SenderSub> = self
            .senders
            .iter()
            .map(|(k, c)| {
                (
                    *k,
                    SenderSub {
                        receiver_id: c.active.peer,
                        active: c.active.master_enable,
                    },
                )
            })
            .collect();
        let subs_r: BTreeMap<Uuid, ReceiverSub> = self
            .receivers
            .iter()
            .map(|(k, c)| {
                (
                    *k,
                    ReceiverSub {
                        sender_id: c.active.peer,
                        active: c.active.master_enable,
                    },
                )
            })
            .collect();
        let specs = resources::build(cfg, &self.state, &subs_s, &subs_r);
        let mut items = BTreeMap::new();
        for sp in specs {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            sp.body.to_string().hash(&mut h);
            let hash = h.finish();
            let item = match self.items.remove(&sp.id) {
                Some(old) if old.hash == hash => old,
                _ => {
                    let mut body = sp.body;
                    body["version"] = Value::String(self.next_version());
                    Item {
                        kind: sp.kind,
                        key: sp.key,
                        hash,
                        body,
                    }
                }
            };
            items.insert(sp.id, item);
        }
        self.items = items;
    }
}

pub(crate) struct Shared {
    pub cfg: NmosConfig,
    pub store: Mutex<Store>,
    reg: Option<RegistryClient>,
    /// What the registry has: id -> (kind, version).
    registered: Mutex<BTreeMap<Uuid, (Kind, String)>>,
    push_lock: tokio::sync::Mutex<()>,
    is_registered: AtomicBool,
    pub tx: broadcast::Sender<Activation>,
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    pub fn node_id(&self) -> Uuid {
        ids::node(&self.cfg.seed)
    }

    /// Push resources that differ from what the registry has. Without a registry this does nothing.
    pub async fn push_changed(&self) -> Result<()> {
        let Some(reg) = &self.reg else { return Ok(()) };
        let _guard = self.push_lock.lock().await;
        let (mut posts, mut dels) = {
            let store = lock(&self.store);
            let registered = lock(&self.registered);
            let posts: Vec<(Uuid, Kind, Value)> = store
                .items
                .iter()
                .filter(|(id, it)| {
                    registered.get(id).map(|(_, v)| v.as_str()) != it.body["version"].as_str()
                })
                .map(|(id, it)| (*id, it.kind, it.body.clone()))
                .collect();
            let dels: Vec<(Uuid, Kind)> = registered
                .iter()
                .filter(|(id, _)| !store.items.contains_key(id))
                .map(|(id, (k, _))| (*id, *k))
                .collect();
            (posts, dels)
        };
        posts.sort_by_key(|p| p.1);
        dels.sort_by_key(|d| std::cmp::Reverse(d.1));
        let res: Result<()> = async {
            for (id, kind) in dels {
                reg.delete_resource(kind, id).await?;
                lock(&self.registered).remove(&id);
            }
            for (id, kind, body) in posts {
                reg.post_resource(kind, &body).await?;
                let version = body["version"].as_str().unwrap_or_default().to_string();
                lock(&self.registered).insert(id, (kind, version));
            }
            Ok(())
        }
        .await;
        self.is_registered.store(res.is_ok(), Ordering::SeqCst);
        res
    }

    /// One heartbeat step: register if needed, send the heartbeat, re-register on 404.
    pub async fn heartbeat_once(&self) {
        let Some(reg) = &self.reg else { return };
        if !self.is_registered.load(Ordering::SeqCst) {
            if let Err(e) = self.push_changed().await {
                tracing::warn!("nmos registration failed: {e:#}");
            }
            return;
        }
        match reg.heartbeat(self.node_id()).await {
            Ok(Heartbeat::Ok) => {
                if let Err(e) = self.push_changed().await {
                    tracing::warn!("nmos update failed: {e:#}");
                }
            }
            Ok(Heartbeat::Unknown) => {
                tracing::info!("registry forgot the node, registering again");
                lock(&self.registered).clear();
                self.is_registered.store(false, Ordering::SeqCst);
                if let Err(e) = self.push_changed().await {
                    tracing::warn!("nmos registration failed: {e:#}");
                }
            }
            Err(e) => {
                tracing::warn!("nmos heartbeat failed: {e:#}");
                self.is_registered.store(false, Ordering::SeqCst);
            }
        }
    }
}

#[derive(Clone)]
pub struct NmosNode {
    inner: Arc<Shared>,
}

impl NmosNode {
    pub fn new(cfg: NmosConfig) -> Self {
        let reg = cfg.registry.as_ref().and_then(|(h, p)| {
            let q = cfg.query.as_ref().map(|(h, p)| (h.as_str(), *p));
            RegistryClient::new((h.as_str(), *p), q)
                .map_err(|e| tracing::error!("nmos registry client: {e:#}"))
                .ok()
        });
        let mut store = Store::new();
        store.rebuild(&cfg);
        let (tx, _) = broadcast::channel(64);
        Self {
            inner: Arc::new(Shared {
                cfg,
                store: Mutex::new(store),
                reg,
                registered: Mutex::new(BTreeMap::new()),
                push_lock: tokio::sync::Mutex::new(()),
                is_registered: AtomicBool::new(false),
                tx,
            }),
        }
    }

    /// Apply the model state to the NMOS resources and push what changed. Safe to call after every state change.
    /// The local resources are always updated, even if the registry is not reachable (the error tells that).
    pub async fn sync(&self, state: &State) -> Result<()> {
        {
            let mut store = lock(&self.inner.store);
            store.state = state.clone();
            store.rebuild(&self.inner.cfg);
        }
        self.inner.push_changed().await
    }

    pub fn is_registered(&self) -> bool {
        self.inner.reg.is_some() && self.inner.is_registered.load(Ordering::SeqCst)
    }

    /// IS-04 Node API and IS-05 Connection API under `/x-nmos/`.
    pub fn api_router(&self) -> axum::Router {
        api::router(self.inner.clone())
    }

    /// Register, then send a heartbeat every 5 seconds until `shutdown` turns true.
    pub async fn run_heartbeat(&self, mut shutdown: watch::Receiver<bool>) {
        if self.inner.reg.is_none() {
            return;
        }
        let mut tick = tokio::time::interval(HEARTBEAT_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = tick.tick() => self.inner.heartbeat_once().await,
                r = shutdown.changed() => {
                    if r.is_err() || *shutdown.borrow() { break; }
                }
            }
        }
    }

    /// Delete the node from the registry (the registry removes its children).
    pub async fn shutdown(&self) {
        let Some(reg) = &self.inner.reg else { return };
        let _guard = self.inner.push_lock.lock().await;
        if let Err(e) = reg.delete_resource(Kind::Node, self.inner.node_id()).await {
            tracing::warn!("nmos shutdown: {e:#}");
        }
        lock(&self.inner.registered).clear();
        self.inner.is_registered.store(false, Ordering::SeqCst);
    }

    pub fn subscribe_activations(&self) -> broadcast::Receiver<Activation> {
        self.inner.tx.subscribe()
    }

    /// For each own receiver (by input key): the sender the registry says it is connected to.
    pub async fn subscriptions(&self) -> Result<BTreeMap<String, SenderRef>> {
        let reg = self.inner.reg.as_ref().context("no registry configured")?;
        let own: HashMap<Uuid, String> = {
            let store = lock(&self.inner.store);
            store
                .items
                .iter()
                .filter(|(_, it)| it.kind == Kind::Receiver)
                .map(|(id, it)| (*id, it.key.clone()))
                .collect()
        };
        reg.fetch_subscriptions(&own).await
    }
}

#[cfg(test)]
mod tests;
