//! The routing engine. It only copies samples, it never mixes: every output channel has at most one source.
//!
//! Real-time rules (platform contract): `process` does not allocate, lock, log or touch files or the network.
//! The control side compiles a new `RouteTable` and swaps it in with one atomic pointer store.
use crate::model::State;
use arc_swap::ArcSwap;
use std::sync::Arc;

/// A routing table in flat channel indexes. Inputs and outputs are numbered in the order of `State`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RouteTable {
    /// First flat channel of every input / output, plus the total as last entry.
    pub in_offsets: Vec<usize>,
    pub out_offsets: Vec<usize>,
    /// For every flat output channel: the flat input channel to copy, or `None` for silence.
    pub map: Vec<Option<usize>>,
}

impl RouteTable {
    pub fn compile(state: &State) -> Self {
        let mut in_offsets = Vec::with_capacity(state.inputs.len() + 1);
        let mut total = 0;
        for i in &state.inputs {
            in_offsets.push(total);
            total += i.channels.len();
        }
        in_offsets.push(total);
        let mut out_offsets = Vec::with_capacity(state.outputs.len() + 1);
        let mut map = Vec::new();
        for o in &state.outputs {
            out_offsets.push(map.len());
            for c in &o.channels {
                map.push(c.src.as_ref().and_then(|s| {
                    let idx = state.inputs.iter().position(|i| i.key == s.input)?;
                    (s.ch < state.inputs[idx].channels.len()).then(|| in_offsets[idx] + s.ch)
                }));
            }
        }
        out_offsets.push(map.len());
        Self {
            in_offsets,
            out_offsets,
            map,
        }
    }
    pub fn in_channels(&self) -> usize {
        self.in_offsets.last().copied().unwrap_or(0)
    }
    pub fn out_channels(&self) -> usize {
        self.map.len()
    }
    /// The flat input channel that feeds flat output channel `out`, or `None` for silence.
    #[inline]
    pub fn source(&self, out: usize) -> Option<usize> {
        self.map.get(out).copied().flatten()
    }

    /// Copy one block. `inputs` and `outputs` are flat channel lists (planar, same block length).
    /// A source channel that is missing (flow gone, list too short) gives silence. No allocation.
    pub fn process(&self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        for (out_idx, out) in outputs.iter_mut().enumerate() {
            match self.source(out_idx).and_then(|i| inputs.get(i)) {
                Some(src) => {
                    let n = out.len().min(src.len());
                    out[..n].copy_from_slice(&src[..n]);
                    out[n..].fill(0.0);
                }
                None => out.fill(0.0),
            }
        }
    }
}

/// Copy `src` (or silence for `None`) into a destination that the MXL ring may split in two slices.
/// `src` must have the length `d1.len() + d2.len()`; a shorter source is padded with silence.
/// This is the one place where a sample is moved; it never adds or scales. No allocation.
#[inline]
pub fn copy_split(src: Option<&[f32]>, d1: &mut [f32], d2: &mut [f32]) {
    match src {
        Some(s) => {
            let n1 = d1.len().min(s.len());
            d1[..n1].copy_from_slice(&s[..n1]);
            d1[n1..].fill(0.0);
            let rest = s.get(d1.len()..).unwrap_or(&[]);
            let n2 = d2.len().min(rest.len());
            d2[..n2].copy_from_slice(&rest[..n2]);
            d2[n2..].fill(0.0);
        }
        None => {
            d1.fill(0.0);
            d2.fill(0.0);
        }
    }
}

/// Copy a block that the MXL ring may have split in two slices into one contiguous buffer.
/// A destination longer than `s1 + s2` is padded with silence. No allocation.
#[inline]
pub fn join_split(s1: &[f32], s2: &[f32], dst: &mut [f32]) {
    let n1 = s1.len().min(dst.len());
    dst[..n1].copy_from_slice(&s1[..n1]);
    let n2 = s2.len().min(dst.len() - n1);
    dst[n1..n1 + n2].copy_from_slice(&s2[..n2]);
    dst[n1 + n2..].fill(0.0);
}

/// Shared handle between the control side and the audio thread.
#[derive(Clone)]
pub struct Router(Arc<ArcSwap<RouteTable>>);

impl Router {
    pub fn new(state: &State) -> Self {
        Self(Arc::new(ArcSwap::from_pointee(RouteTable::compile(state))))
    }
    /// Control side: apply a new routing. Takes effect at the next block.
    pub fn apply(&self, state: &State) {
        self.0.store(Arc::new(RouteTable::compile(state)));
    }
    pub fn table(&self) -> Arc<RouteTable> {
        self.0.load_full()
    }

