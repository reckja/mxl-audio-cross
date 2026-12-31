//! Registration API client (IS-04) and Query API reader.
use super::resources::{Kind, API_VERSION};
use super::SenderRef;
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;
use uuid::Uuid;

pub(crate) struct RegistryClient {
    http: reqwest::Client,
    reg: String,
    query: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Heartbeat {
    Ok,
    /// The registry does not know the node (restart, garbage collection). Register again.
    Unknown,
}

impl RegistryClient {
    pub fn new(registry: (&str, u16), query: Option<(&str, u16)>) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()?;
        // TODO_ HTTPS (needs a TLS feature of reqwest and certificates).
        Ok(Self {
            http,
            reg: format!(
                "http://{}:{}/x-nmos/registration/{API_VERSION}",
                registry.0, registry.1
            ),
            query: query.map(|(h, p)| format!("http://{h}:{p}/x-nmos/query/{API_VERSION}")),
        })
    }

    /// Register or update one resource. The registry answers 201 (new) or 200 (update).
    pub async fn post_resource(&self, kind: Kind, data: &Value) -> Result<()> {
        let r = self
            .http
            .post(format!("{}/resource", self.reg))
            .json(&json!({"type": kind.type_name(), "data": data}))
            .send()
            .await
            .context("registration request")?;
        let s = r.status();
        if s.as_u16() == 200 || s.as_u16() == 201 {
            Ok(())
        } else {
            bail!(
                "registry refused {} ({s}): {}",
                kind.type_name(),
                r.text().await.unwrap_or_default()
            )
        }
    }

    /// A missing resource (404) counts as deleted.
    pub async fn delete_resource(&self, kind: Kind, id: Uuid) -> Result<()> {
        let r = self
            .http
            .delete(format!("{}/resource/{}/{id}", self.reg, kind.plural()))
            .send()
            .await
            .context("delete request")?;
        let s = r.status();
        if s.is_success() || s.as_u16() == 404 {
            Ok(())
        } else {
            bail!("registry refused delete of {} ({s})", kind.type_name())
        }
    }

    pub async fn heartbeat(&self, node: Uuid) -> Result<Heartbeat> {
        let r = self
            .http
            .post(format!("{}/health/nodes/{node}", self.reg))
            .send()
            .await
            .context("heartbeat request")?;
        match r.status().as_u16() {
            200 => Ok(Heartbeat::Ok),
            404 => Ok(Heartbeat::Unknown),
            s => bail!("heartbeat answered {s}"),
        }
    }

    /// All receivers known to the Query API.
    pub async fn query_receivers(&self) -> Result<Vec<Value>> {
        let q = self.query.as_ref().context("no Query API configured")?;
        // TODO_ paging: follow the Link header when the registry has more than one page.
        let r = self
            .http
            .get(format!("{q}/receivers"))
            .send()
            .await
            .context("query receivers")?;
        if !r.status().is_success() {
            bail!("query receivers answered {}", r.status());
        }
        match r.json::<Value>().await? {
            Value::Array(a) => Ok(a),
            _ => bail!("query receivers did not return an array"),
        }
    }

    /// Label of a sender, or `None` if the registry does not know it.
    pub async fn query_sender_label(&self, id: Uuid) -> Result<Option<String>> {
        let q = self.query.as_ref().context("no Query API configured")?;
        let r = self
            .http
            .get(format!("{q}/senders/{id}"))
            .send()
            .await
            .context("query sender")?;
        if r.status().as_u16() == 404 {
            return Ok(None);
        }
        if !r.status().is_success() {
            bail!("query sender answered {}", r.status());
        }
        let v: Value = r.json().await?;
        Ok(v.get("label").and_then(Value::as_str).map(str::to_string))
    }

    /// For each own receiver (receiver id -> input key): the sender the registry reports as connected.
    pub async fn fetch_subscriptions(
        &self,
        own: &HashMap<Uuid, String>,
    ) -> Result<BTreeMap<String, SenderRef>> {
        let parse = |v: &Value| v.as_str().and_then(|s| Uuid::parse_str(s).ok());
        let mut out = BTreeMap::new();
        let mut labels: HashMap<Uuid, String> = HashMap::new();
        for r in self.query_receivers().await? {
            let Some(key) = parse(&r["id"]).and_then(|id| own.get(&id)) else {
                continue;
            };
            let Some(sid) = parse(&r["subscription"]["sender_id"]) else {
                continue;
            };
            let label = match labels.get(&sid) {
                Some(l) => l.clone(),
                None => {
                    let l = match self.query_sender_label(sid).await {
                        Ok(Some(l)) => l,
                        Ok(None) => sid.to_string(),
                        Err(e) => {
                            tracing::warn!("nmos sender lookup: {e:#}");
                            sid.to_string()
                        }
                    };
                    labels.insert(sid, l.clone());
                    l
                }
            };
            out.insert(key.clone(), SenderRef { id: sid, label });
        }
        Ok(out)
    }
}
