//! The real MXL integration: libmxl through the official Rust bindings (`mxl`, commit pinned in `Cargo.toml`).
//!
//! Control side (this file, runs in tokio tasks): opens and closes MXL flows, builds a `Plan` and publishes it.
//! Audio side (`audio.rs`): one `std::thread` that follows the plan. The two sides share only the `ArcSwap<Plan>`, atomics
//! and the `Meters`.
//!
//! Safety of the hand-over: the control side keeps every replaced plan in a graveyard until the audio thread has let go of it,
//! and drops it itself. So MXL readers and writers are always released on the control side, never in the audio thread.
use crate::audio::{
    bytes_as_f32, clock_ns, run, tai_offset_ok, AudioOnly, BlockSink, BlockSource, Clock,
    EngineStats, InputSlot, LoopConfig, OutputSlot, Plan, ReadFailed,
};
use crate::engine::{join_split, RouteTable};
use crate::meters::Meters;
use crate::model::State;
use crate::mxl::{MxlIo, OutputFlow};
use crate::mxl_config::{MxlConfig, SAMPLE_RATE};
use crate::mxl_raw::{RawDomain, RawSink};
use crate::nmos::ids;
use anyhow::{anyhow, bail, Context, Result};
use arc_swap::ArcSwap;
use mxl::{MxlInstance, SamplesReader};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use uuid::Uuid;

const RATE: mxl::Rational = mxl::Rational {
    numerator: SAMPLE_RATE as i64,
    denominator: 1,
};
/// How long a replaced plan may stay in use by the audio thread before we stop waiting (blocks are 5 ms).
const DRAIN_TIMEOUT: Duration = Duration::from_millis(500);
const HOUSEKEEPING_TICK: Duration = Duration::from_millis(500);

// ---------------------------------------------------------------- MXL flows as sources and sinks

struct MxlSource {
    reader: AudioOnly<SamplesReader>,
    /// Channels of the flow (not of the input in the routing state).
    channels: usize,
    hint: usize,
}

impl BlockSource for MxlSource {
    fn read(&self, end: u64, n: usize, dst: &mut [f32]) -> Result<(), ReadFailed> {
        let data = self
            .reader
            .0
            .get_samples_non_blocking(end, n)
            .map_err(|_| ReadFailed)?;
        let have = data.num_of_channels().min(dst.len() / n);
        for (ch, out) in dst.chunks_mut(n).enumerate() {
            if ch >= have {
                out.fill(0.0); // the flow has fewer channels than the input: silence for the rest
                continue;
            }
            let (a, b) = data.channel_data(ch).map_err(|_| ReadFailed)?;
            let (Some(a), Some(b)) = (bytes_as_f32(a), bytes_as_f32(b)) else {
                return Err(ReadFailed);
            };
            join_split(a, b, out);
        }
        Ok(())
    }
    fn commit_hint(&self) -> usize {
        self.hint
    }
}

/// The libmxl clock (`mxlGetTime`, TAI) and the index arithmetic. These functions do not need an instance.
struct RealClock(Arc<mxl::MxlApi>);
impl Clock for RealClock {
    fn now(&self) -> u64 {
        // SAFETY: plain functions of libmxl without state.
        unsafe { self.0.get_time() }
    }
    fn index_to_ts(&self, index: u64) -> u64 {
        unsafe { self.0.index_to_timestamp(&RATE, index) }
    }
    fn ts_to_index(&self, ts: u64) -> u64 {
        unsafe { self.0.timestamp_to_index(&RATE, ts) }
    }
    fn sleep(&self, ns: u64) {
        unsafe { self.0.sleep_for_ns(ns) }
    }
}

// ---------------------------------------------------------------- pure helpers (tested without libmxl)