    /// Copy one block with the table that is current now (see `RouteTable::process`).
    pub fn process(&self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        self.0.load().process(inputs, outputs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn ch(l: &str, src: Option<(&str, usize)>) -> Channel {
        Channel {
            label: l.into(),
            src: src.map(|(i, c)| Src {
                input: i.into(),
                ch: c,
            }),
        }
    }
    fn state() -> State {
        State {
            inputs: vec![
                Input {
                    key: "a".into(),
                    name: "A".into(),
                    name_auto: false,
                    note: String::new(),
                    status: "online".into(),
                    collapsed: false,
                    nmos: Nmos::default(),
                    channels: vec![ch("1", None), ch("2", None)],
                },
                Input {
                    key: "b".into(),
                    name: "B".into(),
                    name_auto: false,
                    note: String::new(),
                    status: "online".into(),
                    collapsed: false,
                    nmos: Nmos::default(),
                    channels: vec![ch("1", None)],
                },
            ],
            outputs: vec![Output {
                key: "o".into(),
                name: "O".into(),
                note: String::new(),
                status: "online".into(),
                collapsed: false,
                channels: vec![
                    ch("1", Some(("b", 0))),
                    ch("2", None),
                    ch("3", Some(("a", 1))),
                ],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn compiles_flat_indexes() {
        let t = RouteTable::compile(&state());
        assert_eq!(t.in_offsets, vec![0, 2, 3]);
        assert_eq!(t.map, vec![Some(2), None, Some(1)]);
    }

    #[test]
    fn copies_and_silences_never_mixes() {
        let r = Router::new(&state());
        let (a0, a1, b0) = ([1.0f32; 4], [2.0f32; 4], [3.0f32; 4]);
        let (mut o0, mut o1, mut o2) = ([9.0f32; 4], [9.0f32; 4], [9.0f32; 4]);
        r.process(&[&a0, &a1, &b0], &mut [&mut o0, &mut o1, &mut o2]);
        assert_eq!(o0, [3.0; 4]); // from b/0
        assert_eq!(o1, [0.0; 4]); // unrouted: silence
        assert_eq!(o2, [2.0; 4]); // from a/1
    }

    #[test]
    fn copy_split_handles_wrap_and_silence() {
        let src = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        let (mut a, mut b) = ([9.0f32; 3], [9.0f32; 2]);
        copy_split(Some(&src), &mut a, &mut b);
        assert_eq!((a, b), ([1.0, 2.0, 3.0], [4.0, 5.0]));
        let (mut a, mut b) = ([9.0f32; 5], [9.0f32; 0]);
        copy_split(Some(&src), &mut a, &mut b);
        assert_eq!(a, src);
        let (mut a, mut b) = ([9.0f32; 3], [9.0f32; 2]);
        copy_split(None, &mut a, &mut b);
        assert_eq!((a, b), ([0.0; 3], [0.0; 2]));
        // a short source is padded with silence, never read out of range
        let (mut a, mut b) = ([9.0f32; 3], [9.0f32; 2]);
        copy_split(Some(&src[..4]), &mut a, &mut b);
        assert_eq!((a, b), ([1.0, 2.0, 3.0], [4.0, 0.0]));
    }

    #[test]
    fn join_split_reads_a_wrapped_ring() {
        let mut dst = [9.0f32; 5];
        join_split(&[1.0, 2.0, 3.0], &[4.0, 5.0], &mut dst);
        assert_eq!(dst, [1.0, 2.0, 3.0, 4.0, 5.0]);
        join_split(&[1.0, 2.0], &[], &mut dst);
        assert_eq!(dst, [1.0, 2.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn missing_input_gives_silence() {
        let r = Router::new(&state());
        let b0 = [3.0f32; 4];
        let (mut o0, mut o1, mut o2) = ([9.0f32; 4], [9.0f32; 4], [9.0f32; 4]);
        r.process(&[&b0], &mut [&mut o0, &mut o1, &mut o2]); // input a is gone
        assert_eq!((o0, o1, o2), ([0.0; 4], [0.0; 4], [0.0; 4]));
    }

    #[test]
    fn apply_swaps_table() {
        let mut s = state();
        let r = Router::new(&s);
        s.outputs[0].channels[1].src = Some(Src {
            input: "a".into(),
            ch: 0,
        });
        r.apply(&s);
        assert_eq!(r.table().map, vec![Some(2), Some(0), Some(1)]);
    }

    #[test]
    fn scene_recall_skips_missing_channels() {
        let mut s = state();
        s.scenes.insert(
            "x".into(),
            Scene {
                name: "X".into(),
                map: [
                    ("o/0".to_string(), "a/5".to_string()),
                    ("o/1".to_string(), "a/0".to_string()),
                ]
                .into(),
            },
        );
        assert!(s.recall("x", "api"));
        assert_eq!(s.outputs[0].channels[0].src, None); // a/5 does not exist
        assert_eq!(
            s.outputs[0].channels[1].src,
            Some(Src {
                input: "a".into(),
                ch: 0
            })
        );
        assert_eq!(s.outputs[0].channels[2].src, None); // not in the scene
        assert!(!s.recall("nope", "api"));
    }

    #[test]
    fn validate_rejects_bad_routes_and_names() {
        let mut s = state();
        assert!(s.validate().is_ok());
        s.outputs[0].channels[0].src = Some(Src {
            input: "a".into(),
            ch: 9,
        });
        assert!(matches!(s.validate(), Err(StateError::Route(_))));
        let mut s = state();
        s.inputs[0].name = "x".repeat(25);
        assert!(matches!(s.validate(), Err(StateError::Name(_))));
    }
}
