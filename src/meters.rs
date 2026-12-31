//! Level meters. The audio thread writes peaks with atomics only (no lock, no allocation); the control or API side reads them.
//!
//! One `Meters` has a fixed size. When the number of channels changes, the control side makes a new `Meters` and swaps it
//! in together with the new plan, so the audio thread never sees a table that is resized under it.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// Lowest level shown (dBFS). Below this the meter reads 0.0.
pub const FLOOR_DB: f32 = -60.0;
/// How much a displayed level falls per `snapshot` call (in the 0..1 scale of the meter). At 10 snapshots per second this is
/// a fall of 60 dB in about 3 s.
const FALL_PER_SNAPSHOT: f32 = 0.033;

pub struct Meters {
    in_peak: Vec<AtomicU32>,
    out_peak: Vec<AtomicU32>,
    /// Reader side only: the displayed (decayed) levels.
    shown: Mutex<(Vec<f32>, Vec<f32>)>,
}

/// Levels of all flat channels, scale 0.0 (silence, -60 dBFS or lower) to 1.0 (0 dBFS or higher).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeterSnapshot {
    pub inputs: Vec<f32>,
    pub outputs: Vec<f32>,
}

impl Meters {
    pub fn new(in_channels: usize, out_channels: usize) -> Self {
        let mk = |n| (0..n).map(|_| AtomicU32::new(0)).collect::<Vec<_>>();
        Self {
            in_peak: mk(in_channels),
            out_peak: mk(out_channels),
            shown: Mutex::new((vec![0.0; in_channels], vec![0.0; out_channels])),
        }
    }
    pub fn in_channels(&self) -> usize {
        self.in_peak.len()
    }
    pub fn out_channels(&self) -> usize {
        self.out_peak.len()
    }

    /// Audio thread: record the peak of a block of input channel `ch`. Out of range is ignored. No allocation, no lock.
    #[inline]
    pub fn note_in(&self, ch: usize, block: &[f32]) {
        if let Some(a) = self.in_peak.get(ch) {
            a.fetch_max(peak_bits(block), Ordering::Relaxed);
        }
    }
    /// Audio thread: record the peak of a block of output channel `ch` (`None`: silence, nothing to record).
    #[inline]
    pub fn note_out(&self, ch: usize, block: Option<&[f32]>) {
        if let (Some(a), Some(b)) = (self.out_peak.get(ch), block) {
            a.fetch_max(peak_bits(b), Ordering::Relaxed);
        }
    }

    /// Reader side: the peak since the last call, with a slow fall. Not for the audio thread.
    pub fn snapshot(&self) -> MeterSnapshot {
        let mut shown = self.shown.lock().unwrap_or_else(|e| e.into_inner());
        let (si, so) = &mut *shown;
        let step = |peaks: &[AtomicU32], shown: &mut Vec<f32>| {
            for (a, s) in peaks.iter().zip(shown.iter_mut()) {
                let now = peak_to_unit(f32::from_bits(a.swap(0, Ordering::Relaxed)));
                *s = if now >= *s {
                    now
                } else {
                    (*s - FALL_PER_SNAPSHOT).max(now)
                };
            }
        };
        step(&self.in_peak, si);
        step(&self.out_peak, so);
        MeterSnapshot {
            inputs: si.clone(),
            outputs: so.clone(),
        }
    }
}

/// Largest absolute sample as f32 bits. For non-negative floats the bit patterns sort like the values, so `fetch_max` works.
/// NaN counts as 0.
#[inline]
fn peak_bits(block: &[f32]) -> u32 {
    let mut m = 0.0f32;
    for &s in block {
        let a = s.abs();
        if a > m {
            m = a;
        }
    }
    m.to_bits()
}

/// Linear peak to the 0..1 meter scale (dBFS linear between `FLOOR_DB` and 0 dB).
pub fn peak_to_unit(peak: f32) -> f32 {
    if peak.is_nan() || peak <= 0.0 {
        return 0.0;
    }
    ((20.0 * peak.log10() - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_is_dbfs_linear() {
        assert_eq!(peak_to_unit(0.0), 0.0);
        assert_eq!(peak_to_unit(1.0), 1.0);
        assert_eq!(peak_to_unit(2.0), 1.0);
        assert!((peak_to_unit(0.5) - (1.0 - 6.0206 / 60.0)).abs() < 1e-3);
        assert_eq!(peak_to_unit(1e-6), 0.0); // -120 dBFS
        assert_eq!(peak_to_unit(f32::NAN), 0.0);
    }

    #[test]
    fn peak_is_held_until_read_then_falls() {
        let m = Meters::new(2, 1);
        m.note_in(0, &[0.0, -1.0, 0.25]);
        m.note_in(0, &[0.1]); // a smaller block does not lower the peak
        m.note_in(5, &[1.0]); // out of range: ignored
        m.note_out(0, Some(&[0.5]));
        m.note_out(0, None);
        let a = m.snapshot();
        assert_eq!(a.inputs, vec![1.0, 0.0]);
        assert!((a.outputs[0] - peak_to_unit(0.5)).abs() < 1e-6);
        let b = m.snapshot(); // no new audio: it falls, slowly
        assert!((b.inputs[0] - (1.0 - FALL_PER_SNAPSHOT)).abs() < 1e-6);
    }
}
