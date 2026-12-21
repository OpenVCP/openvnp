//! Local Directory and isolated Linux Bridge drivers. No device or path input.
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::Path,
    process::Command,
    time::Duration,
};

const POOLS: &str = "/var/lib/openvcp/pools";
const SWITCHES: &str = "/var/lib/openvcp/switches";
const SOCKET: &str = "/run/openvcp-driver/control.sock";

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "unsupported local operation")
}
fn valid(name: &str) -> bool {
    (1..=10).contains(&name.len())
        && name.as_bytes()[0].is_ascii_lowercase()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn valid_interface(name: &str) -> bool {
    (1..=15).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        && !matches!(name, "lo" | "." | "..")
}
fn ip(args: &[&str]) -> io::Result<Vec<u8>> {
    let binary = ["/sbin/ip", "/usr/sbin/ip", "/bin/ip", "/usr/bin/ip"]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .ok_or_else(invalid)?;
    let out = Command::new(binary)
        .env_clear()
        .env("LC_ALL", "C")
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(invalid());
    }
    Ok(out.stdout)
}
fn interfaces(raw: &Value) -> io::Result<Vec<Value>> {
    let mut rows = Vec::new();
    for link in raw.as_array().ok_or_else(invalid)? {
        let name = link["ifname"].as_str().ok_or_else(invalid)?;
        if name == "lo" {
            continue;
        }
        if name.contains('/') || name == "." || name == ".." {
            return Err(invalid());
        }
        let state = link["operstate"].as_str().unwrap_or("UNKNOWN");
        let master = link["master"].as_str().unwrap_or("");
        let addresses = link["addr_info"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a["local"].as_str())
            .collect::<Vec<_>>();
        let speed = fs::read_to_string(Path::new("/sys/class/net").join(name).join("speed"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|v| *v > 0);
        rows.push(json!({"name":name,"state":state,"operstate":state.to_ascii_lowercase(),"mac":link["address"],"mtu":link["mtu"],"master":master,"speed":speed,"bondable":false,"addresses":addresses}));
    }
    Ok(rows)
}

fn names(dir: &Path) -> io::Result<Vec<String>> {
    let mut list = Vec::new();
    for file in fs::read_dir(dir)? {
        let file = file?;
        let name = file.file_name().into_string().map_err(|_| invalid())?;
        if file.file_type()?.is_dir() && valid(&name) {
            list.push(name)
        }
    }
    list.sort();
    Ok(list)
}

fn create_pool(dir: &Path, name: &str) -> io::Result<()> {
    if !valid(name) {
        return Err(invalid());
    }
    fs::DirBuilder::new().mode(0o700).create(dir.join(name))
}
fn pool_resources(name: &str) -> io::Result<Value> {
    if !valid(name) {
        return Err(invalid());
    }
    let path = Path::new(POOLS).join(name);
    if !path.is_dir() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "pool not found"));
    }
    let output = Command::new("df")
        .env_clear()
        .env("LC_ALL", "C")
        .args(["-Pk", path.to_str().ok_or_else(invalid)?])
        .output()?;
    if !output.status.success() {
        return Err(invalid());
    }
    let text = String::from_utf8(output.stdout).map_err(|_| invalid())?;
    let row = text.lines().nth(1).ok_or_else(invalid)?;
    let fields = row.split_whitespace().collect::<Vec<_>>();
    if fields.len() < 5 {
        return Err(invalid());
    }
    let total = fields[1]
        .parse::<u64>()
        .map_err(|_| invalid())?
        .saturating_mul(1024);
    let used = fields[2]
        .parse::<u64>()
        .map_err(|_| invalid())?
        .saturating_mul(1024);
    Ok(json!({"totalBytes":total,"usedBytes":used,"inodesTotal":null,"inodesUsed":null}))
}
fn bridge(name: &str) -> io::Result<()> {
    if !valid(name) {
        return Err(invalid());
    }
    let interface = format!("ovcp-{name}");
    // Never reuse an existing interface, attach uplinks, add IPs or modify routes.
    // Restoring an already-created bridge after an Engine restart is
    // idempotent. We only create the link when it is absent and never reuse a
    // non-bridge interface with the same name.
    let existing = ip(&["-j", "-d", "address", "show", "dev", &interface])
        .ok()
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
        .and_then(|rows| rows.as_array().and_then(|items| items.first().cloned()));
    if let Some(link) = existing {
        if link["linkinfo"]["info_kind"] != "bridge" {
            return Err(invalid());
        }
    } else {
        ip(&["link", "add", "name", &interface, "type", "bridge"])?;
    }
    ip(&["link", "set", "dev", &interface, "up"])?;
    Ok(())
}

fn set_interface_state(name: &str, state: &str) -> io::Result<()> {
    if !valid_interface(name) || !matches!(state, "up" | "down") {
        return Err(invalid());
    }
    ip(&["link", "set", "dev", name, state])?;
    Ok(())
}

