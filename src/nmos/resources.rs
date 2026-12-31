//! Builds the IS-04 resources from the model state. Pure functions, no I/O.
use super::config::NmosConfig;
use super::ids;
use crate::model::State;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use uuid::Uuid;

pub const API_VERSION: &str = "v1.3";
pub const CONNECTION_VERSION: &str = "v1.1";
pub const FORMAT_AUDIO: &str = "urn:x-nmos:format:audio";
/// TODO_ confirm the BCP-007-03 transport URN for MXL.
pub const TRANSPORT_MXL: &str = "urn:x-nmos:transport:mxl";
/// TODO_ confirm the media type of MXL audio flows.
pub const MEDIA_TYPE: &str = "audio/float32";
/// TODO_ confirm bit depth and make the sample rate configurable.
pub const BIT_DEPTH: u32 = 32;
pub const SAMPLE_RATE_HZ: u32 = 48_000;
pub const CLOCK_NAME: &str = "clk0";

/// Resource kinds in registration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Node,
    Device,
    Source,
    Flow,
    Sender,
    Receiver,
}

impl Kind {
    pub fn type_name(self) -> &'static str {
        match self {
            Kind::Node => "node",
            Kind::Device => "device",
            Kind::Source => "source",
            Kind::Flow => "flow",
            Kind::Sender => "sender",
            Kind::Receiver => "receiver",
        }
    }
    pub fn plural(self) -> &'static str {
        match self {
            Kind::Node => "nodes",
            Kind::Device => "devices",
            Kind::Source => "sources",
            Kind::Flow => "flows",
            Kind::Sender => "senders",
            Kind::Receiver => "receivers",
        }
    }
}

/// Subscription facts that come from IS-05 activations.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SenderSub {
    pub receiver_id: Option<Uuid>,
    pub active: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReceiverSub {
    pub sender_id: Option<Uuid>,
    pub active: bool,
}

pub struct Spec {
    pub id: Uuid,
    pub kind: Kind,
    /// Model key (empty for node and device).
    pub key: String,
    /// Resource without `version`.
    pub body: Value,
}

