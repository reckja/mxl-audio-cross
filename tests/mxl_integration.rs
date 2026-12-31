//! Tests with the real libmxl (`#[ignore]`: they need the library).
//!
//! Run: `LD_LIBRARY_PATH=/opt/mxl/lib cargo test --test mxl_integration -- --ignored --test-threads=1 --nocapture`
//! (or set `MXL_LIB_PATH` to the file). The MXL domains are made under `/dev/shm` and removed at the end.
//! The tests generate their own signals; nothing is read from disk.
use mxl::{MxlInstance, Rational};
use mxl_audio_cross::{
    model::*, mxl::MxlIo, mxl_config::MxlConfig, mxl_raw::RawDomain, mxl_real::RealMxl, nmos::ids,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

const RATE: Rational = Rational {
    numerator: 48000,
    denominator: 1,
};
const BLOCK: usize = 240;
const SEED: &str = "it-seed";

/// A sample that tells channel and index: exactly representable, never 0 for a normal index.
fn sig(ch: usize, p: u64) -> f32 {
    let h = (p
        .wrapping_mul(2_654_435_761)
        .wrapping_add(ch as u64 * 40_503 + 1)
        & 0xFF_FFFF) as u32
        | 1;
    h as f32 / (1u32 << 24) as f32
}

fn lib_path() -> PathBuf {
    std::env::var("MXL_LIB_PATH").map_or_else(|_| "libmxl.so".into(), PathBuf::from)
}

struct Dirs {
    root: PathBuf,
}
impl Dirs {
    fn new() -> Self {
        let root = PathBuf::from(format!("/dev/shm/mxl-cross-it-{}", Uuid::new_v4()));
        std::fs::create_dir_all(root.join("platform")).unwrap();
        Self { root }
    }
    fn src(&self) -> PathBuf {
        self.root.join("platform/src-domain")
    }
    fn out(&self) -> PathBuf {
        self.root.join("out-domain")
    }
}
impl Drop for Dirs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn instance(dir: &Path) -> MxlInstance {
    let api =
        mxl::load_api(lib_path()).expect("libmxl not found: set LD_LIBRARY_PATH or MXL_LIB_PATH");
    MxlInstance::new(api, &dir.to_string_lossy(), "").unwrap()
}

/// A source domain like the platform makes it, with a writer thread that commits `BLOCK` samples in real time
/// (a block is written when its last sample has been "captured", like a real capture does).
struct Source {
    domain_id: Uuid,
    flow_id: Uuid,
    stop: Arc<AtomicBool>,
    first_end: Arc<AtomicU64>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Source {
    fn start(dirs: &Dirs, channels: usize) -> Self {
        let domain_id = Uuid::new_v4();
        let flow_id = Uuid::new_v4();
        std::fs::create_dir_all(dirs.src()).unwrap();
        std::fs::write(
            dirs.src().join("domain_def.json"),
            format!(r#"{{"id":"{domain_id}","label":"test","description":"test source"}}"#),
        )
        .unwrap();
        let def = serde_json::json!({
            "description": "test source", "format": "urn:x-nmos:format:audio",
            "tags": {"urn:x-nmos:tag:grouphint/v1.0": ["Test Source:Audio"]},
            "label": "test source", "version": "1:0", "id": flow_id.to_string(),
            "media_type": "audio/float32", "sample_rate": {"numerator": 48000},
            "channel_count": channels, "bit_depth": 32, "parents": [],
            "source_id": Uuid::new_v4().to_string(), "device_id": Uuid::new_v4().to_string()
        })
        .to_string();
        let inst = instance(&dirs.src());
        let api = mxl::load_api(lib_path()).unwrap();
        let dom = RawDomain::new(api, &dirs.src().to_string_lossy()).unwrap();
        let (writer, _, _) = dom
            .create_writer(&def, &format!(r#"{{"maxCommitBatchSizeHint":{BLOCK}}}"#))
            .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let first_end = Arc::new(AtomicU64::new(0));
        let (s2, f2) = (stop.clone(), first_end.clone());
        let thread = std::thread::spawn(move || {
            let mut end =
                inst.get_current_index(&RATE) / BLOCK as u64 * BLOCK as u64 + BLOCK as u64;
            f2.store(end, Ordering::SeqCst);
            while !s2.load(Ordering::Relaxed) {
                let wait = inst.get_duration_until_index(end, &RATE).unwrap();
                inst.sleep_for(wait.min(Duration::from_millis(20)));
                if inst.get_current_index(&RATE) < end {
                    continue;
                }
                let first = end - BLOCK as u64;
                assert!(writer.write_block(end, BLOCK, &mut |ch, d1, d2| {
                    for (i, v) in d1.iter_mut().chain(d2.iter_mut()).enumerate() {
                        *v = sig(ch, first + i as u64);
                    }
                }));
                end += BLOCK as u64;
            }
            drop(writer);
            drop(dom);
        });
        Self {
            domain_id,
            flow_id,
            stop,
            first_end,
            thread: Some(thread),
        }
    }
    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}
impl Drop for Source {
    fn drop(&mut self) {
        self.stop();
    }
}

fn cfg(dirs: &Dirs) -> MxlConfig {
    let (scan, out, lib) = (
        dirs.root.join("platform").to_string_lossy().to_string(),
        dirs.out().to_string_lossy().to_string(),
        lib_path().to_string_lossy().to_string(),
    );
    MxlConfig::from_lookup(
        |k| match k {
            "MXL_ENABLED" => Some("true".into()),
            "MXL_DOMAIN_SCAN_PATH" => Some(scan.clone()),
            "MXL_OUTPUT_DOMAIN_DIR" => Some(out.clone()),
            "MXL_LIB_PATH" => Some(lib.clone()),
            "MXL_CLEANUP_ON_EXIT" => Some("true".into()),
            _ => None,
        },
        SEED,
    )
    .unwrap()
}

fn input(key: &str, n: usize) -> Input {
    Input {
        key: key.into(),
        name: key.into(),
        name_auto: false,
        note: String::new(),
        status: "online".into(),
        collapsed: false,
        nmos: Nmos::default(),
        channels: (0..n)
            .map(|i| Channel {
                label: format!("{}", i + 1),
                src: None,
            })
            .collect(),
    }
}
fn output(key: &str, srcs: &[Option<(&str, usize)>]) -> Output {
    Output {
        key: key.into(),
        name: key.into(),
        note: String::new(),
        status: "online".into(),
        collapsed: false,
        channels: srcs
            .iter()
            .enumerate()
            .map(|(i, s)| Channel {
                label: format!("{}", i + 1),
                src: s.map(|(k, c)| Src {
                    input: k.into(),
                    ch: c,
                }),
            })
            .collect(),
    }
}

/// Read `blocks` blocks of `BLOCK` samples that end at or before the head of the flow: (end index, per channel samples).
fn read_back(r: &mxl::SamplesReader, channels: usize, blocks: usize) -> (u64, Vec<Vec<f32>>) {
    let head = r.get_runtime_info().unwrap().headIndex;
    let total = blocks * BLOCK;
    let mut out = vec![Vec::with_capacity(total); channels];
    // Read in small steps so that the count stays far below half the ring.
    let first = head - total as u64;
    for b in 0..blocks {
        let end = first + ((b + 1) * BLOCK) as u64;
        let d = r.get_samples_non_blocking(end, BLOCK).unwrap();
        assert_eq!(d.num_of_channels(), channels);
        for (ch, o) in out.iter_mut().enumerate() {
            let (x, y) = d.channel_data(ch).unwrap();
            for c in x.chunks(4).chain(y.chunks(4)) {
                o.push(f32::from_ne_bytes(c.try_into().unwrap()));
            }
        }
    }
    (first, out)
}

fn wait_until(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !f() {
        assert!(t0.elapsed() < Duration::from_secs(secs), "timeout: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn open_reader(dir: &Path, flow: &Uuid) -> mxl::SamplesReader {
    instance(dir)
        .create_flow_reader(&flow.to_string())
        .unwrap()
        .to_samples_reader()
        .unwrap()
}

#[test]
#[ignore = "needs libmxl"]
fn routes_copy_exactly_and_unrouted_is_silent() {
    let dirs = Dirs::new();
    let mut src = Source::start(&dirs, 2);
    let (m, stats) = RealMxl::new(cfg(&dirs)).unwrap();

    // in2 -> out ch0, in1 -> out ch2 and ch3 (one source feeds two), ch1 unrouted
    let state = State {
        inputs: vec![input("in1", 2)],
        outputs: vec![output(
            "out1",
            &[Some(("in1", 1)), None, Some(("in1", 0)), Some(("in1", 0))],
        )],
        ..Default::default()
    };
    m.apply_state(&state).unwrap();
    m.attach_input(
        "in1",
        Some(&src.domain_id.to_string()),
        Some(&src.flow_id.to_string()),
    )
    .unwrap();
    let out_flow = ids::flow(SEED, "out1");
    std::thread::sleep(Duration::from_millis(1200));

    let r = open_reader(&dirs.out(), &out_flow);
    let cfgi = r.get_config_info().unwrap();
    assert_eq!(cfgi.continuous().unwrap().channelCount, 4);
    assert_eq!(cfgi.common().max_commit_batch_size_hint(), BLOCK as u32);
    let (first, got) = read_back(&r, 4, 30);
    let start = src.first_end.load(Ordering::SeqCst);
    assert!(
        first > start + 2 * BLOCK as u64,
        "the test must read after the source started"
    );
    for i in 0..got[0].len() {
        let p = first + i as u64;
        assert_eq!(got[0][i], sig(1, p), "out0 <- in ch1 at {p}");
        assert_eq!(got[1][i], 0.0, "out1 is unrouted at {p}");
        assert_eq!(got[2][i], sig(0, p), "out2 <- in ch0 at {p}");
        assert_eq!(got[3][i], sig(0, p), "out3 <- in ch0 at {p}");
    }
    assert!(stats.blocks.load(Ordering::Relaxed) > 100);
    assert_eq!(stats.write_errors.load(Ordering::Relaxed), 0);
    // meters: the plan sees 2 input and 4 output channels, signal on routed channels only
    let snap = m.meters().unwrap().snapshot();
    assert_eq!((snap.inputs.len(), snap.outputs.len()), (2, 4));
    assert!(snap.outputs[0] > 0.0 && snap.outputs[1] == 0.0);
    println!(
        "late blocks: {}, input misses: {}, resyncs: {}, tai_ok: {}",
        stats.late.load(Ordering::Relaxed),
        stats.input_misses.load(Ordering::Relaxed),
        stats.resyncs.load(Ordering::Relaxed),
        stats.tai_ok.load(Ordering::Relaxed)
    );

    // Disconnect: the input is missing, every output channel is silence, the flow keeps running.
    m.attach_input("in1", None, None).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let h1 = r.get_runtime_info().unwrap().headIndex;
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        r.get_runtime_info().unwrap().headIndex > h1 + 2000,
        "the output flow must keep running"
    );
    let (_, got) = read_back(&r, 4, 10);
    assert!(
        got.iter().all(|c| c.iter().all(|&s| s == 0.0)),
        "silence without an input"
    );

    // Reconnect: audio is back.
    m.attach_input(
        "in1",
        Some(&src.domain_id.to_string()),
        Some(&src.flow_id.to_string()),
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(400));
    let (first, got) = read_back(&r, 4, 10);
    assert!((0..got[0].len()).all(|i| got[0][i] == sig(1, first + i as u64)));

    // Removing the output ends its flow.
    drop(r);
    m.apply_state(&State {
        inputs: state.inputs.clone(),
        ..Default::default()
    })
    .unwrap();
    assert!(
        !dirs.out().join(format!("{out_flow}.mxl-flow")).exists(),
        "the flow of a removed output is deleted"
    );

    src.stop();
    m.shutdown();
    assert!(
        !dirs.out().exists(),
        "MXL_CLEANUP_ON_EXIT removes the own domain"
    );
}

#[test]
#[ignore = "needs libmxl"]
fn channel_count_change_keeps_the_flow_id_and_replaces_the_flow() {
    let dirs = Dirs::new();
    let mut src = Source::start(&dirs, 2);
    let (m, _stats) = RealMxl::new(cfg(&dirs)).unwrap();
    let mut state = State {
        inputs: vec![input("in1", 2)],
        outputs: vec![output("out1", &[Some(("in1", 0)), Some(("in1", 1))])],
        ..Default::default()
    };
    m.apply_state(&state).unwrap();
    m.attach_input(
        "in1",
        Some(&src.domain_id.to_string()),
        Some(&src.flow_id.to_string()),
    )
    .unwrap();
    let out_flow = ids::flow(SEED, "out1");
    std::thread::sleep(Duration::from_millis(600));

    // 1. Nobody reads the output: the flow is replaced at once, same id, new channel count, kept routes kept.
    state.outputs[0].channels.push(Channel {
        label: "3".into(),
        src: None,
    });
    m.apply_state(&state).unwrap();
    let r = open_reader(&dirs.out(), &out_flow);
    assert_eq!(
        r.get_config_info()
            .unwrap()
            .continuous()
            .unwrap()
            .channelCount,
        3
    );
    assert_eq!(r.get_config_info().unwrap().common().id(), out_flow);
    std::thread::sleep(Duration::from_millis(500));
    let (first, got) = read_back(&r, 3, 10);
    assert!((0..got[0].len()).all(|i| got[0][i] == sig(0, first + i as u64)));
    assert!((0..got[1].len()).all(|i| got[1][i] == sig(1, first + i as u64)));
    assert!(got[2].iter().all(|&s| s == 0.0));

    // 2. A receiver still reads the old flow (the reader `r` is open). libmxl deletes the flow although a reader holds it
    //    (checked: the replacement works at once). The old reader keeps reading the orphaned old flow (no error, no new data
    //    of the new flow) until it opens the flow again; a receiver has to reconnect (IS-05) after a channel count change.
    state.outputs[0].channels.pop();
    state.outputs[0].channels.pop();
    m.apply_state(&state).unwrap();
    wait_until("flow replaced while a reader was attached", 10, || {
        instance(&dirs.out())
            .create_flow_reader(&out_flow.to_string())
            .ok()
            .and_then(|r| r.to_samples_reader().ok())
            .is_some_and(|r| {
                r.get_config_info()
                    .unwrap()
                    .continuous()
                    .unwrap()
                    .channelCount
                    == 1
            })
    });
    let stale = r.get_samples_non_blocking(r.get_runtime_info().unwrap().headIndex, 10);
    println!(
        "old reader after the replacement: {}",
        if stale.is_err() {
            "error"
        } else {
            "still reads the old, orphaned flow"
        }
    );
    drop(r);
    let r1 = open_reader(&dirs.out(), &out_flow);
    std::thread::sleep(Duration::from_millis(400));
    let (first, got) = read_back(&r1, 1, 10);
    assert!(
        (0..got[0].len()).all(|i| got[0][i] == sig(0, first + i as u64)),
        "route of the kept channel survives"
    );
    src.stop();
    m.shutdown();
}

#[test]
#[ignore = "needs libmxl"]
fn realtime_priority_is_reported() {
    let dirs = Dirs::new();
    let mut c = cfg(&dirs);
    c.rt_priority = Some(10);
    let (m, stats) = RealMxl::new(c).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let rt = stats.realtime.load(Ordering::Relaxed);
    println!("realtime = {rt} (1: SCHED_FIFO active, 2: refused, falling back to SCHED_OTHER)");
    assert!(rt == 1 || rt == 2);
    m.shutdown();
}

#[test]
#[ignore = "needs libmxl"]
fn latency_of_the_cross_in_samples() {
    let dirs = Dirs::new();
    let mut src = Source::start(&dirs, 2);
    let (m, _stats) = RealMxl::new(cfg(&dirs)).unwrap();
    let state = State {
        inputs: vec![input("in1", 2)],
        outputs: vec![output("out1", &[Some(("in1", 0)), Some(("in1", 1))])],
        ..Default::default()
    };
    m.apply_state(&state).unwrap();
    m.attach_input(
        "in1",
        Some(&src.domain_id.to_string()),
        Some(&src.flow_id.to_string()),
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let rin = open_reader(&dirs.src(), &src.flow_id);
    let rout = open_reader(&dirs.out(), &ids::flow(SEED, "out1"));
    let inst = instance(&dirs.out());
    let (mut d, mut lag_in, mut lag_out) = (Vec::new(), Vec::new(), Vec::new());
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(3) {
        let hi = rin.get_runtime_info().unwrap().headIndex;
        let ho = rout.get_runtime_info().unwrap().headIndex;
        let now = inst.get_current_index(&RATE);
        d.push(hi as i64 - ho as i64);
        lag_in.push(now as i64 - hi as i64);
        lag_out.push(now as i64 - ho as i64);
        std::thread::sleep(Duration::from_micros(700));
    }
    let stat = |v: &Vec<i64>| {
        (
            *v.iter().min().unwrap(),
            v.iter().sum::<i64>() as f64 / v.len() as f64,
            *v.iter().max().unwrap(),
        )
    };
    let (a, b, c) = (stat(&d), stat(&lag_in), stat(&lag_out));
    println!("LATENCY block={BLOCK} samples, {} polls", d.len());
    println!(
        "  added by the cross (head in - head out): min {} mean {:.0} max {} samples",
        a.0, a.1, a.2
    );
    println!(
        "  age of the input head (now - head):      min {} mean {:.0} max {} samples",
        b.0, b.1, b.2
    );
    println!(
        "  age of the output head (now - head):     min {} mean {:.0} max {} samples",
        c.0, c.1, c.2
    );
    println!("  at 48 kHz: added mean {:.1} ms", a.1 / 48.0);
    assert!(
        a.1 > 0.0 && a.1 < 4800.0,
        "the added latency must be positive and below 100 ms"
    );
    src.stop();
    m.shutdown();
}
