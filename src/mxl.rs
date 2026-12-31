//! The MXL side. The control plane talks to MXL through this trait, so the rest of the function can be tested without libmxl.
//!
//! `MockMxl` here records the calls. The real implementation is `mxl_real::RealMxl` (libmxl through the official Rust bindings),
//! switched on with `MXL_ENABLED=true`.
use crate::audio::EngineStats;
use crate::meters::Meters;
use crate::model::State;
use anyhow::Result;
use std::sync::{Arc, Mutex};

/// What an output needs on the MXL side: one flow with this many planar float32 channels at 48 kHz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputFlow {
    pub output_key: String,
    pub name: String,
    pub channels: usize,
}

pub trait MxlIo: Send + Sync {
    /// Make the writer flows match the outputs: create, replace on a channel-count change (same NMOS IDs, owner decision D1), remove.
    fn apply_outputs(&self, outputs: &[OutputFlow]) -> Result<()>;
    /// The whole routing state changed (routes, inputs, outputs). The default follows the outputs only (enough for the mock).
    /// The real MXL binding builds its audio plan from the whole state and implements only this.
    fn apply_state(&self, state: &State) -> Result<()> {
        self.apply_outputs(&output_flows(state))
    }
    /// An IS-05 activation connected (or disconnected) an input receiver to an MXL flow.
    fn attach_input(
        &self,
        input_key: &str,
        domain_id: Option<&str>,
        flow_id: Option<&str>,
    ) -> Result<()>;
    /// Counters of the audio thread, if there is one (real MXL only).
    fn stats(&self) -> Option<Arc<EngineStats>> {
        None
    }
    /// Level meters of the current plan, if there is an audio thread. The `Arc` changes when the channel counts change:
    /// ask again for every snapshot.
    fn meters(&self) -> Option<Arc<Meters>> {
        None
    }
    /// Stop the audio thread and release the flows. Called once on SIGTERM.
    fn shutdown(&self) {}
}

pub fn output_flows(state: &State) -> Vec<OutputFlow> {
    state
        .outputs
        .iter()
        .map(|o| OutputFlow {
            output_key: o.key.clone(),
            name: o.name.clone(),
            channels: o.channels.len(),
        })
        .collect()
}

/// Records every call. Used by tests and by the demo run without libmxl.
/// One recorded `attach_input` call: input key, domain id, flow id.
pub type Attach = (String, Option<String>, Option<String>);

#[derive(Default)]
pub struct MockMxl {
    pub applied: Mutex<Vec<Vec<OutputFlow>>>,
    pub attached: Mutex<Vec<Attach>>,
}

impl MxlIo for MockMxl {
    fn apply_outputs(&self, outputs: &[OutputFlow]) -> Result<()> {
        self.applied.lock().unwrap().push(outputs.to_vec());
        Ok(())
    }
    fn attach_input(
        &self,
        input_key: &str,
        domain_id: Option<&str>,
        flow_id: Option<&str>,
    ) -> Result<()> {
        self.attached.lock().unwrap().push((
            input_key.into(),
            domain_id.map(Into::into),
            flow_id.map(Into::into),
        ));
        Ok(())
    }
}