fn set_interface_mtu(name: &str, mtu: &str) -> io::Result<()> {
    if !valid_interface(name) {
        return Err(invalid());
    }
    let value = mtu
        .parse::<u32>()
        .ok()
        .filter(|value| (576..=65535).contains(value))
        .ok_or_else(invalid)?;
    ip(&["link", "set", "dev", name, "mtu", &value.to_string()])?;
    Ok(())
}
fn create_switch(name: &str) -> io::Result<()> {
    if !valid(name) {
        return Err(invalid());
    }
    let record = Path::new(SWITCHES).join(name);
    fs::create_dir(&record)?;
    if let Err(error) = bridge(name) {
        fs::remove_dir(record)?;
        return Err(error);
    }
    Ok(())
}
// Only remove empty local records; workload data must survive.
fn delete_record(dir: &Path, name: &str) -> &'static str {
    if !valid(name) {
        return "failed";
    }
    let path = dir.join(name);
    if !path.is_dir() {
        return "conflict";
    }
    if fs::remove_dir(&path).is_err() {
        "failed"
    } else {
        "deleted"
    }
}
fn delete_switch(name: &str) -> &'static str {
    if !valid(name) {
        return "failed";
    }
    let record = Path::new(SWITCHES).join(name);
    if !record.is_dir() {
        return "conflict";
    }
    // Only remove the bridge the driver created; never touch uplinks.
    let interface = format!("ovcp-{name}");
    let raw = match ip(&["-j", "-d", "address", "show"]) {
        Ok(raw) => raw,
        Err(_) => return "failed",
    };
    let links: Value = match serde_json::from_slice(&raw) {
        Ok(links) => links,
        Err(_) => return "failed",
    };
    let exists = links.as_array().is_some_and(|rows| {
        rows.iter()
            .any(|v| v["ifname"] == interface && v["linkinfo"]["info_kind"] == "bridge")
    });
    if exists && ip(&["link", "delete", &interface]).is_err() {
        return "failed";
    }
    if fs::remove_dir(&record).is_err() {
        "failed"
    } else {
        "deleted"
    }
}
fn routes(raw: &Value) -> io::Result<Vec<Value>> {
    let mut rows = Vec::new();
    for route in raw.as_array().ok_or_else(invalid)? {
        let destination = route["dst"].as_str().unwrap_or("default");
        if destination.is_empty() {
            return Err(invalid());
        }
        rows.push(json!({
            "destination": destination,
            "gateway": route["gateway"].as_str(),
            "device": route["dev"].as_str(),
            "family": route["family"].as_str(),
            "metric": route["metric"].as_u64(),
            "scope": route["scope"].as_str(),
        }));
    }
    Ok(rows)
}
pub fn inventory(kind: &str) -> io::Result<Value> {
    let mut data = Vec::new();
    match kind {
        "pools" => {
            for name in names(Path::new(POOLS))? {
                data.push(json!({"id":name,"name":name,"driver":"dir","type":"local","status":"created","source":format!("{POOLS}/{name}"),"capabilities":{"snapshot":false,"clone":false,"resize":false,"shared":false,"thin":false,"migration":false,"backup":false,"encryption":false}}))
            }
        }
        "routes" => {
            let raw: Value = serde_json::from_slice(&ip(&["-j", "route", "show"])?)?;
            data = routes(&raw)?
        }
        "interfaces" | "networks" => {
            let links: Value = serde_json::from_slice(&ip(&["-j", "-d", "address", "show"])?)?;
            if kind == "interfaces" {
                data = interfaces(&links)?
            } else {
                let rows = links.as_array().ok_or_else(invalid)?;
                for name in names(Path::new(SWITCHES))? {
                    let iface = format!("ovcp-{name}");
                    let link = rows
                        .iter()
                        .find(|v| v["ifname"] == iface && v["linkinfo"]["info_kind"] == "bridge");
                    let up = link
                        .and_then(|v| v["flags"].as_array())
                        .is_some_and(|flags| flags.iter().any(|f| f == "UP"));
                    data.push(json!({"id":name,"name":name,"interface":iface,"driver":"linux","type":"bridge","managed":true,"status":if up{"created"}else{"degraded"},"mtu":link.map(|v|&v["mtu"]),"usedBy":rows.iter().filter(|r|r["master"]==iface).count(),"dhcp":false,"nat":false}));
                }
            }
        }
        _ => return Err(invalid()),
    }
    Ok(json!({"data":data}))
}

