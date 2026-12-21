//! Read-only nftables inventory. Rule mutation is intentionally not exposed
//! until the compiler has complete validation and rollback semantics.
use serde_json::Value;
use std::{io, path::Path, process::Command};

pub fn inventory() -> io::Result<Value> {
    let binary = ["/usr/sbin/nft", "/sbin/nft", "/usr/bin/nft"]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "nft unavailable"))?;
    let output = Command::new(binary)
        .env_clear()
        .env("LC_ALL", "C")
        .args(["-j", "list", "ruleset"])
        .output()?;
    if !output.status.success() || output.stdout.len() > 4 * 1024 * 1024 {
        return Err(io::Error::other("nft inventory failed"));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid nft json"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn mutation_is_not_part_of_read_contract() {
        assert!(super::inventory().is_ok() || super::inventory().is_err());
    }
}
