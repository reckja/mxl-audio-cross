//! Configuration from environment variables.
use anyhow::{bail, Context, Result};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};

/// Default node/connection API port.
/// TODO_ confirm the default with the owner (3212 is the nmos-cpp node port).
pub const DEFAULT_PORT: u16 = 3212;
/// Default registry port when only an address is given.
/// TODO_ confirm with the owner.
pub const DEFAULT_REGISTRY_PORT: u16 = 80;

#[derive(Clone, Debug)]
pub struct NmosConfig {
    /// Seed string for all UUIDv5 ids (`NMOS_SEED`).
    pub seed: String,
    /// Own IP literal for hrefs and endpoints (`NMOS_HOST_ADDRESS`).
    pub host: IpAddr,
    /// Port of the Node API and Connection API (`NMOS_PORT`).
    pub port: u16,
    /// Registration API (host, port). `None`: no registry, the node works locally.
    pub registry: Option<(String, u16)>,
    /// Query API (host, port). Defaults to registry address and port + 1.
    pub query: Option<(String, u16)>,
    /// DNS-SD is not implemented. Kept so the setting is visible (`NMOS_DNS_SD`, default false).
    pub dns_sd: bool,
    /// Value of the transport parameter `mxl_domain_id` of the senders.
    /// TODO_ name of the env variable and the real source (MXL domain path?) are not decided.
    pub mxl_domain_id: Option<String>,
    pub node_label: String,
}

impl NmosConfig {
    /// A local-only config (no registry). Handy for tests and examples.
    pub fn local(seed: &str, host: IpAddr, port: u16) -> Self {
        Self {
            seed: seed.to_string(),
            host,
            port,
            registry: None,
            query: None,
            dns_sd: false,
            mxl_domain_id: None,
            node_label: "MXL Audio Cross".to_string(),
        }
    }

    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub(crate) fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let nonempty = |k: &str| {
            get(k)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let seed = nonempty("NMOS_SEED").context("NMOS_SEED is required (stable ids)")?;
        let host = match nonempty("NMOS_HOST_ADDRESS") {
            Some(h) => h
                .parse::<IpAddr>()
                .with_context(|| format!("NMOS_HOST_ADDRESS must be an IP literal, got {h}"))?,
            None => default_host()?,
        };
        let port = port_var(&nonempty, "NMOS_PORT")?.unwrap_or(DEFAULT_PORT);
        let dns_sd = match nonempty("NMOS_DNS_SD").as_deref() {
            None | Some("false") | Some("0") => false,
            Some("true") | Some("1") => true,
            Some(o) => bail!("NMOS_DNS_SD must be true or false, got {o}"),
        };
        if dns_sd {
            // TODO_ DNS-SD discovery (mDNS) is not implemented.
            tracing::warn!("NMOS_DNS_SD=true is not supported yet, using NMOS_REGISTRY_* only");
        }
        let registry = nonempty("NMOS_REGISTRY_ADDRESS")
            .map(|a| {
                Ok::<_, anyhow::Error>((
                    a,
                    port_var(&nonempty, "NMOS_REGISTRY_PORT")?.unwrap_or(DEFAULT_REGISTRY_PORT),
                ))
            })
            .transpose()?;
        let query = match nonempty("NMOS_QUERY_ADDRESS") {
            Some(a) => {
                let p = match port_var(&nonempty, "NMOS_QUERY_PORT")? {
                    Some(p) => p,
                    None => registry
                        .as_ref()
                        .map(|r| r.1.saturating_add(1))
                        .context("NMOS_QUERY_PORT is required without NMOS_REGISTRY_PORT")?,
                };
                Some((a, p))
            }
            None => registry.as_ref().map(|(a, p)| {
                (
                    a.clone(),
                    port_var(&nonempty, "NMOS_QUERY_PORT")
                        .ok()
                        .flatten()
                        .unwrap_or(p.saturating_add(1)),
                )
            }),
        };
        Ok(Self {
            seed,
            host,
            port,
            registry,
            query,
            dns_sd,
            // TODO_ confirm the env name.
            mxl_domain_id: nonempty("NMOS_MXL_DOMAIN_ID"),
            node_label: nonempty("NMOS_LABEL").unwrap_or_else(|| "MXL Audio Cross".to_string()),
        })
    }

    /// `host` as used in a URL (IPv6 in brackets).
    pub fn host_url(&self) -> String {
        match self.host {
            IpAddr::V4(a) => a.to_string(),
            IpAddr::V6(a) => format!("[{a}]"),
        }
    }
}

fn port_var(get: &impl Fn(&str) -> Option<String>, key: &str) -> Result<Option<u16>> {
    get(key)
        .map(|v| {
            v.parse::<u16>()
                .with_context(|| format!("{key} must be a port number, got {v}"))
        })
        .transpose()
}

/// First non-loopback IPv4 of the default route. No packet is sent (UDP connect only).
fn default_host() -> Result<IpAddr> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .context("cannot find a host address, set NMOS_HOST_ADDRESS")?;
    sock.connect((Ipv4Addr::new(192, 0, 2, 1), 9))
        .context("no route, set NMOS_HOST_ADDRESS")?;
    let ip = sock.local_addr()?.ip();
    if ip.is_loopback() || ip.is_unspecified() {
        bail!("no non-loopback IPv4 found, set NMOS_HOST_ADDRESS");
    }
    Ok(ip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn cfg(pairs: &[(&str, &str)]) -> Result<NmosConfig> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        NmosConfig::from_lookup(|k| m.get(k).cloned())
    }

    #[test]
    fn seed_is_required() {
        assert!(cfg(&[("NMOS_HOST_ADDRESS", "192.0.2.10")]).is_err());
    }

    #[test]
    fn registry_defaults() {
        let c = cfg(&[
            ("NMOS_SEED", "s"),
            ("NMOS_HOST_ADDRESS", "192.0.2.10"),
            ("NMOS_REGISTRY_ADDRESS", "192.0.2.20"),
            ("NMOS_REGISTRY_PORT", "3210"),
        ])
        .unwrap();
        assert_eq!(c.registry, Some(("192.0.2.20".into(), 3210)));
        assert_eq!(c.query, Some(("192.0.2.20".into(), 3211)));
        assert!(!c.dns_sd);
        assert_eq!(c.port, DEFAULT_PORT);
    }

    #[test]
    fn no_registry_by_default() {
        let c = cfg(&[("NMOS_SEED", "s"), ("NMOS_HOST_ADDRESS", "192.0.2.10")]).unwrap();
        assert!(c.registry.is_none() && c.query.is_none());
    }

    #[test]
    fn host_must_be_ip_literal() {
        assert!(cfg(&[
            ("NMOS_SEED", "s"),
            ("NMOS_HOST_ADDRESS", "node.example.com")
        ])
        .is_err());
    }

    #[test]
    fn explicit_query_address() {
        let c = cfg(&[
            ("NMOS_SEED", "s"),
            ("NMOS_HOST_ADDRESS", "192.0.2.10"),
            ("NMOS_REGISTRY_ADDRESS", "192.0.2.20"),
            ("NMOS_REGISTRY_PORT", "80"),
            ("NMOS_QUERY_ADDRESS", "192.0.2.21"),
        ])
        .unwrap();
        assert_eq!(c.query, Some(("192.0.2.21".into(), 81)));
    }
}