/// The flow definition for an output: float32, 48 kHz, planar, `channels` channels. `version` is the TAI time `sec:nsec`.
/// The ids are the ones the NMOS side uses for the sender's source and flow.
pub fn flow_def_json(
    cfg: &MxlConfig,
    key: &str,
    name: &str,
    channels: usize,
    version: &str,
) -> String {
    let label = format!("{} {}", cfg.node_label, name);
    json!({
        "description": format!("{label} (MXL audio flow)"),
        "format": "urn:x-nmos:format:audio",
        "tags": { "urn:x-nmos:tag:grouphint/v1.0": [format!("{}:{}", cfg.node_label, name)] },
        "label": label,
        "version": version,
        "id": ids::flow(&cfg.seed, key).to_string(),
        "media_type": "audio/float32",
        "sample_rate": { "numerator": SAMPLE_RATE },
        "channel_count": channels,
        "bit_depth": 32,
        "parents": [],
        "source_id": ids::source(&cfg.seed, key).to_string(),
        "device_id": ids::device(&cfg.seed).to_string(),
    })
    .to_string()
}

/// `domain_def.json` of the own output domain.
pub fn domain_def_json(cfg: &MxlConfig) -> String {
    json!({
        "id": cfg.output_domain_id.to_string(),
        "label": cfg.node_label,
        "description": format!("MXL domain of {}", cfg.node_label),
    })
    .to_string()
}

fn read_domain_id(dir: &Path) -> Option<Result<String>> {
    let text = std::fs::read_to_string(dir.join("domain_def.json")).ok()?;
    Some(
        serde_json::from_str::<serde_json::Value>(&text)
            .context("domain_def.json is not valid JSON")
            .and_then(|v| {
                v.get("id")
                    .and_then(|i| i.as_str())
                    .map(|s| s.to_ascii_lowercase())
                    .ok_or_else(|| anyhow!("domain_def.json has no string \"id\""))
            }),
    )
}

/// Make the own output domain directory ready. Never touches a domain that is not ours:
/// - no directory: create it, write `domain_def.json` and `options.json`;
/// - `domain_def.json` with our id: keep it, refresh `options.json`;
/// - `domain_def.json` with another id, or a non-empty directory without `domain_def.json`: error, nothing is written.
pub fn prepare_output_domain(cfg: &MxlConfig) -> Result<()> {
    let dir = &cfg.output_dir;
    let own = cfg.output_domain_id.to_string();
    match read_domain_id(dir) {
        Some(Ok(id)) if id == own => {}
        Some(Ok(id)) => bail!(
            "{} is the MXL domain {id}, not {own}: refusing to write into a foreign domain",
            dir.display()
        ),
        Some(Err(e)) => bail!("{}: {e:#}", dir.display()),
        None => {
            if dir.is_dir() && std::fs::read_dir(dir)?.next().is_some() {
                bail!(
                    "{} is not empty and has no domain_def.json: refusing to write into a domain that is not ours",
                    dir.display()
                );
            }
            std::fs::create_dir_all(dir)
                .with_context(|| format!("cannot create {}", dir.display()))?;
            write_file_atomic(&dir.join("domain_def.json"), &domain_def_json(cfg))?;
        }
    }
    // Read by libmxl when the instance is created, so it must be written first.
    let options = json!({ "urn:x-mxl:option:history_duration/v1.0": cfg.history_ns }).to_string();
    if std::fs::read_to_string(dir.join("options.json"))
        .ok()
        .as_deref()
        != Some(options.as_str())
    {
        write_file_atomic(&dir.join("options.json"), &options)?;
    }
    Ok(())
}

