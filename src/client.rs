use anyhow::{Result, Context};
use tokio::net::{UnixStream, TcpStream};
use tokio::io::{stdin, stdout, AsyncBufReadExt, AsyncWriteExt, BufReader};

pub async fn run(server: String) -> Result<()> {
    if server.starts_with("unix://") {
        let path = server.strip_prefix("unix://").unwrap();
        connect_unix(path).await
    } else if server.starts_with("tcp://") {
        let addr = server.strip_prefix("tcp://").unwrap();
        connect_tcp(addr).await
    } else {
        anyhow::bail!("Invalid server address. Use unix:// or tcp://")
    }
}

async fn connect_unix(socket_path: &str) -> Result<()> {
    let socket = UnixStream::connect(socket_path)
        .await
        .context(format!("Cannot connect to {}. Is server running?", socket_path))?;

    let (socket_read, socket_write) = socket.into_split();
    let socket_read = BufReader::new(socket_read);
    forward_stdio(socket_read, socket_write).await
}

async fn connect_tcp(addr: &str) -> Result<()> {
    let socket = TcpStream::connect(addr)
        .await
        .context(format!("Cannot connect to {}. Is server running?", addr))?;

    let (socket_read, socket_write) = socket.into_split();
    let socket_read = BufReader::new(socket_read);
    forward_stdio(socket_read, socket_write).await
}

async fn forward_stdio<R, W>(
    mut socket_read: BufReader<R>,
    mut socket_write: W,
) -> Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: AsyncWriteExt + Unpin,
{
    let stdin = BufReader::new(stdin());
    let mut stdout = stdout();
    let mut stdin_lines = stdin.lines();

    // stdin → socket (line by line)
    let forward_in = async {
        while let Ok(Some(line)) = stdin_lines.next_line().await {
            let line_with_newline = format!("{}\n", line);
            if socket_write.write_all(line_with_newline.as_bytes()).await.is_err() {
                break;
            }
            if socket_write.flush().await.is_err() {
                break;
            }
        }
    };

    // socket → stdout (line by line)
    let forward_out = async {
        let mut line = String::new();
        loop {
            line.clear();
            match socket_read.read_line(&mut line).await {
                Ok(0) => break,  // EOF
                Ok(_) => {
                    if stdout.write_all(line.as_bytes()).await.is_err() {
                        break;
                    }
                    if stdout.flush().await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    };

    tokio::select! {
        _ = forward_in => {}
        _ = forward_out => {}
    }

    Ok(())
}
