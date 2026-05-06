mod client;

use anyhow::{Result, anyhow};
use clap::Parser;
use client::RPCClient;
use serde::Deserialize;
use std::{
    fs,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    process::exit,
    str::FromStr,
};
use tracing::{Instrument, Level, info, span, warn};
use url::Url;

fn read_patch(path: &Path) -> Result<Vec<String>> {
    let patch = fs::read_to_string(path)?;
    let patch_cmds: Vec<String> = patch
        .lines()
        .map(str::trim)
        .filter(|line| line.len() > 0)
        .map(String::from)
        .collect();
    Ok(patch_cmds)
}

fn summary<S: AsRef<str> + tracing::Value>(
    changes: serde_json::Value,
    commands: &[S],
) -> Result<()> {
    let result = changes["result"]
        .as_array()
        .ok_or_else(|| anyhow!("Field `result` missing or not an array"))?;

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

#[derive(Parser, Debug)]
struct Args {
    #[arg(short, long)]
    config: PathBuf,
}

#[derive(Deserialize)]
struct Target {
    address: Ipv4Addr,
    port: u16,
    desired_config: PathBuf,
    patch: PathBuf,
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
        match client.diff_configs(desired).await? {
            1.0 => {
                info!(target, "Config is up to date, skipping...");
                exit(0)
            }
            similarity => {
                info!(
                    similarity = format!("{:.2}", similarity * 100.0),
                    target, "Configs differ, updating..."
                )
            }
        }

        let patch_cmds = read_patch(&self.patch)?;
        let changes = client.configure(&patch_cmds).await?;
        summary(changes, &patch_cmds)?;
        Ok(())
    }
}

#[derive(Deserialize)]
struct Config {
    targets: Vec<Target>,
}

impl Config {
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self> {
        let config_str = fs::read_to_string(path)?;
        let config: Config = serde_json::from_str(&config_str)?;
        Ok(config)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    info!("Mig starting...");
    tracing_subscriber::fmt().init();
    let args = Args::parse();
    let config = Config::new(args.config)?;

    for target in config.targets.into_iter() {
        let span = span!(Level::INFO, "Updating", target = target.address.to_string());
        target.run().instrument(span).await?;
        info!(
            target = target.address.to_string(),
            "Successfully updated target"
        )
    }

    Ok(())
}
