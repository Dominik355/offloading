/// Run with: cargo run --example benchmark --release
use offload_vec::{OffloadVecConfig, OffloadedVec};
use rkyv::{Archive, Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Archive, Serialize, Deserialize, Debug, Clone, PartialEq)]
struct LargeEntry {
    id: u32,
    timestamp: u64,
    payload: Vec<u8>,
}

impl LargeEntry {
    fn new(id: u32) -> Self {
        const PAYLOAD_SIZE: usize = 512 * 1024; // 512 KB
        Self {
            id,
            timestamp: id as u64 * 1000,
            payload: vec![(id % 256) as u8; PAYLOAD_SIZE],
        }
    }

    fn validate(&self, expected_id: u32) -> bool {
        self.id == expected_id
            && self.timestamp == expected_id as u64 * 1000
            && self.payload.len() > 0
            && self.payload[0] == (expected_id % 256) as u8
    }
}

fn format_bytes(bytes: usize) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.2} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}

fn format_duration(d: Duration) -> String {
    let secs = d.as_secs_f64();
    if secs >= 1.0 {
        format!("{:.3} s", secs)
    } else if secs >= 0.001 {
        format!("{:.3} ms", secs * 1000.0)
    } else {
        format!("{:.3} us", secs * 1_000_000.0)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const IN_MEMORY_BYTES: usize = 32 * 1024 * 1024; // 32 MB
    const TOTAL_BYTES: usize = 2 * 1024 * 1024 * 1024; // 2 GB
    const ENTRY_SIZE: usize = 512 * 1024; // 512 KB
    const NUM_ENTRIES: usize = TOTAL_BYTES / ENTRY_SIZE;

    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║           OffloadedVec Performance Benchmark                 ║");
    println!("╠══════════════════════════════════════════════════════════════╣");
    println!("║ Configuration:                                               ║");
    println!(
        "║   In-memory buffer: {:>10}                              ║",
        format_bytes(IN_MEMORY_BYTES)
    );
    println!(
        "║   Total data:       {:>10}                              ║",
        format_bytes(TOTAL_BYTES)
    );
    println!(
        "║   Entry size:       {:>10}                              ║",
        format_bytes(ENTRY_SIZE)
    );
    println!(
        "║   Number of entries: {:>8}                              ║",
        NUM_ENTRIES
    );
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!();

    let config = OffloadVecConfig::default()
        .with_max_in_memory_bytes(IN_MEMORY_BYTES)
        .with_growth_factor(2.0);

    let mut vec: OffloadedVec<LargeEntry> = OffloadedVec::with_config(config);

    /////////////////////
    println!("Phase 1: Inserting {NUM_ENTRIES} entries...");

    let insert_start = Instant::now();
    for i in 0..NUM_ENTRIES {
        let entry = LargeEntry::new(i as u32);
        vec.push(&entry)?;
    }
    let insert_duration = insert_start.elapsed();
    let throughput_insert = TOTAL_BYTES as f64 / insert_duration.as_secs_f64();
    println!();
    println!(
        "  ✓ Inserted {} entries in {}",
        NUM_ENTRIES,
        format_duration(insert_duration)
    );
    println!(
        "  ✓ Throughput: {}/s",
        format_bytes(throughput_insert as usize)
    );
    println!(
        "  ✓ Offloaded: {} | Disk: {} entries | Memory: {} entries",
        vec.is_offloaded(),
        vec.disk_len(),
        vec.memory_len()
    );
    println!(
        "  ✓ Bytes used - Disk: {} | Memory: {}",
        format_bytes(vec.disk_bytes()),
        format_bytes(vec.memory_bytes())
    );

    /////////////////////
    println!("\nPhase 2: Random access by index (all {NUM_ENTRIES} entries)...");

    let access_start = Instant::now();
    for i in 0..NUM_ENTRIES {
        let archived = vec.get(i).expect("index out of bounds")?;
        assert_eq!(archived.id, i as u32, "Data mismatch at index {}", i);
    }
    let access_duration = access_start.elapsed();

    let avg_access_us = access_duration.as_secs_f64() * 1_000_000.0 / NUM_ENTRIES as f64;
    println!(
        "  ✓ Accessed {} entries in {}",
        NUM_ENTRIES,
        format_duration(access_duration)
    );
    println!("  ✓ Average access time: {:.3} us/entry", avg_access_us);
    println!(
        "  ✓ Throughput: {}/s",
        format_bytes((TOTAL_BYTES as f64 / access_duration.as_secs_f64()) as usize)
    );

    /////////////////////
    println!("\nPhase 3: Iterating over all entries (before finalize)...");

    let iter_start = Instant::now();
    let mut iter_count = 0;
    for result in vec.iter() {
        let archived = result?;
        assert_eq!(archived.id, iter_count as u32);
        iter_count += 1;
    }
    let iter_duration = iter_start.elapsed();

    assert_eq!(iter_count, NUM_ENTRIES);
    println!(
        "  ✓ Iterated {} entries in {}",
        iter_count,
        format_duration(iter_duration)
    );
    println!(
        "  ✓ Throughput: {}/s",
        format_bytes((TOTAL_BYTES as f64 / iter_duration.as_secs_f64()) as usize)
    );
    println!();

    /////////////////////
    println!("\nPhase 4: Finalizing (flush to disk + shrink)...");

    let disk_bytes_before = vec.disk_bytes();
    let memory_bytes_before = vec.memory_bytes();

    let finalize_start = Instant::now();
    vec.finalize()?;
    let finalize_duration = finalize_start.elapsed();

    println!("  ✓ Finalized in {}", format_duration(finalize_duration));
    println!(
        "  ✓ Before: Disk {} | Memory {}",
        format_bytes(disk_bytes_before),
        format_bytes(memory_bytes_before)
    );
    println!(
        "  ✓ After:  Disk {} | Memory {}",
        format_bytes(vec.disk_bytes()),
        format_bytes(vec.memory_bytes())
    );
    println!(
        "  ✓ Disk entries: {} | Memory entries: {}",
        vec.disk_len(),
        vec.memory_len()
    );
    println!();

    /////////////////////
    println!("Phase 5: Iterating over all entries (after finalize)...");

    let iter2_start = Instant::now();
    let mut iter2_count = 0;
    for result in vec.iter() {
        let archived = result?;
        assert_eq!(archived.id, iter2_count as u32);
        iter2_count += 1;
    }
    let iter2_duration = iter2_start.elapsed();

    assert_eq!(iter2_count, NUM_ENTRIES);
    println!(
        "  ✓ Iterated {} entries in {}",
        iter2_count,
        format_duration(iter2_duration)
    );
    println!(
        "  ✓ Throughput: {}/s",
        format_bytes((TOTAL_BYTES as f64 / iter2_duration.as_secs_f64()) as usize)
    );
    println!();

    /////////////////////
    println!("Phase 6: Verifying data integrity (full deserialization)...");

    let verify_start = Instant::now();
    // Verify a sample of entries (every 100th) to avoid excessive time
    let sample_indices: Vec<usize> = (0..NUM_ENTRIES).step_by(100).collect();
    for &i in &sample_indices {
        let entry = vec.get_owned(i).expect("index out of bounds")?;
        assert!(
            entry.validate(i as u32),
            "Data validation failed at index {}",
            i
        );
    }
    let verify_duration = verify_start.elapsed();

    println!(
        "  ✓ Verified {} sample entries in {}",
        sample_indices.len(),
        format_duration(verify_duration)
    );
    println!();

    // ═══════════════════════════════════════════════════════════════════
    // Summary
    // ═══════════════════════════════════════════════════════════════════
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║                         SUMMARY                              ║");
    println!("╠══════════════════════════════════════════════════════════════╣");
    println!(
        "║ Insert:              {:>12}                         ║",
        format_duration(insert_duration)
    );
    println!(
        "║ Random Access:       {:>12}                         ║",
        format_duration(access_duration)
    );
    println!(
        "║ Iterate (before):    {:>12}                         ║",
        format_duration(iter_duration)
    );
    println!(
        "║ Finalize:            {:>12}                         ║",
        format_duration(finalize_duration)
    );
    println!(
        "║ Iterate (after):     {:>12}                         ║",
        format_duration(iter2_duration)
    );
    println!(
        "║ Verify (sampled):    {:>12}                         ║",
        format_duration(verify_duration)
    );
    println!("╠══════════════════════════════════════════════════════════════╣");
    let total_duration = insert_duration
        + access_duration
        + iter_duration
        + finalize_duration
        + iter2_duration
        + verify_duration;
    println!(
        "║ Total:               {:>12}                         ║",
        format_duration(total_duration)
    );
    println!("╚══════════════════════════════════════════════════════════════╝");

    Ok(())
}
