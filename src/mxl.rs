//! The MXL side. The control plane talks to MXL through this trait, so the rest of the function can be tested without libmxl.
//!
//! TODO_: the real implementation binds the MXL C API (libmxl at the pinned commit) by FFI, like aPlay does.
//! It is tested against real flows by the colleague who owns the MXL integration test, not here.
use crate::model::State;
use anyhow::Result;
use std::sync::Mutex;

/// What an output needs on the MXL side: one flow with this many planar float32 channels at 48 kHz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputFlow {
    pub output_key: String,
    pub channels: usize,
}

pub trait MxlIo: Send + Sync {
    /// Make the writer flows match the outputs: create, replace on a channel-count change (same NMOS IDs, owner decision D1), remove.
    fn apply_outputs(&self, outputs: &[OutputFlow]) -> Result<()>;
    /// An IS-05 activation connected (or disconnected) an input receiver to an MXL flow.
    fn attach_input(
        &self,
        input_key: &str,
        domain_id: Option<&str>,
        flow_id: Option<&str>,
    ) -> Result<()>;
}

pub fn output_flows(state: &State) -> Vec<OutputFlow> {
    state
        .outputs
        .iter()
        .map(|o| OutputFlow {
            output_key: o.key.clone(),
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
