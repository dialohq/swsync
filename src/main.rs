mod client;
mod target;

use anyhow::{Result, bail};
use clap::Parser;
use std::path::PathBuf;
use target::TargetList;
use tracing::{Instrument, Level, info, span, warn};

#[derive(Parser, Debug)]
struct Args {
    #[arg(short, long)]
    config: PathBuf,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt().init();
    info!("Mig starting...");
    let args = Args::parse();
    let config = TargetList::new(args.config)?;

    let mut failures = 0;
    for target in config.targets.into_iter() {
        let addr = target.address.to_string();
        let span = span!(Level::INFO, "Updating", target = addr);
        match target.run().instrument(span).await {
            Ok(()) => info!(target = addr, "Successfully updated target"),
            Err(e) => {
                warn!(target = addr, error = %e, "Failed to update target");
                failures += 1;
            }
        }
    }

    if failures > 0 {
        bail!("{} target(s) failed", failures);
    }
    Ok(())
}
