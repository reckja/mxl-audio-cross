//! Stable ids. Every id is a UUIDv5 of the seed and a stable key (never a name).
use uuid::Uuid;

/// Namespace for all ids of this function container. Fixed forever, it is part of the id scheme.
const NAMESPACE: Uuid = Uuid::from_u128(0x6d786c2d_6175_6469_6f2d_63726f737321);

fn derive(seed: &str, kind: &str, key: &str) -> Uuid {
    Uuid::new_v5(&NAMESPACE, format!("{seed}/{kind}/{key}").as_bytes())
}

/// Id of the MXL domain this function writes to (default for `MXL_OUTPUT_DOMAIN_ID`).
pub fn output_domain(seed: &str) -> Uuid {
    derive(seed, "mxl-domain", "")
}
pub fn node(seed: &str) -> Uuid {
    derive(seed, "node", "")
}
pub fn device(seed: &str) -> Uuid {
    derive(seed, "device", "")
}
/// `key` is `model::Output.key`.
pub fn source(seed: &str, key: &str) -> Uuid {
    derive(seed, "source", key)
}
pub fn flow(seed: &str, key: &str) -> Uuid {
    derive(seed, "flow", key)
}
pub fn sender(seed: &str, key: &str) -> Uuid {
    derive(seed, "sender", key)
}
/// `key` is `model::Input.key`.
pub fn receiver(seed: &str, key: &str) -> Uuid {
    derive(seed, "receiver", key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_and_distinct() {
        assert_eq!(receiver("seed", "in1"), receiver("seed", "in1"));
        assert_ne!(receiver("seed", "in1"), receiver("seed2", "in1"));
        assert_ne!(receiver("seed", "in1"), sender("seed", "in1"));
        assert_ne!(source("seed", "o"), flow("seed", "o"));
        assert_ne!(node("seed"), device("seed"));
        assert_eq!(flow("seed", "o").get_version_num(), 5);
    }
}
