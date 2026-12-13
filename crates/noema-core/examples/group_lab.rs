//! Headless paired-ablation experiment. JSON input (optional), JSON report on stdout.
use noema_core::group_lab::{self, GroupConfig};
use std::io::Read;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let config = if let Some(path) = args.next() {
        if args.next().is_some() {
            return Err("usage: group_lab [configuration.json]".into());
        }
        let mut data = Vec::new();
        std::fs::File::open(path)?
            .take(4097)
            .read_to_end(&mut data)?;
        if data.len() > 4096 {
            return Err("configuration exceeds 4096 bytes".into());
        }
        serde_json::from_slice::<GroupConfig>(&data)?
    } else {
        GroupConfig::default()
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&group_lab::run(config)?)?
    );
    Ok(())
}
