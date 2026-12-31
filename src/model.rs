//! Persistent state. The JSON shape is the one the WebUI keeps in `localStorage` (docs/api.md),
//! so the UI can talk to the backend without a translation layer.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const NAME_MAX: usize = 24;
pub const CHANNELS_MAX: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    #[serde(default, rename = "usedKeys")]
    pub used_keys: Vec<String>,
    #[serde(default, rename = "usedSceneKeys")]
    pub used_scene_keys: Vec<String>,
    #[serde(default)]
    pub inputs: Vec<Input>,
    #[serde(default)]
    pub outputs: Vec<Output>,
    #[serde(default)]
    pub tags: Vec<Tag>,
    /// Scene key -> scene. Scenes keep the complete routing.
    #[serde(default)]
    pub scenes: BTreeMap<String, Scene>,
    #[serde(default, rename = "activeScene")]
    pub active_scene: Option<ActiveScene>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub label: String,
    /// Outputs only: the input channel that feeds this channel. `None` carries silence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<Src>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Src {
    #[serde(rename = "in")]
    pub input: String,
    pub ch: usize,
}

/// The NMOS side of an input (a receiver of this function).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Nmos {
    #[serde(default)]
    pub sink: String,
    /// Label of the sender the registry says is connected. Read from IS-04 (receiver `subscription`), never written by the UI.
    #[serde(default)]
    pub sender: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub own: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Input {
    pub key: String,
    pub name: String,
    /// The name follows the connected sender (its label, cut to `NAME_MAX`) until a user sets a name.
    #[serde(default)]
    pub name_auto: bool,
    #[serde(default)]
    pub note: String,
    #[serde(default = "online")]
    pub status: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub nmos: Nmos,
    pub channels: Vec<Channel>,
}

impl Input {
    /// Takes the label of the connected sender as the name while `name_auto` is set. True if the name changed.
    pub fn follow_sender(&mut self) -> bool {
        let sender = self.nmos.sender.trim();
        if !self.name_auto || sender.is_empty() {
            return false;
        }
        let n: String = sender.chars().take(NAME_MAX).collect();
        let changed = self.name != n;
        self.name = n;
        changed
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Output {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default = "online")]
    pub status: String,
    #[serde(default)]
    pub collapsed: bool,
    pub channels: Vec<Channel>,
}

fn online() -> String {
    "online".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tag {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub members: Vec<Member>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// `in` or `out`.
    pub k: String,
    pub key: String,
    pub ch: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    /// `"<output key>/<channel>"` -> `"<input key>/<channel>"`.
    pub map: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActiveScene {
    pub key: String,
    pub by: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StateError {
    Duplicate(String),
    Name(String),
    Channels(String),
    Route(String),
}
impl std::fmt::Display for StateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Duplicate(k) => write!(f, "duplicate key {k}"),
            Self::Name(k) => write!(f, "empty or too long name in {k}"),
            Self::Channels(k) => write!(f, "channel count of {k} must be 1..={CHANNELS_MAX}"),
            Self::Route(k) => write!(f, "route of {k} points to a channel that does not exist"),
        }
    }
}
impl std::error::Error for StateError {}

impl State {
    pub fn input(&self, key: &str) -> Option<&Input> {
        self.inputs.iter().find(|i| i.key == key)
    }

    /// Checks what the WebUI already guarantees, because the API is open to other clients (Sofie, scripts).
    pub fn validate(&self) -> Result<(), StateError> {
        let mut seen = std::collections::HashSet::new();
        let devs = self
            .inputs
            .iter()
            .map(|d| (&d.key, &d.name, d.channels.len()))
            .chain(
                self.outputs
                    .iter()
                    .map(|d| (&d.key, &d.name, d.channels.len())),
            );
        for (key, name, n) in devs {
            if !seen.insert(key.clone()) {
                return Err(StateError::Duplicate(key.clone()));
            }
            if name.trim().is_empty() || name.chars().count() > NAME_MAX {
                return Err(StateError::Name(key.clone()));
            }
            if n == 0 || n > CHANNELS_MAX {
                return Err(StateError::Channels(key.clone()));
            }
        }
        for o in &self.outputs {
            for (i, c) in o.channels.iter().enumerate() {
                if let Some(s) = &c.src {
                    if !self
                        .input(&s.input)
                        .is_some_and(|inp| s.ch < inp.channels.len())
                    {
                        return Err(StateError::Route(format!("{}/{}", o.key, i)));
                    }
                }
            }
        }
        Ok(())
    }

    /// Recall a scene. Channels that no longer exist are skipped; output channels that the scene does not hold become unrouted.
    pub fn recall(&mut self, key: &str, by: &str) -> bool {
        let Some(sc) = self.scenes.get(key).cloned() else {
            return false;
        };
        let inputs: BTreeMap<String, usize> = self
            .inputs
            .iter()
            .map(|i| (i.key.clone(), i.channels.len()))
            .collect();
        for o in &mut self.outputs {
            for (i, c) in o.channels.iter_mut().enumerate() {
                c.src = sc.map.get(&format!("{}/{}", o.key, i)).and_then(|v| {
                    let (k, ch) = v.rsplit_once('/')?;
                    let ch: usize = ch.parse().ok()?;
                    (*inputs.get(k)? > ch).then(|| Src {
                        input: k.to_string(),
                        ch,
                    })
                });
            }
        }
        self.active_scene = Some(ActiveScene {
            key: key.to_string(),
            by: by.to_string(),
        });
        true
    }
}

#[cfg(test)]
mod name_auto_tests {
    use super::*;

    fn input(auto: bool, sender: &str) -> Input {
        serde_json::from_value(serde_json::json!({
            "key": "a", "name": "Input 1", "name_auto": auto,
            "nmos": {"sender": sender, "state": "active"},
            "channels": [{"label": "L"}]
        }))
        .unwrap()
    }

    #[test]
    fn name_follows_the_sender_only_while_auto() {
        let mut i = input(true, "Studio A / Sender");
        assert!(i.follow_sender());
        assert_eq!(i.name, "Studio A / Sender");
        assert!(!i.follow_sender());
        let mut own = input(false, "Studio A / Sender");
        assert!(!own.follow_sender());
        assert_eq!(own.name, "Input 1");
    }

    #[test]
    fn long_sender_label_is_cut_and_no_sender_keeps_the_name() {
        let mut i = input(true, &"x".repeat(40));
        i.follow_sender();
        assert_eq!(i.name.chars().count(), NAME_MAX);
        let mut none = input(true, "");
        assert!(!none.follow_sender());
        assert_eq!(none.name, "Input 1");
    }

    #[test]
    fn old_state_without_the_field_keeps_its_name() {
        let i: Input = serde_json::from_value(serde_json::json!({
            "key": "a", "name": "Mic", "channels": [{"label": "1"}]
        }))
        .unwrap();
        assert!(!i.name_auto);
    }
}
