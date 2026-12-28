//! Reads the JSON-lines files the client writes when telemetry is switched on.

use serde_json::Value;
use std::{collections::BTreeMap, fs, io, path::Path};

pub fn report(dir: &Path) -> io::Result<()> {
    let mut runs = 0u32;
    let mut ends: BTreeMap<String, u32> = BTreeMap::new();
    let mut deaths: BTreeMap<String, u32> = BTreeMap::new();
    let mut boons: BTreeMap<String, u32> = BTreeMap::new();
    let mut notes = Vec::new();
    let mut frame_ms = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        for line in fs::read_to_string(&path)?.lines() {
            // A crash can cut the last line short. Skip it, keep the rest.
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            let text = |k: &str| v[k].as_str().unwrap_or("?").to_owned();
            match v["event"].as_str() {
                Some("run_start") => runs += 1,
                Some("run_end") => {
                    *ends.entry(format!("{} on floor {}", text("result"), v["depth"])).or_default() += 1;
                    if v["result"] == "Defeat" {
                        *deaths.entry(text("killer")).or_default() += 1;
                    }
                }
                Some("boon") => *boons.entry(text("name")).or_default() += 1,
                Some("feedback") => notes.push(text("text")),
                Some("performance") => frame_ms.extend(v["frame_ms"].as_f64()),
                _ => {}
            }
        }
    }
    println!("runs started: {runs}");
    for (title, table) in [("how runs end", &ends), ("killers", &deaths), ("boons picked", &boons)] {
        println!("\n{title}");
        let mut rows: Vec<_> = table.iter().collect();
        rows.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        rows.iter().take(12).for_each(|(k, n)| println!("  {n:>4}  {k}"));
    }
    if !frame_ms.is_empty() {
        println!("\naverage frame: {:.1} ms", frame_ms.iter().sum::<f64>() / frame_ms.len() as f64);
    }
    if !notes.is_empty() {
        println!("\nplayer notes");
        notes.iter().for_each(|n| println!("  - {n}"));
    }
    Ok(())
}
