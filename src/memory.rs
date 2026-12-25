//! What the web processes of this app really use (proportional set size).

use std::collections::HashMap;
use std::fs;

/// MiB held by the WebKit web processes that descend from this process.
pub fn web_processes() -> u64 {
    let me = std::process::id();
    let mut parent = HashMap::new();
    let mut web = vec![];
    for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        // "pid (comm) state ppid …"; comm may itself contain parentheses.
        let (Some(open), Some(close)) = (stat.find('('), stat.rfind(')')) else { continue };
        if let Some(ppid) = stat[close + 1..].split_whitespace().nth(1).and_then(|s| s.parse().ok()) {
            parent.insert(pid, ppid);
        }
        if stat[open + 1..close].starts_with("WebKitWebProces") {
            web.push(pid);
        }
    }
    let ours = |mut pid: u32| {
        while let Some(&p) = parent.get(&pid) {
            if p == me {
                return true;
            }
            pid = p;
        }
        false
    };
    web.into_iter().filter(|p| ours(*p)).filter_map(pss_kib).sum::<u64>() / 1024
}

fn pss_kib(pid: u32) -> Option<u64> {
    let s = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    let line = |k: &str| {
        s.lines().find_map(|l| l.strip_prefix(k)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0)
    };
    // Swapped-out pages count too, or a leak would hide in swap.
    Some(line("Pss:") + line("SwapPss:"))
}
