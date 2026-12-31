//! The audio thread and the block plan it runs.
//!
//! Real-time rules (AGENTS.md, SPECIFICATION 2.7): inside `Plan::process` and `run` there is no allocation, no lock, no logging,
//! no file and no network access. Everything the audio thread uses is made by the control side and handed over as one
//! `Arc<Plan>` in an `ArcSwap`. The audio thread never drops the last reference of a plan (see `RealMxl`).
//!
//! The plan only moves samples. It copies a source channel or writes silence; it never adds, scales, delays or resamples.
use crate::engine::{copy_split, RouteTable};
use crate::meters::Meters;
use arc_swap::ArcSwap;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

/// Counters shared with the control side and `/metrics` (read with `Relaxed`).
#[derive(Default)]
pub struct EngineStats {
    /// Blocks where the thread woke up at least one whole block too late.
    pub late: AtomicU64,
    /// Blocks processed.
    pub blocks: AtomicU64,
    /// 0: normal scheduling (`SCHED_OTHER`), 1: `SCHED_FIFO` active, 2: `SCHED_FIFO` was asked for and failed.
    pub realtime: AtomicU8,
    /// `CLOCK_TAI - CLOCK_REALTIME` is 37 s (platform contract V2). If false the timestamps of the host are not TAI.
    pub tai_ok: AtomicBool,
    /// Times the thread was so late that it skipped ahead (a gap in the output flows).
    pub resyncs: AtomicU64,
    /// Input blocks that could not be read (flow not written yet, too old, gone). The channels carried silence.
    pub input_misses: AtomicU64,
    /// Output blocks that could not be written.
    pub write_errors: AtomicU64,
    /// The audio thread runs.
    pub running: AtomicBool,
    /// Block size of the published plan in samples. The delay the cross adds is between one and two blocks.
    pub block_samples: AtomicU32,
}

/// Something that only the audio thread touches while it runs (MXL readers and writers are `Send` but not `Sync`;
/// the control side only builds and drops them, never while the audio thread can reach them).
pub struct AudioOnly<T>(pub T);
// SAFETY: the audio thread is the only user of the inner value while it is reachable through a published plan.
// The control side makes the value before it is shared and drops it after every plan that held it is unused.
unsafe impl<T: Send> Sync for AudioOnly<T> {}

/// Why a block could not be read. No detail: the audio thread only counts it and uses silence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadFailed;

/// Fills the two ring slices of one channel: `fill(channel, first, second)`.
pub type FillFn<'a> = dyn FnMut(usize, &mut [f32], &mut [f32]) + 'a;

/// An input flow as the audio thread sees it.
pub trait BlockSource: Send + Sync {
    /// Read the `n` samples that end at index `end` (exclusive), planar, into `dst` (`channels * n` values, channel after
    /// channel). Channels the flow does not have must be filled with silence. `Err` means nothing could be read; the caller
    /// then uses silence. No allocation.
    fn read(&self, end: u64, n: usize, dst: &mut [f32]) -> Result<(), ReadFailed>;
    /// The commit size the writer announces (`maxCommitBatchSizeHint`), 0 if unknown.
    fn commit_hint(&self) -> usize {
        0
    }
}

/// An output flow as the audio thread sees it.
pub trait BlockSink: Send + Sync {
    fn channels(&self) -> usize;
    /// Write the `n` samples that end at index `end`. `fill(ch, d1, d2)` is called once per channel with the two slices of
    /// the ring (the second is empty unless the ring wraps). Returns false if the block could not be written. No allocation.
    fn write(&self, end: u64, n: usize, fill: &mut FillFn) -> bool;
}

pub struct InputSlot {
    pub reader: Option<Arc<dyn BlockSource>>,
    /// Channels of the input in the routing state.
    pub channels: usize,
}

pub struct OutputSlot {
    pub writer: Option<Arc<dyn BlockSink>>,
    /// Channels of the output in the routing state.
    pub channels: usize,
}

/// Everything the audio thread needs for one routing and topology. Immutable once published, except the scratch buffer
/// that only the audio thread touches.
pub struct Plan {
    pub table: RouteTable,
    pub inputs: Vec<InputSlot>,
    pub outputs: Vec<OutputSlot>,
    /// How many samples after the end of a block the thread reads it.
    pub lag_samples: usize,
    pub meters: Arc<Meters>,
    block: usize,
    scratch: AudioOnly<UnsafeCell<Vec<f32>>>,
    in_use: AtomicBool,
}

