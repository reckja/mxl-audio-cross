//! Settings of the real MXL integration (platform contract V2, V12), from environment variables.
//! A bad value is a configuration error: the caller exits with code 78 (like `config.rs`).
use crate::nmos::ids;
use anyhow::{anyhow, bail, Context, Result};
use std::path::PathBuf;
use uuid::Uuid;

pub const SAMPLE_RATE: u32 = 48_000;
pub const DEFAULT_COMMIT_SAMPLES: usize = 240;
pub const DEFAULT_HISTORY_NS: u64 = 200_000_000;
/// Highest real-time priority we ask for (`PLAYER_RT_PRIORITY`).
pub const RT_PRIORITY_MAX: u8 = 49;

#[derive(Clone, Debug)]
pub struct MxlConfig {
    /// `MXL_ENABLED`: use the real libmxl. Default off: the mock runs and the container starts without libmxl.
    pub enabled: bool,
    /// `MXL_LIB_PATH`: file name or path of libmxl. Default `libmxl.so` (found through `LD_LIBRARY_PATH`).
    pub lib_path: PathBuf,
    /// `MXL_DOMAIN_SCAN_PATH`: the directory with the MXL domains of the platform. Inputs are read from here, never written.
    pub scan_path: PathBuf,
    /// `MXL_OUTPUT_DOMAIN_DIR`: the domain directory this function writes its flows to. Required when MXL is on.
    pub output_dir: PathBuf,
    /// `MXL_OUTPUT_DOMAIN_ID`: id in `domain_def.json` of the output domain. Default: UUIDv5 from `NMOS_SEED`.
    pub output_domain_id: Uuid,
    /// `MXL_HISTORY_DURATION_NS`: ring buffer depth of the output domain.
    pub history_ns: u64,
    /// `MXL_CLEANUP_ON_EXIT`: remove the own domain on exit.
    pub cleanup_on_exit: bool,
    /// `MXL_COMMIT_SAMPLES`: block size of the audio thread (and `maxCommitBatchSizeHint` of the output flows).
    pub commit_samples: usize,
    /// `MXL_LATENCY_SAMPLES` (not in the platform contract, `TODO_` confirm): how long after the end of a block the audio
    /// thread reads it. Default: one block. Raised automatically to the commit size of the slowest attached input.
    pub latency_samples: usize,
    /// `PLAYER_RT_PRIORITY`: `SCHED_FIFO` priority of the audio thread (1 to 49). `None`: normal scheduling.
    pub rt_priority: Option<u8>,
    /// `NMOS_SEED`, for the flow, source and device ids (same ids as the NMOS side).
    pub seed: String,
    /// `NMOS_LABEL`, used in the group hint tag of the output flows.
    pub node_label: String,
}