pub fn build(
    cfg: &NmosConfig,
    state: &State,
    senders: &BTreeMap<Uuid, SenderSub>,
    receivers: &BTreeMap<Uuid, ReceiverSub>,
) -> Vec<Spec> {
    let seed = cfg.seed.as_str();
    let node_id = ids::node(seed);
    let dev_id = ids::device(seed);
    let host = cfg.host_url();
    let sender_ids: Vec<String> = state
        .outputs
        .iter()
        .map(|o| ids::sender(seed, &o.key).to_string())
        .collect();
    let receiver_ids: Vec<String> = state
        .inputs
        .iter()
        .map(|i| ids::receiver(seed, &i.key).to_string())
        .collect();
    let mut out = Vec::new();
    let mut push = |id: Uuid, kind: Kind, key: &str, body: Value| {
        out.push(Spec {
            id,
            kind,
            key: key.to_string(),
            body,
        })
    };

    push(
        node_id,
        Kind::Node,
        "",
        json!({
            "id": node_id,
            "label": cfg.node_label,
            "description": "MXL Audio Cross",
            "tags": {},
            "href": format!("http://{host}:{}/", cfg.port),
            "caps": {},
            "api": {
                "versions": [API_VERSION],
                "endpoints": [{"host": cfg.host.to_string(), "port": cfg.port, "protocol": "http", "authorization": false}]
            },
            "services": [],
            "clocks": [{"name": CLOCK_NAME, "ref_type": "internal"}],
            // TODO_ interfaces need chassis_id and port_id of a real network interface.
            "interfaces": []
        }),
    );
    push(
        dev_id,
        Kind::Device,
        "",
        json!({
            "id": dev_id,
            "label": cfg.node_label,
            "description": "",
            "tags": {},
            "type": "urn:x-nmos:device:generic",
            "node_id": node_id,
            "senders": sender_ids,
            "receivers": receiver_ids,
            "controls": [{
                "href": format!("http://{host}:{}/x-nmos/connection/{CONNECTION_VERSION}/", cfg.port),
                "type": format!("urn:x-nmos:control:sr-ctrl/{CONNECTION_VERSION}"),
                "authorization": false
            }]
        }),
    );
    for o in &state.outputs {
        let (src, flow, snd) = (
            ids::source(seed, &o.key),
            ids::flow(seed, &o.key),
            ids::sender(seed, &o.key),
        );
        let channels: Vec<Value> = o
            .channels
            .iter()
            .map(|c| json!({"label": c.label}))
            .collect();
        push(
            src,
            Kind::Source,
            &o.key,
            json!({
                "id": src, "label": o.name, "description": "", "tags": {}, "caps": {},
                "format": FORMAT_AUDIO, "clock_name": CLOCK_NAME, "device_id": dev_id,
                "parents": [], "channels": channels
            }),
        );
        push(
            flow,
            Kind::Flow,
            &o.key,
            json!({
                "id": flow, "label": o.name, "description": "", "tags": {},
                "format": FORMAT_AUDIO, "source_id": src, "device_id": dev_id, "parents": [],
                "sample_rate": {"numerator": SAMPLE_RATE_HZ, "denominator": 1},
                "media_type": MEDIA_TYPE, "bit_depth": BIT_DEPTH
            }),
        );
        let sub = senders.get(&snd).cloned().unwrap_or_default();
        push(
            snd,
            Kind::Sender,
            &o.key,
            json!({
                "id": snd, "label": format!("{} / Sender", o.name), "description": "", "tags": {},
                "flow_id": flow, "transport": TRANSPORT_MXL, "device_id": dev_id,
                "manifest_href": null, "interface_bindings": [],
                "subscription": {"receiver_id": sub.receiver_id, "active": sub.active}
            }),
        );
    }
    for i in &state.inputs {
        let rcv = ids::receiver(seed, &i.key);
        let sub = receivers.get(&rcv).cloned().unwrap_or_default();
        let label = if i.nmos.sink.trim().is_empty() {
            format!("{} / Receiver", i.name)
        } else {
            i.nmos.sink.clone()
        };
        push(
            rcv,
            Kind::Receiver,
            &i.key,
            json!({
                "id": rcv, "label": label, "description": "", "tags": {}, "device_id": dev_id,
                "format": FORMAT_AUDIO, "transport": TRANSPORT_MXL, "interface_bindings": [],
                // Channel count constraint in the style of BCP-004-01.
                "caps": {
                    "media_types": [MEDIA_TYPE],
                    "constraint_sets": [{"urn:x-nmos:cap:format:channel_count": {"enum": [i.channels.len()]}}]
                },
                "subscription": {"sender_id": sub.sender_id, "active": sub.active}
            }),
        );
    }
    out
}