impl Plan {
    /// Control side. Allocates the scratch buffer (`block` samples for every flat input channel).
    pub fn new(
        table: RouteTable,
        inputs: Vec<InputSlot>,
        outputs: Vec<OutputSlot>,
        lag_samples: usize,
        meters: Arc<Meters>,
        block: usize,
    ) -> Self {
        let scratch = vec![0.0; table.in_channels() * block];
        Self {
            table,
            inputs,
            outputs,
            lag_samples,
            meters,
            block,
            scratch: AudioOnly(UnsafeCell::new(scratch)),
            in_use: AtomicBool::new(false),
        }
    }

    pub fn block(&self) -> usize {
        self.block
    }

    /// Audio thread: read all inputs for the block ending at `end`, route, write all outputs with the same index range.
    /// Must be called by one thread at a time. No allocation, no lock, no logging.
    pub fn process(&self, end: u64, stats: &EngineStats) {
        debug_assert!(
            !self.in_use.swap(true, Ordering::Acquire),
            "Plan::process is not re-entrant"
        );
        let n = self.block;
        // SAFETY: only the audio thread calls `process`, one call at a time (checked in debug builds above), and the
        // scratch buffer is not shared with any other plan.
        let scratch: &mut Vec<f32> = unsafe { &mut *self.scratch.0.get() };

        // 1. Inputs: one block per flat input channel, index-aligned. A missing input is silence.
        for (i, slot) in self.inputs.iter().enumerate() {
            let off = self.table.in_offsets.get(i).copied().unwrap_or(0) * n;
            let Some(dst) = scratch.get_mut(off..off + slot.channels * n) else {
                continue;
            };
            let ok = match &slot.reader {
                Some(r) => r.read(end, n, dst).is_ok(),
                None => false,
            };
            if !ok {
                dst.fill(0.0);
                if slot.reader.is_some() {
                    stats.input_misses.fetch_add(1, Ordering::Relaxed);
                }
            }
            for ch in 0..slot.channels {
                self.meters
                    .note_in(off / n + ch, &dst[ch * n..(ch + 1) * n]);
            }
        }

        // 2. Outputs: copy the routed source channel, or silence, into the ring of every output flow.
        let scratch: &[f32] = scratch;
        for (o, slot) in self.outputs.iter().enumerate() {
            let Some(w) = &slot.writer else { continue };
            let off = self.table.out_offsets.get(o).copied().unwrap_or(0);
            let channels = slot.channels;
            let ok = w.write(end, n, &mut |ch, d1, d2| {
                if ch >= channels {
                    d1.fill(0.0);
                    d2.fill(0.0);
                    return;
                }
                let src = self
                    .table
                    .source(off + ch)
                    .and_then(|f| scratch.get(f * n..(f + 1) * n));
                copy_split(src, d1, d2);
                self.meters.note_out(off + ch, src);
            });
            if !ok {
                stats.write_errors.fetch_add(1, Ordering::Relaxed);
            }
        }
        debug_assert!(self.in_use.swap(false, Ordering::Release));
    }
}

/// The time source of the audio thread. `RealClock` in `mxl_real.rs` uses libmxl (TAI); tests use `SystemClock`.
pub trait Clock: Send {
    /// Now, in nanoseconds (TAI for MXL).
    fn now(&self) -> u64;
    /// Timestamp (ns) of a sample index at 48 kHz.
    fn index_to_ts(&self, index: u64) -> u64;
    fn ts_to_index(&self, ts: u64) -> u64;
    fn sleep(&self, ns: u64);
}

/// `index = time * 48000` on `CLOCK_TAI` (or `CLOCK_REALTIME` if the host does not set TAI). For tests without libmxl.
pub struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> u64 {
        clock_ns(libc::CLOCK_TAI)
            .or_else(|| clock_ns(libc::CLOCK_REALTIME))
            .unwrap_or(0)
    }
    fn index_to_ts(&self, index: u64) -> u64 {
        (u128::from(index) * 1_000_000_000 / 48_000) as u64
    }
    fn ts_to_index(&self, ts: u64) -> u64 {
        (u128::from(ts) * 48_000 / 1_000_000_000) as u64
    }
    fn sleep(&self, ns: u64) {
        std::thread::sleep(std::time::Duration::from_nanos(ns));
    }
}

pub fn clock_ns(id: libc::clockid_t) -> Option<u64> {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid out pointer.
    (unsafe { libc::clock_gettime(id, &mut ts) } == 0)
        .then(|| ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64)
}

