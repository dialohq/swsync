use anyhow::{Result, anyhow, bail};
use similar::TextDiff;
use tracing::info;
use url::Url;

pub struct RPCClient {
    url: Url,
    client: reqwest::Client,
}

impl RPCClient {
    pub fn new(url: Url) -> Self {
        RPCClient {
            url: url,
            client: reqwest::Client::new(),
        }
    }
    async fn exec(&self, commands: &Vec<&str>) -> Result<serde_json::Value> {
        let body = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "executeCmds",
            "params": [{
                "cmds": commands,
                "format": "text",
                "version": 1
            }],
            "id": 1
        });
        let response = self
            .client
            .post(self.url.clone())
            .json(&body)
            .send()
            .await?;
        if !response.status().is_success() {
            bail!("unexpected HTTP status: {}", response.status());
        }
        let json: serde_json::Value = response.json().await?;
        info!(response = %json, "raw RPC response");
        Ok(json)
    }
    pub async fn configure<S: AsRef<str>>(&self, commands: &[S]) -> Result<serde_json::Value> {
        let mut payload = vec!["configure terminal"];
        payload.extend(commands.iter().map(AsRef::as_ref));
        self.exec(&payload).await
    }
    pub async fn read_config(&self) -> Result<String> {
        let r = self.exec(&vec!["show running-config"]).await?;
        let arr = r["result"]
            .as_array()
            .ok_or_else(|| anyhow!("Malformed output: result is not an array"))?;
        let sources = arr
            .iter()
            .map(|val| {
                val["sourceDetails"]
                    .as_str()
                    .ok_or_else(|| anyhow!("Malformed output: sourceDetails is not a string"))
            })
            .collect::<Result<Vec<&str>>>()?;
        let config = sources
            .iter()
            .flat_map(|s| s.lines().skip_while(|line| !line.contains("version")))
            .collect::<Vec<&str>>()
            .join("\n");
        Ok(config)
    }

    pub async fn diff_configs(&self, desired: String) -> Result<(String, f32)> {
        let config = self.read_config().await?;
        let desired = desired.trim_end().to_string();
        let config = config.trim_end().to_string();
        let diff = TextDiff::from_lines(&config, &desired);
        Ok((
            format!("{}", diff.unified_diff().context_radius(5)),
            diff.ratio(),
        ))
    }
}
