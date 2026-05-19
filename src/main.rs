use clap::{Parser, Subcommand};

mod server;
mod client;

#[derive(Parser)]
#[command(name = "json-rpc-forwarder")]
#[command(about = "Generic stdin/stdout JSON-RPC proxy")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start server (launches command, listens on socket)
    Server {
        /// Command to launch (e.g., "kubectl exec -i pod -- python -m dotextensions.server")
        #[arg(long, required = true)]
        cmd: String,

        /// Socket address (unix:///path/to/socket or tcp://127.0.0.1:5000)
        #[arg(long, default_value = "unix:///tmp/json-rpc-forwarder.sock")]
        listen: String,

        /// Keep server alive even when command exits (auto-restart)
        #[arg(long)]
        persistent: bool,
    },

    /// Start client (VSCode spawns this)
    Client {
        /// Server address to connect to
        #[arg(long, default_value = "unix:///tmp/json-rpc-forwarder.sock")]
        server: String,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Server { cmd, listen, persistent } => {
            server::run(cmd, listen, persistent).await
        }
        Commands::Client { server } => {
            client::run(server).await
        }
    }
}