fn write_file_atomic(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).with_context(|| format!("cannot write {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("cannot rename to {}", path.display()))
}

/// Find the directory of an MXL domain by its id.
/// TODO_: the platform does not say how the `mxl_domain_id` of an IS-05 connection maps to a directory. We look for
/// `<scan path>/<dir>/domain_def.json` with a matching `id`, then for a directory that is named like the id.
pub fn resolve_domain_dir(
    scan_path: &Path,
    own: (&Uuid, &Path),
    domain_id: &str,
) -> Result<PathBuf> {
    let wanted = domain_id.trim().to_ascii_lowercase();
    if wanted.is_empty() {
        bail!("no mxl_domain_id given");
    }
    if *own.0.to_string() == wanted {
        return Ok(own.1.to_path_buf());
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(scan_path)
        .with_context(|| format!("cannot read MXL_DOMAIN_SCAN_PATH {}", scan_path.display()))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();
    for p in &entries {
        if let Some(Ok(id)) = read_domain_id(p) {
            if id == wanted {
                return Ok(p.clone());
            }
        }
    }
    let by_name = scan_path.join(&wanted);
    // The id must not be a path ("..", "/").
    if wanted
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
        && by_name.is_dir()
    {
        return Ok(by_name);
    }
    bail!(
        "no MXL domain with id {domain_id} under {}",
        scan_path.display()
    )
}

// ---------------------------------------------------------------- control side

struct WriterEntry {
    channels: usize,
    sink: Arc<RawSink>,
}

struct ReaderEntry {
    flow_id: String,
    src: Arc<MxlSource>,
}

#[derive(Default)]
struct Control {
    state: State,
    writers: HashMap<String, WriterEntry>,
    /// Outputs that have no writer yet (flow still in use by readers, or an error). Retried by the housekeeping thread.
    pending: HashSet<String>,
    readers: HashMap<String, ReaderEntry>,
    instances: HashMap<PathBuf, MxlInstance>,
    graveyard: Vec<Arc<Plan>>,
    meters: Option<Arc<Meters>>,
    warned: HashSet<String>,
}

pub struct RealMxl {
    cfg: MxlConfig,
    api: Arc<mxl::MxlApi>,
    out_dir: PathBuf,
    out_domain: Arc<RawDomain>,
    plan: Arc<ArcSwap<Plan>>,
    stats: Arc<EngineStats>,
    stop: Arc<AtomicBool>,
    audio: Mutex<Option<JoinHandle<()>>>,
    housekeeping: Mutex<Option<JoinHandle<()>>>,
    ctl: Mutex<Control>,
}

impl RealMxl {
    /// Load libmxl, prepare the own output domain, start the audio thread. Any error here is a configuration error.
    pub fn new(cfg: MxlConfig) -> Result<(Arc<Self>, Arc<EngineStats>)> {
        let stats = Arc::new(EngineStats::default());
        let tai = tai_offset_ok();
        stats.tai_ok.store(tai, Ordering::Relaxed);
        stats
            .block_samples
            .store(cfg.commit_samples as u32, Ordering::Relaxed);
        if !tai {
            // Platform contract V2. We still start: MXL uses the same clock in all processes of this host.
            tracing::error!("CLOCK_TAI - CLOCK_REALTIME is not 37 s: the host clock is not set to TAI; timestamps will not match other hosts");
        }
        let api = mxl::load_api(&cfg.lib_path).with_context(|| {
            format!(
                "cannot load libmxl from {} (MXL_LIB_PATH, LD_LIBRARY_PATH)",
                cfg.lib_path.display()
            )
        })?;
        prepare_output_domain(&cfg).inspect_err(|e| tracing::error!("MXL output domain: {e:#}"))?;
        let out_dir = cfg.output_dir.clone();
        let out_domain = RawDomain::new(api.clone(), &out_dir.to_string_lossy())
            .with_context(|| format!("cannot open the MXL domain {}", out_dir.display()))?;

        let meters = Arc::new(Meters::new(0, 0));
        let empty = Plan::new(
            RouteTable::default(),
            vec![],
            vec![],
            cfg.latency_samples,
            meters.clone(),
            cfg.commit_samples,
        );
        let plan = Arc::new(ArcSwap::from_pointee(empty));
        let stop = Arc::new(AtomicBool::new(false));
        let this = Arc::new(Self {
            cfg: cfg.clone(),
            api,
            out_dir,
            out_domain,
            plan: plan.clone(),
            stats: stats.clone(),
            stop: stop.clone(),
            audio: Mutex::new(None),
            housekeeping: Mutex::new(None),
            ctl: Mutex::new(Control {
                meters: Some(meters),
                ..Default::default()
            }),
        });

        let audio = {
            let (plan, stats, stop, clock_api) = (plan, stats.clone(), stop, this.api.clone());
            let lc = LoopConfig {
                block: cfg.commit_samples,
                resync_ns: cfg.history_ns / 4,
                rt_priority: cfg.rt_priority,
            };
            std::thread::Builder::new()
                .name("mxl-audio".into())
                .spawn(move || run(&RealClock(clock_api), &plan, &stats, &stop, &lc))
                .context("cannot start the audio thread")?
        };
        *this.audio.lock().unwrap_or_else(|e| e.into_inner()) = Some(audio);
        let weak = Arc::downgrade(&this);
        let hk = std::thread::Builder::new()
            .name("mxl-housekeeping".into())
            .spawn(move || housekeeping(weak))
            .context("cannot start the housekeeping thread")?;
        *this.housekeeping.lock().unwrap_or_else(|e| e.into_inner()) = Some(hk);
        Ok((this, stats))
    }

    fn lock(&self) -> MutexGuard<'_, Control> {
        self.ctl.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn instance_for(&self, c: &mut Control, dir: &Path) -> Result<MxlInstance> {
        if let Some(i) = c.instances.get(dir) {
            return Ok(i.clone());
        }
        let i = MxlInstance::new(self.api.clone(), &dir.to_string_lossy(), "")
            .with_context(|| format!("cannot open the MXL domain {}", dir.display()))?;
        c.instances.insert(dir.to_path_buf(), i.clone());
        Ok(i)
    }

    /// Create the flow of an output. If the flow exists with another channel count (a reader still holds it), this fails and
    /// the output stays without a writer until the housekeeping thread succeeds.
    fn create_writer(&self, key: &str, name: &str, channels: usize) -> Result<WriterEntry> {
        let version = clock_ns(libc::CLOCK_TAI)
            .map(|t| format!("{}:{}", t / 1_000_000_000, t % 1_000_000_000))
            .unwrap_or_else(|| "0:0".into());
        let def = flow_def_json(&self.cfg, key, name, channels, &version);
        let opts = json!({ "maxCommitBatchSizeHint": self.cfg.commit_samples }).to_string();
        let (fw, have, created) = self.out_domain.create_writer(&def, &opts)?;
        if have != channels {
            // An older flow with the same id is still there. Releasing our handle deletes it if nobody reads it.
            drop(fw);
            bail!("flow of output {key} exists with {have} channels, need {channels}; a reader still holds it");
        }
        if !created {
            tracing::warn!("MXL flow of output {key} existed already (no cleanup on the last exit); reusing it");
        }
        Ok(WriterEntry {
            channels,
            sink: Arc::new(RawSink {
                writer: AudioOnly(fw),
                channels,
            }),
        })
    }

    fn build_plan(&self, c: &mut Control) -> Arc<Plan> {
        let table = RouteTable::compile(&c.state);
        let n = self.cfg.commit_samples;
        let mut hint = 0;
        let inputs = c
            .state
            .inputs
            .iter()
            .map(|i| {
                let r = c.readers.get(&i.key).map(|r| r.src.clone());
                hint = hint.max(r.as_ref().map_or(0, |r| r.hint));
                InputSlot {
                    reader: r.map(|r| r as Arc<dyn BlockSource>),
                    channels: i.channels.len(),
                }
            })
            .collect();
        let outputs = c
            .state
            .outputs
            .iter()
            .map(|o| OutputSlot {
                writer: c
                    .writers
                    .get(&o.key)
                    .filter(|w| w.channels == o.channels.len())
                    .map(|w| w.sink.clone() as Arc<dyn BlockSink>),
                channels: o.channels.len(),
            })
            .collect();
        // The writer of an input commits `hint` samples at a time; its block ending at `end` is there only after that.
        let lag = if hint > 0 {
            self.cfg
                .latency_samples
                .max(hint + SAMPLE_RATE as usize / 1000)
        } else {
            self.cfg.latency_samples
        };
        let meters = match &c.meters {
            Some(m)
                if m.in_channels() == table.in_channels()
                    && m.out_channels() == table.out_channels() =>
            {
                m.clone()
            }
            _ => Arc::new(Meters::new(table.in_channels(), table.out_channels())),
        };
        c.meters = Some(meters.clone());
        Arc::new(Plan::new(table, inputs, outputs, lag, meters, n))
    }

    fn publish(&self, c: &mut Control, plan: Arc<Plan>) {
        let old = self.plan.load_full();
        c.graveyard.push(old);
        self.stats
            .block_samples
            .store(plan.block() as u32, Ordering::Relaxed);
        self.plan.store(plan);
        reap(c);
    }

    /// Wait until the audio thread has let go of every replaced plan.
    fn drain(&self, c: &mut Control) {
        let t0 = Instant::now();
        reap(c);
        while !c.graveyard.is_empty() && t0.elapsed() < DRAIN_TIMEOUT {
            std::thread::sleep(Duration::from_millis(2));
            reap(c);
        }
    }

    fn apply_locked(&self, c: &mut Control, state: &State, quiet: bool) -> Result<()> {
        c.state = state.clone();
        // Writers that are gone or have another channel count (decision D1: same id, new flow) are taken out first, so that
        // the audio thread stops using them before libmxl deletes the flow.
        let mut retired_writers = Vec::new();
        for o in &state.outputs {
            if c.writers
                .get(&o.key)
                .is_some_and(|w| w.channels != o.channels.len())
            {
                retired_writers.extend(c.writers.remove(&o.key));
            }
        }
        let gone: Vec<String> = c
            .writers
            .keys()
            .filter(|k| !state.outputs.iter().any(|o| &o.key == *k))
            .cloned()
            .collect();
        for k in gone {
            retired_writers.extend(c.writers.remove(&k));
        }
        let mut retired_readers = Vec::new();
        let dead: Vec<String> = c
            .readers
            .keys()
            .filter(|k| !state.inputs.iter().any(|i| &i.key == *k))
            .cloned()
            .collect();
        for k in dead {
            retired_readers.extend(c.readers.remove(&k));
        }
        c.pending
            .retain(|k| state.outputs.iter().any(|o| &o.key == k));
        if !retired_writers.is_empty() || !retired_readers.is_empty() {
            let plan = self.build_plan(c);
            self.publish(c, plan);
            self.drain(c);
            drop(retired_writers); // releases the flows (libmxl deletes a flow nobody reads)
            drop(retired_readers);
        }
        let mut first_err = None;
        for o in &state.outputs {
            if !c.writers.contains_key(&o.key) {
                match self.create_writer(&o.key, &o.name, o.channels.len()) {
                    Ok(w) => {
                        c.pending.remove(&o.key);
                        c.writers.insert(o.key.clone(), w);
                    }
                    Err(e) => {
                        if quiet {
                            tracing::debug!("MXL output {}: {e:#}", o.key);
                        } else {
                            tracing::error!("MXL output {}: {e:#}", o.key);
                        }
                        c.pending.insert(o.key.clone());
                        first_err.get_or_insert(e);
                    }
                }
            }
        }
        // Warn once per input if the flow has another channel count than the input.
        for i in &state.inputs {
            if let Some(r) = c.readers.get(&i.key) {
                if r.src.channels != i.channels.len()
                    && c.warned.insert(format!("{}/{}", i.key, i.channels.len()))
                {
                    tracing::warn!(
                        "input {}: flow {} has {} channels, the input has {}; using the smaller number, silence for the rest",
                        i.key,
                        r.flow_id,
                        r.src.channels,
                        i.channels.len()
                    );
                }
            }
        }
        let plan = self.build_plan(c);
        self.publish(c, plan);
        first_err.map_or(Ok(()), Err)
    }

    /// Stop the audio thread, release all flows, remove the own domain if asked. Safe to call twice.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        for slot in [&self.audio, &self.housekeeping] {
            if let Some(h) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = h.join();
            }
        }
        let mut c = self.lock();
        c.state = State::default();
        c.pending.clear();
        let empty = self.build_plan(&mut c);
        self.publish(&mut c, empty);
        c.graveyard.clear(); // the audio thread is gone
        c.writers.clear(); // releases the flows
        c.readers.clear();
        c.instances.clear();
        drop(c);
        if self.cfg.cleanup_on_exit {
            // Only the domain that is ours (same id in domain_def.json).
            let own = self.cfg.output_domain_id.to_string();
            match read_domain_id(&self.out_dir) {
                Some(Ok(id)) if id == own => {
                    if let Err(e) = std::fs::remove_dir_all(&self.out_dir) {
                        tracing::warn!(
                            "cannot remove the MXL domain {}: {e}",
                            self.out_dir.display()
                        );
                    }
                }
                _ => tracing::warn!(
                    "not removing {}: it is not our domain",
                    self.out_dir.display()
                ),
            }
        }
    }
}