pub fn resources(name: &str) -> io::Result<Value> {
    pool_resources(name)
}
// The private socket carries "<verb> <kind> <name>" only. Never a device,
// path, uplink or route supplied by a caller.
fn request(stream: &mut UnixStream) -> &'static str {
    let result = (|| -> io::Result<&'static str> {
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut buf = String::new();
        stream.take(64).read_to_string(&mut buf)?;
        let parts = buf.split_whitespace().collect::<Vec<_>>();
        if parts.len() < 3 || parts.len() > 4 {
            return Err(invalid());
        }
        let (verb, kind, name) = (parts[0], parts[1], parts[2]);
        match (verb, kind) {
            ("create", "pool") => create_pool(Path::new(POOLS), name)?,
            ("create", "switch") => create_switch(name)?,
            ("delete", "pool") => return Ok(delete_record(Path::new(POOLS), name)),
            ("delete", "switch") => return Ok(delete_switch(name)),
            ("set-state", "interface") if parts.len() == 4 => set_interface_state(name, parts[3])?,
            ("set-mtu", "interface") if parts.len() == 4 => set_interface_mtu(name, parts[3])?,
            _ => return Err(invalid()),
        }
        Ok("created")
    })();
    match result {
        Ok(reply) => reply,
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => "conflict",
        Err(_) => "failed",
    }
}

pub fn serve() -> io::Result<()> {
    let listener = UnixListener::bind(SOCKET)?;
    fs::set_permissions(SOCKET, fs::Permissions::from_mode(0o660))?;
    for name in names(Path::new(SWITCHES))? {
        if let Err(err) = bridge(&name) {
            eprintln!("bridge restore {name}: {err}");
        }
    }
    for peer in listener.incoming() {
        let mut peer = peer?;
        let reply = request(&mut peer);
        let _ = peer.write_all(reply.as_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directory_driver_is_exclusive() {
        let dir = std::env::temp_dir().join(format!("openvcp-pool-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for name in [
            "",
            "../x",
            "/dev/vda",
            "-link",
            "abc;ip",
            "AB",
            "a b",
            "longlonglong",
        ] {
            assert!(create_pool(&dir, name).is_err());
        }
        create_pool(&dir, "lab").unwrap();
        assert_eq!(
            create_pool(&dir, "lab").unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(names(&dir).unwrap(), ["lab"]);
        fs::remove_dir(dir.join("lab")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn projects_real_link_fields() {
        let r=interfaces(&json!([{"ifname":"lo"},{"ifname":"example0","mtu":1400,"operstate":"DOWN","addr_info":[{"local":"192.0.2.1"}]}])).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["addresses"], json!(["192.0.2.1"]));
        assert_eq!(r[0]["operstate"], "down");
        assert_eq!(r[0]["speed"], Value::Null);
    }
    #[test]
    fn delete_record_refuses_missing_and_nonempty() {
        let dir = std::env::temp_dir().join(format!("openvcp-del-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        assert_eq!(delete_record(&dir, "lab"), "conflict");
        assert_eq!(delete_record(&dir, "../x"), "failed");
        create_pool(&dir, "lab").unwrap();
        fs::write(dir.join("lab/data"), b"x").unwrap();
        assert_eq!(delete_record(&dir, "lab"), "failed");
        fs::remove_file(dir.join("lab/data")).unwrap();
        assert_eq!(delete_record(&dir, "lab"), "deleted");
        assert_eq!(delete_record(&dir, "lab"), "conflict");
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn projects_real_route_fields() {
        let raw = json!([
            {"dst":"default","gateway":"192.0.2.1","dev":"vmbr0","protocol":"kernel","flags":["onlink"]},
            {"dst":"10.0.0.0/24","dev":"br0","scope":"link"}
        ]);
        let rows = routes(&raw).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["destination"], "default");
        assert_eq!(rows[0]["gateway"], "192.0.2.1");
        assert_eq!(rows[1]["gateway"], Value::Null);
        assert_eq!(rows[1]["destination"], "10.0.0.0/24");
        assert_eq!(rows[1]["scope"], "link");
    }
    #[test]
    fn request_protocol_requires_verb_kind_name() {
        let (mut client, mut server) = UnixStream::pair().unwrap();
        client.write_all(b"pool lab").unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        assert_eq!(request(&mut server), "failed");
        let (mut client, mut server) = UnixStream::pair().unwrap();
        client.write_all(b"format disk /dev/vda").unwrap();
        client.shutdown(std::net::Shutdown::Write).unwrap();
        assert_eq!(request(&mut server), "failed");
    }

    #[test]
    fn interface_mutations_validate_names_and_ranges_before_ip() {
        assert!(valid_interface("eth0"));
        assert!(!valid_interface("lo"));
        assert!(!valid_interface("eth0;shutdown"));
        assert!(set_interface_state("eth0", "invalid").is_err());
        assert!(set_interface_mtu("eth0", "575").is_err());
        assert!(set_interface_mtu("eth0", "65536").is_err());
        assert!(set_interface_mtu("eth0;rm", "1500").is_err());
    }
}
