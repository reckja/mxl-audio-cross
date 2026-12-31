//! The writer side of libmxl, called through `mxl-sys` (the official sys crate) directly.
//!
//! Why not the `mxl` crate: at the pinned commit `MxlInstance::create_flow_writer(def, Some(options))` hands libmxl a pointer to
//! a `CString` that is already freed (`options.map(|cs| cs.as_ptr())` drops it first), so the options JSON arrives as garbage
//! ("Invalid JSON options"). We need the options for `maxCommitBatchSizeHint`. Readers and timing still use the `mxl` crate.
//! `TODO_` report this to dmf-mxl/mxl; remove this file when the crate is fixed.
use crate::audio::{bytes_as_f32_mut, BlockSink, FillFn};
use anyhow::{anyhow, bail, Result};
use std::ffi::CString;
use std::sync::Arc;

/// An MXL instance of the output domain (writers).
pub struct RawDomain {
    api: Arc<mxl::MxlApi>,
    instance: mxl_sys::Instance,
}
// SAFETY: the MXL API is thread-safe at the instance level (documented in the `mxl` crate for its own instance type).
unsafe impl Send for RawDomain {}
unsafe impl Sync for RawDomain {}

impl RawDomain {
    pub fn new(api: Arc<mxl::MxlApi>, domain: &str) -> Result<Arc<Self>> {
        let d = CString::new(domain)?;
        let o = CString::new("")?;
        // SAFETY: both strings live until the call returns.
        let instance = unsafe { api.create_instance(d.as_ptr(), o.as_ptr()) };
        if instance.is_null() {
            bail!("cannot create an MXL instance for {domain}");
        }
        Ok(Arc::new(Self { api, instance }))
    }

    pub fn garbage_collect(&self) {
        // SAFETY: valid instance.
        let _ = unsafe { self.api.garbage_collect_flows(self.instance) };
    }

    /// Create (or open) a flow writer. Returns the writer, the channel count of the flow, and whether the flow is new.
    /// `options` is the JSON options string (`maxCommitBatchSizeHint`, ...).
    pub fn create_writer(
        self: &Arc<Self>,
        flow_def: &str,
        options: &str,
    ) -> Result<(RawWriter, usize, bool)> {
        let def = CString::new(flow_def)?;
        let opt = CString::new(options)?;
        let mut writer: mxl_sys::FlowWriter = std::ptr::null_mut();
        let mut info: mxl_sys::FlowConfigInfo = unsafe { std::mem::zeroed() };
        let mut created = false;
        // SAFETY: the CStrings outlive the call; the out pointers are valid.
        let status = unsafe {
            self.api.create_flow_writer(
                self.instance,
                def.as_ptr(),
                opt.as_ptr(),
                &mut writer,
                &mut info,
                &mut created,
            )
        };
        if status != mxl_sys::MXL_STATUS_OK || writer.is_null() {
            bail!("libmxl refused the flow definition or options (status {status})");
        }
        let w = RawWriter {
            dom: self.clone(),
            writer,
        };
        if info.common.format != mxl_sys::MXL_DATA_FORMAT_AUDIO {
            return Err(anyhow!(
                "flow {} exists and is not an audio flow",
                uuid::Uuid::from_bytes(info.common.id)
            ));
        }
        // SAFETY: the format is audio, so the continuous member of the union is the valid one.
        let channels = unsafe { info.__bindgen_anon_1.continuous.channelCount } as usize;
        Ok((w, channels, created))
    }
}

impl Drop for RawDomain {
    fn drop(&mut self) {
        // SAFETY: the instance is valid and no writer outlives it (each writer holds an `Arc<RawDomain>`).
        unsafe { self.api.destroy_instance(self.instance) };
    }
}

/// A flow writer. Releasing it deletes the flow if nobody reads it.
pub struct RawWriter {
    dom: Arc<RawDomain>,
    writer: mxl_sys::FlowWriter,
}
// SAFETY: like the `mxl` crate: not `Sync`, but fine to move between threads.
unsafe impl Send for RawWriter {}

impl RawWriter {
    /// Write the `n` samples that end at index `end`: `fill(channel, first, second)` gets the two ring slices of every channel.
    /// Returns false (and cancels) if libmxl refuses or the memory is not aligned. No allocation.
    pub fn write_block(&self, end: u64, n: usize, fill: &mut FillFn) -> bool {
        let mut s: mxl_sys::MutableWrappedMultiBufferSlice = unsafe { std::mem::zeroed() };
        // SAFETY: valid writer; `s` is a valid out pointer.
        if unsafe {
            self.dom
                .api
                .flow_writer_open_samples(self.writer, end, n, &mut s)
        } != mxl_sys::MXL_STATUS_OK
        {
            return false;
        }
        for ch in 0..s.count {
            // SAFETY: libmxl gives `count` channels at `stride` bytes distance, each with two fragments (the second may be empty).
            let (b1, b2) = unsafe {
                let f = &s.base.fragments;
                let off = s.stride * ch;
                (
                    std::slice::from_raw_parts_mut((f[0].pointer as *mut u8).add(off), f[0].size),
                    std::slice::from_raw_parts_mut((f[1].pointer as *mut u8).add(off), f[1].size),
                )
            };
            let (Some(d1), Some(d2)) = (bytes_as_f32_mut(b1), bytes_as_f32_mut(b2)) else {
                // SAFETY: valid writer.
                unsafe { self.dom.api.flow_writer_cancel_samples(self.writer) };
                return false;
            };
            fill(ch, d1, d2);
        }
        // SAFETY: valid writer with an open range.
        unsafe { self.dom.api.flow_writer_commit_samples(self.writer) == mxl_sys::MXL_STATUS_OK }
    }
}

impl Drop for RawWriter {
    fn drop(&mut self) {
        // SAFETY: valid writer of this instance, released once.
        unsafe {
            self.dom
                .api
                .release_flow_writer(self.dom.instance, self.writer)
        };
    }
}

/// An output flow for the audio thread.
pub struct RawSink {
    pub writer: crate::audio::AudioOnly<RawWriter>,
    pub channels: usize,
}
impl BlockSink for RawSink {
    fn channels(&self) -> usize {
        self.channels
    }
    fn write(&self, end: u64, n: usize, fill: &mut FillFn) -> bool {
        self.writer.0.write_block(end, n, fill)
    }
}
