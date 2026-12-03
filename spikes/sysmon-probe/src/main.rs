use rustdrive_spike_sysmon::collect_live_snapshot;

fn main() {
    let snapshot = collect_live_snapshot();
    let json = serde_json::to_string_pretty(&snapshot).expect("failed to serialize snapshot");
    println!("{json}");
}
