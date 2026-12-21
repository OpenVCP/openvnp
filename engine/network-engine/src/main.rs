mod fabric;
mod firewall;
mod mounts;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let result = match args.as_slice() {
        [cmd] if matches!(cmd.as_str(), "interfaces" | "networks" | "routes" | "pools") => {
            fabric::inventory(cmd).map(|value| println!("{value}"))
        }
        [cmd] if cmd == "firewall" => firewall::inventory().map(|value| println!("{value}")),
        [cmd] if cmd == "mounts" => mounts::inventory().map(|value| println!("{value}")),
        [cmd, name] if cmd == "pool-resources" => {
            fabric::resources(name).map(|value| println!("{value}"))
        }
        [cmd] if cmd == "driver" => fabric::serve(),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "usage: openvnp-network-engine interfaces|networks|routes|pools|pool-resources <name>|firewall|mounts|driver",
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("openvnp-network-engine: {error}");
            ExitCode::FAILURE
        }
    }
}
