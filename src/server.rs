use anyhow::{Result, Context};
use tokio::net::{UnixListener, TcpListener};
use tokio::process::Command;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use std::process::Stdio;

pub async fn run(cmd: String, listen: String, persistent: bool) -> Result<()> {
    eprintln!("[server] Starting with command: {}", cmd);
    eprintln!("[server] Listening on: {}", listen);

    if listen.starts_with("unix://") {
        let path = listen.strip_prefix("unix://").unwrap();
        let _ = std::fs::remove_file(path);
        run_unix_server(cmd, path, persistent).await
    } else if listen.starts_with("tcp://") {
        let addr = listen.strip_prefix("tcp://").unwrap();
        run_tcp_server(cmd, addr, persistent).await
    } else {
        anyhow::bail!("Invalid listen address. Use unix:// or tcp://")
    }
}

async fn run_unix_server(cmd: String, socket_path: &str, persistent: bool) -> Result<()> {
    let listener = UnixListener::bind(socket_path)?;
    eprintln!("[server] Unix socket ready: {}", socket_path);

    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                eprintln!("[server] New connection");
                let cmd = cmd.clone();

                tokio::spawn(async move {
                    if let Err(e) = handle_connection_unix(stream, cmd).await {
                        eprintln!("[server] Connection error: {}", e);
                    }
                });
            }
            Err(e) => {
                eprintln!("[server] Accept error: {}", e);
                if !persistent {
                    break;
                }
            }
        }
    }

    Ok(())
}

async fn run_tcp_server(cmd: String, addr: &str, persistent: bool) -> Result<()> {
    let listener = TcpListener::bind(addr).await?;
    eprintln!("[server] TCP server ready on {}", addr);

    loop {
        match listener.accept().await {
            Ok((stream, peer)) => {
                eprintln!("[server] Connection from {}", peer);
                let cmd = cmd.clone();

                tokio::spawn(async move {
                    if let Err(e) = handle_connection_tcp(stream, cmd).await {
                        eprintln!("[server] Connection error: {}", e);
                    }
                });
            }
            Err(e) => {
                eprintln!("[server] Accept error: {}", e);
                if !persistent {
                    break;
                }
            }
        }
    }

    Ok(())
}

async fn handle_connection_unix(
    socket: tokio::net::UnixStream,
    cmd: String,
) -> Result<()> {
    let (socket_read, socket_write) = socket.into_split();
    let socket_read = BufReader::new(socket_read);
    handle_connection_impl(socket_read, socket_write, cmd).await
}

async fn handle_connection_tcp(
    socket: tokio::net::TcpStream,
    cmd: String,
) -> Result<()> {
    let (socket_read, socket_write) = socket.into_split();
    let socket_read = BufReader::new(socket_read);
    handle_connection_impl(socket_read, socket_write, cmd).await
}

async fn handle_connection_impl<R, W>(
    mut socket_read: BufReader<R>,
    mut socket_write: W,
    cmd: String,
) -> Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: AsyncWriteExt + Unpin,
{
    eprintln!("[server] Launching: {}", cmd);

    // Parse command (simple split on spaces)
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    let (program, args) = parts.split_first()
        .context("Empty command")?;

    // Launch child process
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;

    let mut child_stdin = child.stdin.take().unwrap();
    let mut child_stdout = BufReader::new(child.stdout.take().unwrap());

    // Forward socket → child stdin (line by line)
    let copy_in = async {
        let mut line = String::new();
        loop {
            line.clear();
            match socket_read.read_line(&mut line).await {
                Ok(0) => break,  // EOF
                Ok(_) => {
                    eprintln!("[server] → child: {}", line.trim());
                    if child_stdin.write_all(line.as_bytes()).await.is_err() {
                        break;
                    }
                    if child_stdin.flush().await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        drop(child_stdin);
    };

    // Forward child stdout → socket (line by line)
    let copy_out = async {
        let mut line = String::new();
        loop {
            line.clear();
            match child_stdout.read_line(&mut line).await {
                Ok(0) => break,  // EOF
                Ok(_) => {
                    eprintln!("[server] ← child: {}", line.trim());
                    if socket_write.write_all(line.as_bytes()).await.is_err() {
                        break;
                    }
                    if socket_write.flush().await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    };

    tokio::select! {
        _ = copy_in => {}
        _ = copy_out => {}
        _ = child.wait() => {
            eprintln!("[server] Child process exited");
        }
    }

    eprintln!("[server] Connection closed");
    Ok(())
}
