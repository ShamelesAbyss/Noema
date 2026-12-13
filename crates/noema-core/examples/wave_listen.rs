//! Offline onset-window assay for little-endian, signed 16-bit mono samples.
use noema_core::wave_language::decode_windows;
use std::{ffi::OsStr, io::Read};

fn load(path: &OsStr, rate: u32) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    let max = (rate * 120 / 1000 * 2) as usize;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > max || !bytes.len().is_multiple_of(2) {
        return Err("each file must contain one s16le window, at most 120 ms".into());
    }
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| f32::from(i16::from_le_bytes([p[0], p[1]])) / 32768.)
        .collect())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let rate: u32 = args
        .next()
        .ok_or("usage: wave_listen RATE NOTE1.pcm NOTE2.pcm NOTE3.pcm")?
        .to_str()
        .ok_or("invalid rate")?
        .parse()?;
    if !(8000..=96000).contains(&rate) {
        return Err("sample rate outside 8000–96000 Hz".into());
    }
    let mut windows = [Vec::new(), Vec::new(), Vec::new()];
    for w in &mut windows {
        *w = load(&args.next().ok_or("supply three note windows")?, rate)?;
    }
    if args.next().is_some() {
        return Err("supply only three note windows".into());
    }
    let result = match decode_windows(windows.each_ref().map(Vec::as_slice), rate) {
        Some(hit) => {
            serde_json::json!({"cue":hit.cue.label(),"frequencies_hz":hit.frequencies_hz,"concentration":hit.concentration})
        }
        None => serde_json::json!({"cue":null}),
    };
    println!("{result}");
    Ok(())
}