impl MxlConfig {
    pub fn from_env(seed: &str) -> Result<Self> {
        Self::from_lookup(|k| std::env::var(k).ok(), seed)
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>, seed: &str) -> Result<Self> {
        let var = |k: &str| {
            get(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let flag = |k: &str| -> Result<bool> {
            match var(k).as_deref() {
                None | Some("false") | Some("0") => Ok(false),
                Some("true") | Some("1") => Ok(true),
                Some(o) => bail!("{k} must be true or false, got {o}"),
            }
        };
        let num = |k: &str| -> Result<Option<u64>> {
            var(k)
                .map(|v| {
                    v.parse::<u64>()
                        .with_context(|| format!("{k} must be a whole number"))
                })
                .transpose()
        };
        let enabled = flag("MXL_ENABLED")?;
        let history_ns = num("MXL_HISTORY_DURATION_NS")?.unwrap_or(DEFAULT_HISTORY_NS);
        // The ring holds `history` and a block may use half of it; keep at least 10 ms.
        if !(10_000_000..=10_000_000_000).contains(&history_ns) {
            bail!("MXL_HISTORY_DURATION_NS must be between 10000000 and 10000000000");
        }
        let max_block = (history_ns * u64::from(SAMPLE_RATE) / 1_000_000_000 / 4) as usize;
        let commit_samples =
            num("MXL_COMMIT_SAMPLES")?.map_or(DEFAULT_COMMIT_SAMPLES, |v| v as usize);
        if commit_samples < 16 || commit_samples > max_block {
            bail!(
                "MXL_COMMIT_SAMPLES must be between 16 and {max_block} (a quarter of the history)"
            );
        }
        let latency_samples = num("MXL_LATENCY_SAMPLES")?.map_or(commit_samples, |v| v as usize);
        if latency_samples > max_block {
            bail!("MXL_LATENCY_SAMPLES must be at most {max_block}");
        }
        let rt_priority = match num("PLAYER_RT_PRIORITY")? {
            None | Some(0) => None,
            Some(p) if p <= u64::from(RT_PRIORITY_MAX) => Some(p as u8),
            Some(p) => bail!("PLAYER_RT_PRIORITY must be 0 to {RT_PRIORITY_MAX}, got {p}"),
        };
        let output_domain_id = match var("MXL_OUTPUT_DOMAIN_ID") {
            Some(v) => Uuid::parse_str(&v).context("MXL_OUTPUT_DOMAIN_ID must be a UUID")?,
            None => ids::output_domain(seed),
        };
        let output_dir = match var("MXL_OUTPUT_DOMAIN_DIR") {
            Some(v) => PathBuf::from(v),
            // TODO_: the platform gives no default for the output domain directory.
            None if enabled => {
                return Err(anyhow!(
                    "MXL_OUTPUT_DOMAIN_DIR is required when MXL_ENABLED=true (no default, TODO_)"
                ))
            }
            None => PathBuf::new(),
        };
        Ok(Self {
            enabled,
            lib_path: var("MXL_LIB_PATH").map_or_else(|| "libmxl.so".into(), PathBuf::from),
            scan_path: var("MXL_DOMAIN_SCAN_PATH")
                .map_or_else(|| "/Volumes/mxl".into(), PathBuf::from),
            output_dir,
            output_domain_id,
            history_ns,
            cleanup_on_exit: flag("MXL_CLEANUP_ON_EXIT")?,
            commit_samples,
            latency_samples,
            rt_priority,
            seed: seed.to_string(),
            node_label: var("NMOS_LABEL").unwrap_or_else(|| "MXL Audio Cross".into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(pairs: &[(&str, &str)]) -> Result<MxlConfig> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        MxlConfig::from_lookup(
            |k| pairs.iter().find(|(a, _)| a == k).map(|(_, b)| b.clone()),
            "seed",
        )
    }

    #[test]
    fn defaults_with_mxl_off() {
        let c = cfg(&[]).unwrap();
        assert!(!c.enabled && !c.cleanup_on_exit);
        assert_eq!(c.scan_path, PathBuf::from("/Volumes/mxl"));
        assert_eq!(c.history_ns, 200_000_000);
        assert_eq!((c.commit_samples, c.latency_samples), (240, 240));
        assert_eq!(c.rt_priority, None);
        assert_eq!(c.output_domain_id, ids::output_domain("seed"));
    }

    #[test]
    fn output_dir_is_required_when_enabled() {
        assert!(cfg(&[("MXL_ENABLED", "true")]).is_err());
        let c = cfg(&[
            ("MXL_ENABLED", "true"),
            ("MXL_OUTPUT_DOMAIN_DIR", "/dev/shm/x"),
        ])
        .unwrap();
        assert_eq!(c.output_dir, PathBuf::from("/dev/shm/x"));
    }

    #[test]
    fn bad_values_are_errors() {
        for (k, v) in [
            ("MXL_ENABLED", "yes"),
            ("MXL_CLEANUP_ON_EXIT", "2"),
            ("MXL_HISTORY_DURATION_NS", "abc"),
            ("MXL_HISTORY_DURATION_NS", "1"),
            ("MXL_COMMIT_SAMPLES", "4"),
            ("MXL_COMMIT_SAMPLES", "100000"),
            ("MXL_LATENCY_SAMPLES", "100000"),
            ("PLAYER_RT_PRIORITY", "50"),
            ("PLAYER_RT_PRIORITY", "-1"),
            ("MXL_OUTPUT_DOMAIN_ID", "not-a-uuid"),
        ] {
            assert!(cfg(&[(k, v)]).is_err(), "{k}={v} must fail");
        }
        assert_eq!(
            cfg(&[("PLAYER_RT_PRIORITY", "49")]).unwrap().rt_priority,
            Some(49)
        );
        assert_eq!(
            cfg(&[("PLAYER_RT_PRIORITY", "0")]).unwrap().rt_priority,
            None
        );
    }
}