/// Platform contract V2: `CLOCK_TAI - CLOCK_REALTIME` is 37 s (a half second of slack for the two reads).
pub fn tai_offset_ok() -> bool {
    let (Some(tai), Some(real)) = (clock_ns(libc::CLOCK_TAI), clock_ns(libc::CLOCK_REALTIME))
    else {
        return false;
    };
    let d = tai as i128 - real as i128;
    (d - 37_000_000_000).abs() < 500_000_000
}

/// Ask for `SCHED_FIFO` for the calling thread. Returns whether it worked.
pub fn set_realtime(priority: u8) -> bool {
    let param = libc::sched_param {
        sched_priority: i32::from(priority),
    };
    // SAFETY: plain libc call for the calling thread with a valid param.
    unsafe { libc::pthread_setschedparam(libc::pthread_self(), libc::SCHED_FIFO, &param) == 0 }
}

pub struct LoopConfig {
    /// Block size in samples.
    pub block: usize,
    /// If the thread is this late (ns) it skips ahead instead of catching up block by block.
    pub resync_ns: u64,
    pub rt_priority: Option<u8>,
}

/// The audio thread body. Runs until `stop` is set. Not for a tokio task: call it from a `std::thread`.
pub fn run(
    clock: &dyn Clock,
    plan: &ArcSwap<Plan>,
    stats: &EngineStats,
    stop: &AtomicBool,
    cfg: &LoopConfig,
) {
    match cfg.rt_priority {
        Some(p) => stats
            .realtime
            .store(if set_realtime(p) { 1 } else { 2 }, Ordering::Relaxed),
        None => stats.realtime.store(0, Ordering::Relaxed),
    }
    stats.running.store(true, Ordering::Relaxed);
    let n = cfg.block as u64;
    let block_ns = clock.index_to_ts(n);
    let mut cur = plan.load_full();
    let mut end = clock
        .ts_to_index(clock.now())
        .saturating_sub(cur.lag_samples as u64);
    // Blocks are aligned to the block size, so a restart or two engines on one host produce the same grid.
    end -= end % n;
    while !stop.load(Ordering::Relaxed) {
        let due = clock.index_to_ts(end + cur.lag_samples as u64);
        let now = clock.now();
        if due > now {
            // Sleep, but never longer than a block, so `stop` is seen quickly.
            clock.sleep((due - now).min(block_ns));
            if clock.now() < due {
                continue;
            }
        } else {
            let behind = now - due;
            if behind >= block_ns {
                stats.late.fetch_add(1, Ordering::Relaxed);
            }
            if behind >= cfg.resync_ns {
                stats.resyncs.fetch_add(1, Ordering::Relaxed);
                end = clock
                    .ts_to_index(now)
                    .saturating_sub(cur.lag_samples as u64);
                end -= end % n;
            }
        }
        // A new plan (routing, topology, readers, writers) takes effect here, at a block boundary.
        cur = plan.load_full();
        cur.process(end, stats);
        stats.blocks.fetch_add(1, Ordering::Relaxed);
        end += n;
    }
    stats.running.store(false, Ordering::Relaxed);
}

/// MXL hands out bytes; the samples are float32. Returns `None` if the slice is not aligned for f32 (never the case for the
/// MXL ring, which is page aligned).
#[inline]
pub fn bytes_as_f32(b: &[u8]) -> Option<&[f32]> {
    // SAFETY: every bit pattern is a valid f32; `align_to` only returns the aligned middle part.
    let (pre, mid, post) = unsafe { b.align_to::<f32>() };
    (pre.is_empty() && post.is_empty()).then_some(mid)
}

