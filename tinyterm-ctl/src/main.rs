//! `tinyterm-ctl` — thin CLI client for the tinyterm agent control socket.
//!
//! Depends only on `tinyterm-protocol`. Reads `TINYTERM_SOCKET` /
//! `TINYTERM_SESSION_ID` from the environment (injected into spawned
//! sessions), sends one request, prints the response as JSON.

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::io::{BufReader, BufWriter};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use tinyterm_protocol::{
    read_frame, write_frame, DialogRequest, Request, RequestBody, Response, ResponseResult,
    Status, ENV_SESSION_ID, ENV_SOCKET, PROTOCOL_VERSION,
};

#[derive(Parser)]
#[command(name = "tinyterm-ctl", about = "Control a running tinyterm from an agent session")]
struct Cli {
    /// Socket path (defaults to $TINYTERM_SOCKET, then ~/.local/share/tinyterm/agent.sock)
    #[arg(long, global = true)]
    socket: Option<PathBuf>,
    /// Session id (defaults to $TINYTERM_SESSION_ID)
    #[arg(long, global = true)]
    session_id: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Opt this session in as agentic
    Register {
        #[arg(long)]
        workspace: Option<String>,
    },
    /// Report status: working | blocked | done
    Status { status: Status },
    /// Ask tinyterm to spawn a new (env-injected) pane
    SpawnPane {
        #[arg(long)]
        workspace: Option<String>,
        #[arg(long)]
        cwd: Option<String>,
        /// Command argv; empty = default shell
        #[arg(trailing_var_arg = true)]
        command: Vec<String>,
    },
    /// Pop a native dialog and print the user's answer
    Dialog {
        #[command(subcommand)]
        dialog: DialogCommand,
    },
}

#[derive(Subcommand)]
enum DialogCommand {
    Confirm {
        #[arg(long, default_value = "tinyterm")]
        title: String,
        #[arg(long)]
        message: String,
    },
    Input {
        #[arg(long, default_value = "tinyterm")]
        title: String,
        #[arg(long)]
        prompt: String,
        #[arg(long)]
        default: Option<String>,
    },
    Select {
        #[arg(long, default_value = "tinyterm")]
        title: String,
        #[arg(long)]
        prompt: String,
        /// Options to choose from (repeatable)
        #[arg(long = "option", required = true)]
        options: Vec<String>,
    },
    File {
        #[arg(long, default_value = "tinyterm")]
        title: String,
        #[arg(long)]
        directories: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let socket_path = cli
        .socket
        .or_else(|| std::env::var(ENV_SOCKET).ok().map(PathBuf::from))
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("tinyterm")
                .join("agent.sock")
        });
    let session_id = cli
        .session_id
        .or_else(|| std::env::var(ENV_SESSION_ID).ok());

    let body = match cli.command {
        Command::Register { workspace } => RequestBody::Register { workspace },
        Command::Status { status } => RequestBody::Status { status },
        Command::SpawnPane {
            workspace,
            cwd,
            command,
        } => RequestBody::SpawnPane {
            workspace,
            cwd,
            command,
        },
        Command::Dialog { dialog } => RequestBody::Dialog {
            dialog: match dialog {
                DialogCommand::Confirm { title, message } => {
                    DialogRequest::Confirm { title, message }
                }
                DialogCommand::Input {
                    title,
                    prompt,
                    default,
                } => DialogRequest::Input {
                    title,
                    prompt,
                    default,
                },
                DialogCommand::Select {
                    title,
                    prompt,
                    options,
                } => DialogRequest::Select {
                    title,
                    prompt,
                    options,
                },
                DialogCommand::File { title, directories } => {
                    DialogRequest::File { title, directories }
                }
            },
        },
    };

    let request = Request {
        version: PROTOCOL_VERSION,
        request_id: new_request_id(),
        session_id,
        body,
    };

    let stream = UnixStream::connect(&socket_path).with_context(|| {
        format!(
            "connecting to tinyterm control socket at {} (is tinyterm running? is {} set?)",
            socket_path.display(),
            ENV_SOCKET
        )
    })?;
    let mut writer = BufWriter::new(stream.try_clone()?);
    let mut reader = BufReader::new(stream);

    write_frame(&mut writer, &request)?;
    let response: Response = read_frame(&mut reader)?
        .context("connection closed before a response arrived")?;

    println!("{}", serde_json::to_string_pretty(&response.result)?);
    if let ResponseResult::Error { code, message } = &response.result {
        bail!("server error ({code:?}): {message}");
    }
    Ok(())
}

fn new_request_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!("{}-{nanos}", std::process::id())
}
