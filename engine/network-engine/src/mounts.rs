//! Read-only mount inventory from procfs.
use serde_json::{json, Value};
use std::{fs, io};

fn unescape(value: &str) -> String {
    value
        .replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\134", "\\")
}

pub fn inventory() -> io::Result<Value> {
    let text = fs::read_to_string("/proc/self/mountinfo")?;
    let mut data = Vec::new();
    for line in text.lines() {
        let parts = line.split(" - ").collect::<Vec<_>>();
        if parts.len() != 2 {
            continue;
        }
        let left = parts[0].split_whitespace().collect::<Vec<_>>();
        let right = parts[1].split_whitespace().collect::<Vec<_>>();
        if left.len() < 6 || right.len() < 3 {
            continue;
        }
        data.push(json!({"id":left[0],"parent":left[1],"majorMinor":left[2],"root":unescape(left[3]),"mountpoint":unescape(left[4]),"options":left[5].split(',').collect::<Vec<_>>(),"filesystem":right[0],"source":unescape(right[1]),"superOptions":right[2].split(',').collect::<Vec<_>>() }));
    }
    data.sort_by(|a, b| a["mountpoint"].as_str().cmp(&b["mountpoint"].as_str()));
    Ok(json!({"data":data}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_procfs_escapes() {
        assert_eq!(unescape("/a\\040b"), "/a b");
    }
}