#[inline]
pub fn bytes_as_f32_mut(b: &mut [u8]) -> Option<&mut [f32]> {
    // SAFETY: as above.
    let (pre, mid, post) = unsafe { b.align_to_mut::<f32>() };
    (pre.is_empty() && post.is_empty()).then_some(mid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use std::sync::Mutex;

    /// A ring buffer like MXL's, so that blocks wrap. Sample `p` lives at `p % len`.
    struct RingSink {
        ch: usize,
        len: usize,
        data: Mutex<Vec<Vec<f32>>>,
        fail: AtomicBool,
    }
    impl RingSink {
        fn new(ch: usize, len: usize) -> Arc<Self> {
            Arc::new(Self {
                ch,
                len,
                data: Mutex::new(vec![vec![f32::NAN; len]; ch]),
                fail: AtomicBool::new(false),
            })
        }
        fn at(&self, ch: usize, p: u64) -> f32 {
            self.data.lock().unwrap()[ch][p as usize % self.len]
        }
    }
    impl BlockSink for RingSink {
        fn channels(&self) -> usize {
            self.ch
        }
        fn write(&self, end: u64, n: usize, fill: &mut FillFn) -> bool {
            if self.fail.load(Ordering::Relaxed) {
                return false;
            }
            let mut data = self.data.lock().unwrap();
            let start = (end as usize + self.len - n) % self.len;
            for (c, ring) in data.iter_mut().enumerate() {
                let first = n.min(self.len - start);
                let (head, tail) = ring.split_at_mut(start);
                let d1 = &mut tail[..first];
                let d2 = &mut head[..n - first];
                fill(c, d1, d2);
            }
            true
        }
    }

    /// Input whose channel `c` at sample `p` has the value `c * 1000 + p`.
    struct RampSource {
        ch: usize,
        fail: bool,
    }
    impl BlockSource for RampSource {
        fn read(&self, end: u64, n: usize, dst: &mut [f32]) -> Result<(), ReadFailed> {
            if self.fail {
                return Err(ReadFailed);
            }
            for (c, d) in dst.chunks_mut(n).enumerate() {
                for (i, v) in d.iter_mut().enumerate() {
                    *v = if c < self.ch {
                        (c * 1000) as f32 + (end - n as u64 + i as u64) as f32
                    } else {
                        0.0
                    };
                }
            }
            Ok(())
        }
    }

    fn ch(src: Option<(&str, usize)>) -> Channel {
        Channel {
            label: String::new(),
            src: src.map(|(i, c)| Src {
                input: i.into(),
                ch: c,
            }),
        }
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
            channels: (0..n).map(|_| ch(None)).collect(),
        }
    }
    fn state() -> State {
        State {
            inputs: vec![input("a", 2), input("b", 1)],
            outputs: vec![Output {
                key: "o".into(),
                name: "O".into(),
                note: String::new(),
                status: "online".into(),
                collapsed: false,
                // out0 <- b/0, out1 unrouted, out2 <- a/1, out3 <- a/1 (one input channel may feed two)
                channels: vec![
                    ch(Some(("b", 0))),
                    ch(None),
                    ch(Some(("a", 1))),
                    ch(Some(("a", 1))),
                ],
            }],
            ..Default::default()
        }
    }
    fn plan(
        s: &State,
        readers: Vec<Option<Arc<dyn BlockSource>>>,
        sink: Arc<RingSink>,
        block: usize,
    ) -> Plan {
        let table = RouteTable::compile(s);
        let meters = Arc::new(Meters::new(table.in_channels(), table.out_channels()));
        let inputs = s
            .inputs
            .iter()
            .zip(readers)
            .map(|(i, r)| InputSlot {
                reader: r,
                channels: i.channels.len(),
            })
            .collect();
        let outputs = vec![OutputSlot {
            writer: Some(sink as Arc<dyn BlockSink>),
            channels: s.outputs[0].channels.len(),
        }];
        Plan::new(table, inputs, outputs, 0, meters, block)
    }
    fn src(ch: usize) -> Option<Arc<dyn BlockSource>> {
        Some(Arc::new(RampSource { ch, fail: false }))
    }

    #[test]
    fn routes_exactly_and_never_mixes_across_a_ring_wrap() {
        let s = state();
        let sink = RingSink::new(4, 100);
        let p = plan(&s, vec![src(2), src(1)], sink.clone(), 30);
        let stats = EngineStats::default();
        // Blocks of 30 in a ring of 100: the 4th block (ends at 120) wraps.
        for end in [30u64, 60, 90, 120] {
            p.process(end, &stats);
        }
        // Positions 20..120 are the last 100 samples: the ring holds them (the first 20 were overwritten by the wrap).
        for pos in 20..120u64 {
            assert_eq!(sink.at(0, pos), pos as f32, "out0 <- b/0 at {pos}"); // value of channel 0 = p
            assert_eq!(sink.at(1, pos), 0.0, "unrouted is silence at {pos}");
            assert_eq!(sink.at(2, pos), 1000.0 + pos as f32, "out2 <- a/1 at {pos}"); // channel 1 = 1000 + p
            assert_eq!(sink.at(3, pos), 1000.0 + pos as f32, "out3 <- a/1 at {pos}");
        }
        assert_eq!(stats.input_misses.load(Ordering::Relaxed), 0);
        assert_eq!(stats.write_errors.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn missing_or_failing_input_gives_silence_and_the_output_keeps_running() {
        let s = state();
        let sink = RingSink::new(4, 100);
        // a has no reader, b fails
        let p = plan(
            &s,
            vec![None, Some(Arc::new(RampSource { ch: 1, fail: true }))],
            sink.clone(),
            10,
        );
        let stats = EngineStats::default();
        p.process(10, &stats);
        for c in 0..4 {
            for pos in 0..10 {
                assert_eq!(sink.at(c, pos), 0.0);
            }
        }
        assert_eq!(stats.input_misses.load(Ordering::Relaxed), 1); // only b had a reader that failed
    }

    #[test]
    fn input_with_fewer_channels_than_the_state_is_silent_for_the_rest() {
        let s = state();
        let sink = RingSink::new(4, 100);
        let p = plan(&s, vec![src(1), src(1)], sink.clone(), 10); // reader of `a` has 1 channel, the state says 2
        p.process(10, &EngineStats::default());
        assert_eq!(sink.at(0, 3), 3.0); // b/0 fine
        assert_eq!(sink.at(2, 3), 0.0); // a/1 does not exist in the flow: silence
    }

    #[test]
    fn write_errors_are_counted() {
        let s = state();
        let sink = RingSink::new(4, 100);
        sink.fail.store(true, Ordering::Relaxed);
        let p = plan(&s, vec![src(2), src(1)], sink, 10);
        let stats = EngineStats::default();
        p.process(10, &stats);
        assert_eq!(stats.write_errors.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn meters_follow_the_audio() {
        let s = state();
        let sink = RingSink::new(4, 100);
        let p = plan(&s, vec![src(2), src(1)], sink, 10);
        p.process(10, &EngineStats::default());
        let m = p.meters.snapshot();
        assert_eq!(m.inputs.len(), 3);
        assert_eq!(m.outputs.len(), 4);
        assert_eq!(m.inputs[0], 1.0); // values above 1.0 clip at the top of the scale
        assert_eq!(m.outputs[1], 0.0); // unrouted
        assert_eq!(m.outputs[0], 1.0); // b/0 is routed
    }

    #[test]
    fn thread_runs_blocks_on_the_clock_and_stops() {
        let s = state();
        let sink = RingSink::new(4, 4800);
        let p = plan(&s, vec![src(2), src(1)], sink.clone(), 240);
        let swap = Arc::new(ArcSwap::from_pointee(p));
        let stats = Arc::new(EngineStats::default());
        let stop = Arc::new(AtomicBool::new(false));
        let h = {
            let (swap, stats, stop) = (swap.clone(), stats.clone(), stop.clone());
            std::thread::spawn(move || {
                run(
                    &SystemClock,
                    &swap,
                    &stats,
                    &stop,
                    &LoopConfig {
                        block: 240,
                        resync_ns: 50_000_000,
                        rt_priority: None,
                    },
                )
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(300));
        stop.store(true, Ordering::Relaxed);
        h.join().unwrap();
        let blocks = stats.blocks.load(Ordering::Relaxed);
        // 300 ms are about 60 blocks of 5 ms; allow for a slow CI machine
        assert!((20..=80).contains(&blocks), "blocks = {blocks}");
        assert!(!stats.running.load(Ordering::Relaxed));
    }

    #[test]
    fn plan_swap_changes_routing_at_a_block_boundary() {
        let mut s = state();
        let sink = RingSink::new(4, 100);
        let p1 = plan(&s, vec![src(2), src(1)], sink.clone(), 10);
        s.outputs[0].channels[1].src = Some(Src {
            input: "a".into(),
            ch: 0,
        });
        let p2 = plan(&s, vec![src(2), src(1)], sink.clone(), 10);
        let swap = ArcSwap::from_pointee(p1);
        let stats = EngineStats::default();
        swap.load_full().process(10, &stats);
        swap.store(Arc::new(p2));
        swap.load_full().process(20, &stats);
        // out1 is silence in the whole first block and a copy of a/0 (value = position) in the whole second block
        assert!((0..10).all(|p| sink.at(1, p) == 0.0));
        assert!((10..20).all(|p| sink.at(1, p) == p as f32));
    }

    #[test]
    fn f32_cast_needs_alignment() {
        let v = [1.0f32, 2.0];
        let bytes: &[u8] = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, 8) };
        assert_eq!(bytes_as_f32(bytes).unwrap(), &[1.0, 2.0]);
        assert!(bytes_as_f32(&bytes[1..5]).is_none());
    }
}