fn reap(c: &mut Control) {
    // A plan with one reference is only ours: the audio thread has loaded a newer one. Dropping it here (not in the audio
    // thread) also releases the readers and writers that only it held.
    c.graveyard.retain(|p| Arc::strong_count(p) > 1);
}

fn housekeeping(this: Weak<RealMxl>) {
    let mut last_gc = Instant::now();
    loop {
        std::thread::sleep(HOUSEKEEPING_TICK);
        let Some(m) = this.upgrade() else { return };
        if m.stop.load(Ordering::Relaxed) {
            return;
        }
        let mut c = m.lock();
        reap(&mut c);
        if !c.pending.is_empty() {
            let state = c.state.clone();
            let _ = m.apply_locked(&mut c, &state, true);
        }
        if last_gc.elapsed() > Duration::from_secs(30) {
            last_gc = Instant::now();
            m.out_domain.garbage_collect();
        }
    }
}

impl MxlIo for RealMxl {
    fn apply_outputs(&self, _outputs: &[OutputFlow]) -> Result<()> {
        bail!("RealMxl needs the whole routing state: call apply_state")
    }

    fn apply_state(&self, state: &State) -> Result<()> {
        let mut c = self.lock();
        self.apply_locked(&mut c, state, false)
    }

    fn attach_input(
        &self,
        input_key: &str,
        domain_id: Option<&str>,
        flow_id: Option<&str>,
    ) -> Result<()> {
        let mut c = self.lock();
        let Some(flow_id) = flow_id.filter(|f| !f.is_empty()) else {
            // Disconnected: the input is silent from the next block on.
            let old = c.readers.remove(input_key);
            let plan = self.build_plan(&mut c);
            self.publish(&mut c, plan);
            self.drain(&mut c);
            drop(old);
            return Ok(());
        };
        let flow_id = Uuid::parse_str(flow_id)
            .with_context(|| format!("mxl_flow_id {flow_id} is not a UUID"))?
            .to_string();
        let dir = resolve_domain_dir(
            &self.cfg.scan_path,
            (&self.cfg.output_domain_id, &self.out_dir),
            domain_id.unwrap_or(""),
        )?;
        let inst = self.instance_for(&mut c, &dir)?;
        let reader = inst
            .create_flow_reader(&flow_id)
            .with_context(|| format!("cannot open flow {flow_id} in {}", dir.display()))?
            .to_samples_reader()
            .with_context(|| format!("flow {flow_id} is not an audio flow"))?;
        let cfg = reader.get_config_info()?;
        let rate = cfg.common().sample_rate()?;
        if (rate.numerator, rate.denominator) != (i64::from(SAMPLE_RATE), 1) {
            bail!(
                "flow {flow_id} runs at {}/{} Hz, only 48000 Hz is supported",
                rate.numerator,
                rate.denominator
            );
        }
        let channels = cfg.continuous()?.channelCount as usize;
        let src = Arc::new(MxlSource {
            reader: AudioOnly(reader),
            channels,
            hint: cfg.common().max_commit_batch_size_hint() as usize,
        });
        let old = c.readers.insert(
            input_key.to_string(),
            ReaderEntry {
                flow_id: flow_id.clone(),
                src,
            },
        );
        tracing::info!(
            "input {input_key}: reading flow {flow_id} ({channels} channels) in {}",
            dir.display()
        );
        if let Some(st) = c.state.inputs.iter().find(|i| i.key == input_key) {
            let n = st.channels.len();
            if n != channels && c.warned.insert(format!("{input_key}/{n}")) {
                tracing::warn!("input {input_key}: the flow has {channels} channels, the input has {n}; using the smaller number");
            }
        }
        let plan = self.build_plan(&mut c);
        self.publish(&mut c, plan);
        self.drain(&mut c);
        drop(old);
        Ok(())
    }

