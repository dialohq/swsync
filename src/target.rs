use crate::client::RPCClient;
use anyhow::{Result, anyhow};
use serde::Deserialize;
use std::{
    fs,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    str::FromStr,
};
use tracing::{info, warn};
use url::Url;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub address: Ipv4Addr,
    pub port: u16,
    pub desired_config: PathBuf,
    pub patch: PathBuf,
}

impl Target {
    pub async fn run(&self) -> Result<()> {
        let url = Url::from_str(&format!(
            "http://{}:{}/command-api",
            self.address, self.port
        ))?;
        let client = RPCClient::new(url);
        let desired = fs::read_to_string(&self.desired_config)?;
        let target = self.address.to_string();
        info!("Comparing configs");
        match client.diff_configs(desired.clone()).await? {
            (_, 1.0) => {
                info!(target, "Config is up to date, skipping...");
                return Ok(());
            }
            (_, similarity) => {
                info!(
                    similarity = format!("{:.2}", similarity * 100.0),
                    target, "Configs differ, updating..."
                )
            }
        }

        let patch_cmds = self.read_patch()?;
        let changes = client.configure(&patch_cmds).await?;
        Self::summary(changes, &patch_cmds)?;

        match client.diff_configs(desired).await? {
            (_, 1.0) => {
                info!(target, "Successfully updated");
                return Ok(());
            }
            (diff, similarity) => {
                print!("{}", diff);
                info!(
                    similarity = format!("{:.2}", similarity * 100.0),
                    "Updated config differs from desired config"
                );
                Err(anyhow!("Updating config failed"))
            }
        }
    }

    fn summary<S: AsRef<str> + tracing::Value>(
        changes: serde_json::Value,
        commands: &[S],
    ) -> Result<()> {
        let result = changes["result"]
            .as_array()
            .ok_or_else(|| anyhow!("Field `result` missing or not an array"))?;

        if result.len() != commands.len() {
            return Err(anyhow!(
                "Got {} results for {} commands; refusing to report misaligned results",
                result.len(),
                commands.len()
            ));
        }

        let changes: Vec<Option<&serde_json::Value>> = result
            .iter()
            .map(|v| {
                let obj = v.as_object()?;
                if obj.is_empty() { None } else { Some(v) }
            })
            .collect();

        for (cmd, change) in commands.iter().zip(&changes) {
            match change {
                None => info!(cmd, msg = "ok", "result"),
                Some(v) => {
                    let error_code = v["errorCode"].as_i64().unwrap_or(-1);
                    let error_desc = v["errorDesc"].as_str().unwrap_or("");
                    let warnings = v["warnings"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|w| w.as_str().map(str::trim))
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default();
                    warn!(cmd, error_code, error_desc, warnings, "result");
                }
            }
        }
        Ok(())
    }
    fn read_patch(&self) -> Result<Vec<String>> {
        let patch = fs::read_to_string(&self.patch)?;
        let patch_cmds: Vec<String> = patch
            .lines()
            .map(str::trim)
            .filter(|line| line.len() > 0)
            .map(String::from)
            .collect();
        Ok(patch_cmds)
    }
}

#[derive(Deserialize)]
pub struct TargetList {
    pub targets: Vec<Target>,
}

impl TargetList {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let config_str = fs::read_to_string(path)?;
        let config: TargetList = serde_json::from_str(&config_str)?;
        Ok(config)
    }
}