#[cfg(test)]
pub(crate) fn test_state() -> State {
    use crate::model::{Channel, Input, Nmos, Output};
    let ch = |n: usize| {
        (0..n)
            .map(|i| Channel {
                label: format!("Ch {}", i + 1),
                src: None,
            })
            .collect::<Vec<_>>()
    };
    State {
        inputs: vec![Input {
            key: "in-a".into(),
            name: "Studio".into(),
            name_auto: false,
            note: String::new(),
            status: "online".into(),
            collapsed: false,
            nmos: Nmos {
                sink: "Studio / Receiver".into(),
                ..Default::default()
            },
            channels: ch(2),
        }],
        outputs: vec![Output {
            key: "out-a".into(),
            name: "Main".into(),
            note: String::new(),
            status: "online".into(),
            collapsed: false,
            channels: ch(2),
        }],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specs(state: &State) -> Vec<Spec> {
        build(
            &NmosConfig::local("seed", "192.0.2.10".parse().unwrap(), 3212),
            state,
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
    }
    fn has(v: &Value, keys: &[&str]) {
        for k in keys {
            assert!(v.get(k).is_some(), "missing {k} in {v}");
        }
    }

    #[test]
    fn required_is04_fields() {
        let s = specs(&test_state());
        let kinds: Vec<Kind> = s.iter().map(|x| x.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Node,
                Kind::Device,
                Kind::Source,
                Kind::Flow,
                Kind::Sender,
                Kind::Receiver
            ]
        );
        for sp in &s {
            has(&sp.body, &["id", "label", "description", "tags"]);
            match sp.kind {
                Kind::Node => has(
                    &sp.body,
                    &["href", "caps", "api", "services", "clocks", "interfaces"],
                ),
                Kind::Device => has(
                    &sp.body,
                    &["type", "node_id", "senders", "receivers", "controls"],
                ),
                Kind::Source => has(
                    &sp.body,
                    &[
                        "caps",
                        "format",
                        "clock_name",
                        "device_id",
                        "parents",
                        "channels",
                    ],
                ),
                Kind::Flow => has(
                    &sp.body,
                    &[
                        "format",
                        "source_id",
                        "parents",
                        "sample_rate",
                        "media_type",
                        "bit_depth",
                    ],
                ),
                Kind::Sender => has(
                    &sp.body,
                    &[
                        "flow_id",
                        "transport",
                        "device_id",
                        "manifest_href",
                        "interface_bindings",
                        "subscription",
                    ],
                ),
                Kind::Receiver => has(
                    &sp.body,
                    &[
                        "device_id",
                        "format",
                        "caps",
                        "transport",
                        "interface_bindings",
                        "subscription",
                    ],
                ),
            }
        }
    }

    #[test]
    fn only_ip_literals() {
        let s = specs(&test_state());
        let text = serde_json::to_string(&s.iter().map(|x| &x.body).collect::<Vec<_>>()).unwrap();
        assert!(text.contains("http://192.0.2.10:3212/"));
        assert!(!text.contains("localhost"));
    }

    #[test]
    fn labels_and_channel_caps() {
        let mut st = test_state();
        let s = specs(&st);
        let rcv = s.iter().find(|x| x.kind == Kind::Receiver).unwrap();
        assert_eq!(rcv.body["label"], "Studio / Receiver");
        assert_eq!(
            rcv.body["caps"]["constraint_sets"][0]["urn:x-nmos:cap:format:channel_count"]["enum"]
                [0],
            2
        );
        let snd = s.iter().find(|x| x.kind == Kind::Sender).unwrap();
        assert_eq!(snd.body["label"], "Main / Sender");
        st.inputs[0].nmos.sink.clear();
        st.inputs[0].channels.pop();
        let s = specs(&st);
        let rcv = s.iter().find(|x| x.kind == Kind::Receiver).unwrap();
        assert_eq!(rcv.body["label"], "Studio / Receiver");
        assert_eq!(
            rcv.body["caps"]["constraint_sets"][0]["urn:x-nmos:cap:format:channel_count"]["enum"]
                [0],
            1
        );
    }

    #[test]
    fn ids_survive_rename_and_channel_change() {
        let mut st = test_state();
        let before: Vec<(Uuid, Kind)> = specs(&st).iter().map(|x| (x.id, x.kind)).collect();
        // Golden: the same seed and config give the same ids again.
        assert_eq!(
            before,
            specs(&test_state())
                .iter()
                .map(|x| (x.id, x.kind))
                .collect::<Vec<_>>()
        );
        st.inputs[0].name = "Renamed".into();
        st.outputs[0].name = "Renamed".into();
        st.outputs[0].channels.pop();
        let c = st.inputs[0].channels[0].clone();
        st.inputs[0].channels.push(c);
        let after: Vec<(Uuid, Kind)> = specs(&st).iter().map(|x| (x.id, x.kind)).collect();
        assert_eq!(before, after);
    }
}