    fn stats(&self) -> Option<Arc<EngineStats>> {
        Some(self.stats.clone())
    }

    fn meters(&self) -> Option<Arc<Meters>> {
        self.lock().meters.clone()
    }

    fn shutdown(&self) {
        self.stop();
    }
}

impl Drop for RealMxl {
    fn drop(&mut self) {
        // Normally `shutdown` ran already. The threads only hold a `Weak`, so this runs when the last `Arc` goes.
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(dir: &Path) -> MxlConfig {
        MxlConfig::from_lookup(
            |k| match k {
                "MXL_ENABLED" => Some("true".into()),
                "MXL_OUTPUT_DOMAIN_DIR" => Some(dir.to_string_lossy().into()),
                _ => None,
            },
            "seed",
        )
        .unwrap()
    }
    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mxl-cross-test-{name}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn flow_def_uses_the_nmos_ids_and_the_platform_format() {
        let c = cfg(Path::new("/x"));
        let v: serde_json::Value =
            serde_json::from_str(&flow_def_json(&c, "o1", "Mix", 16, "1:2")).unwrap();
        assert_eq!(v["id"], ids::flow("seed", "o1").to_string());
        assert_eq!(v["source_id"], ids::source("seed", "o1").to_string());
        assert_eq!(v["format"], "urn:x-nmos:format:audio");
        assert_eq!(v["media_type"], "audio/float32");
        assert_eq!(v["sample_rate"]["numerator"], 48000);
        assert_eq!(v["channel_count"], 16);
        assert_eq!(v["bit_depth"], 32);
        assert_eq!(
            v["tags"]["urn:x-nmos:tag:grouphint/v1.0"][0],
            "MXL Audio Cross:Mix"
        );
    }

    #[test]
    fn a_new_domain_gets_its_definition_and_history() {
        let root = tmp("new");
        let c = cfg(&root.join("dom"));
        prepare_output_domain(&c).unwrap();
        assert_eq!(
            read_domain_id(&c.output_dir).unwrap().unwrap(),
            c.output_domain_id.to_string()
        );
        let o: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(c.output_dir.join("options.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(o["urn:x-mxl:option:history_duration/v1.0"], 200_000_000u64);
        prepare_output_domain(&c).unwrap(); // second start: fine
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_foreign_domain_is_never_written() {
        let root = tmp("foreign");
        let dom = root.join("dom");
        std::fs::create_dir_all(&dom).unwrap();
        std::fs::write(
            dom.join("domain_def.json"),
            r#"{"id":"11111111-1111-1111-1111-111111111111"}"#,
        )
        .unwrap();
        let c = cfg(&dom);
        assert!(prepare_output_domain(&c).is_err());
        assert!(!dom.join("options.json").exists());
        assert_eq!(
            std::fs::read_to_string(dom.join("domain_def.json")).unwrap(),
            r#"{"id":"11111111-1111-1111-1111-111111111111"}"#
        );
        // a non-empty directory without a definition is not ours either
        let other = root.join("other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("something"), "x").unwrap();
        assert!(prepare_output_domain(&cfg(&other)).is_err());
        assert!(!other.join("domain_def.json").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn domain_id_maps_to_a_directory() {
        let root = tmp("scan");
        let a = root.join("studio-a");
        let b = root.join("11111111-2222-3333-4444-555555555555");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(
            a.join("domain_def.json"),
            r#"{"id":"AAAAAAAA-0000-0000-0000-000000000001","label":"A"}"#,
        )
        .unwrap();
        let own_id = Uuid::new_v4();
        let own_dir = PathBuf::from("/own");
        let own = (&own_id, own_dir.as_path());
        // by id in domain_def.json (case does not matter)
        assert_eq!(
            resolve_domain_dir(&root, own, "aaaaaaaa-0000-0000-0000-000000000001").unwrap(),
            a
        );
        // by directory name
        assert_eq!(
            resolve_domain_dir(&root, own, "11111111-2222-3333-4444-555555555555").unwrap(),
            b
        );
        // the own domain
        assert_eq!(
            resolve_domain_dir(&root, own, &own_id.to_string()).unwrap(),
            own_dir
        );
        // unknown, empty, and path tricks
        assert!(resolve_domain_dir(&root, own, "99999999-0000-0000-0000-000000000000").is_err());
        assert!(resolve_domain_dir(&root, own, "").is_err());
        assert!(resolve_domain_dir(&root, own, "../studio-a").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
