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

    /// Audio thread: copy one block. `inputs` and `outputs` are flat channel lists (planar, same block length).
    /// A source channel that is missing (flow gone, list too short) gives silence. No allocation.
    pub fn process(&self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let table = self.0.load();
        for (out_idx, out) in outputs.iter_mut().enumerate() {
            match table
                .map
                .get(out_idx)
                .copied()
                .flatten()
                .and_then(|i| inputs.get(i))
            {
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
                    note: String::new(),
                    status: "online".into(),
                    collapsed: false,
                    nmos: Nmos::default(),
                    channels: vec![ch("1", None), ch("2", None)],
                },
                Input {
                    key: "b".into(),
                    name: "B".into(),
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
