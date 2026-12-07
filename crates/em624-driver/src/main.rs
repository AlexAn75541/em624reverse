use anyhow::Result;
use clap::{Parser, Subcommand};
use em624_driver::client::DriverClient;
use em624_driver::debug_log;
use em624_driver::ipc::{default_ipc_endpoint, serve_ipc};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "em624-driver")]
#[command(about = "E-DRA EM624 Hardware Driver Daemon (USB HID + OS Local IPC)", long_about = None)]
struct DriverCli {
    /// Enable verbose debug logging to em624/.logs/debug.log and stderr
    #[arg(short, long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    command: Option<DriverCommands>,
}

#[derive(Subcommand)]
enum DriverCommands {
    /// Start the OS-native local IPC driver daemon (default if no subcommand is given)
    Serve {
        /// Custom Unix socket path (Unix) or Named Pipe path (Windows)
        #[arg(long)]
        socket: Option<PathBuf>,
    },
    /// Query a running em624-driver IPC daemon and attached hardware status
    Status {
        #[arg(long)]
        socket: Option<PathBuf>,
    },
    /// Print driver endpoint, VID/PID, and protocol constants
    Info,
}

fn main() -> Result<()> {
    let cli = DriverCli::parse();
    debug_log::init(
        Some(PathBuf::from("em624/.logs/debug.log")),
        cli.verbose,
        cli.verbose,
    );
    match cli.command {
        None | Some(DriverCommands::Serve { socket: None }) => {
            let endpoint = default_ipc_endpoint();
            serve_ipc(&endpoint)?;
        }
        Some(DriverCommands::Serve {
            socket: Some(endpoint),
        }) => {
            serve_ipc(&endpoint)?;
        }
        Some(DriverCommands::Status { socket }) => {
            let client = DriverClient::new(socket, false).with_ipc_only(true);
            let version = client.ping_ipc()?;
            let (_, info) = client.status()?;
            println!("em624-driver IPC reachable (daemon v{version})");
            println!("  Endpoint : {}", client.socket_path.display());
            println!("  Connected: {}", info.device_connected);
            if let (Some(vid), Some(pid)) = (info.vid, info.pid) {
                println!("  Device   : VID=0x{vid:04x} PID=0x{pid:04x}");
            }
        }
        Some(DriverCommands::Info) => {
            println!("em624-driver v{}", env!("CARGO_PKG_VERSION"));
            println!("Target Hardware : E-DRA EM624 (VID 0x1BCF, PID 0x08B8)");
            println!("Default IPC     : {}", default_ipc_endpoint().display());
            println!("Transport       : USB HID Feature Reports (0x40/0x41) + OS Local IPC (zero web protocols)");
        }
    }
    Ok(())
}
