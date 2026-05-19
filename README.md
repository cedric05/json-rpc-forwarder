# json-rpc-forwarder

A generic stdin/stdout proxy for JSON-RPC communication. Allows VSCode extensions (or any client) to communicate with processes running in remote environments (Kubernetes, SSH, Docker, etc.) without modification.

## Architecture

```
VSCode Extension → stdin/stdout → Client → Socket → Server → stdin/stdout → Remote Command
```

## Installation

```bash
cargo build --release
cp target/release/json-rpc-forwarder /usr/local/bin/
```

## Usage

### Server Mode

Start the server with the command you want to proxy to:

```bash
# Kubernetes example
json-rpc-forwarder server \
  --cmd "kubectl exec -i my-pod -n default -- python -m dotextensions.server --server_type async" \
  --listen "unix:///tmp/json-rpc-forwarder.sock"

# SSH example
json-rpc-forwarder server \
  --cmd "ssh user@remote python -m dotextensions.server --server_type async" \
  --listen "tcp://127.0.0.1:5555"

# Docker example
json-rpc-forwarder server \
  --cmd "docker exec -i my-container python -m dotextensions.server --server_type async" \
  --listen "unix:///tmp/json-rpc-forwarder.sock"

# Local example (for testing)
json-rpc-forwarder server \
  --cmd "python -m dotextensions.server --server_type async" \
  --listen "unix:///tmp/json-rpc-forwarder.sock"
```

### Client Mode

The client forwards stdin/stdout to the server:

```bash
# Connect to Unix socket
json-rpc-forwarder client --server "unix:///tmp/json-rpc-forwarder.sock"

# Connect to TCP
json-rpc-forwarder client --server "tcp://127.0.0.1:5555"
```

### VSCode Extension Configuration

Configure your VSCode extension to spawn the client:

```json
{
  "dothttp.command": [
    "json-rpc-forwarder", 
    "client", 
    "--server", 
    "unix:///tmp/json-rpc-forwarder.sock"
  ]
}
```

## Features

- **Line-based forwarding**: Respects `\n` delimiters for JSON-RPC messages
- **Unix sockets or TCP**: Choose the transport that fits your needs
- **Multiple clients**: Multiple VSCode windows can connect to the same server
- **Persistent mode**: Server keeps running between client connections
- **Generic**: Works with any command that uses stdin/stdout

## Testing

```bash
# Terminal 1: Start server
json-rpc-forwarder server \
  --cmd "python -m dotextensions.server --server_type async" \
  --listen "unix:///tmp/test.sock"

# Terminal 2: Test with client
json-rpc-forwarder client --server "unix:///tmp/test.sock"

# Type JSON-RPC request:
{"id":1,"method":"version","params":{}}
# Press Enter - you should see response
```

## Options

### Server Options

- `--cmd <COMMAND>`: Command to launch and proxy to (required)
- `--listen <ADDRESS>`: Socket address to listen on (default: `unix:///tmp/json-rpc-forwarder.sock`)
  - Unix socket: `unix:///path/to/socket`
  - TCP: `tcp://host:port`
- `--persistent`: Keep server alive even when command exits

### Client Options

- `--server <ADDRESS>`: Server address to connect to (default: `unix:///tmp/json-rpc-forwarder.sock`)

## License

MIT
