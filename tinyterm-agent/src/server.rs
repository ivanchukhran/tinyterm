//! The in-process unix-socket listener.
//!
//! Runs on plain background threads (one acceptor + one per connection);
//! nothing here touches the GUI directly — GUI work goes through the
//! [`AgentGuiBridge`], whose implementation owns main-thread marshalling.

use crate::bridge::AgentGuiBridge;
use crate::registry::Registry;
use anyhow::{Context, Result};
use std::io::{BufReader, BufWriter};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Arc;
use tinyterm_protocol::{
    read_frame, write_frame, ErrorCode, Request, RequestBody, Response, ResponseResult,
    PROTOCOL_VERSION,
};

/// Handle to the running server; the GUI keeps this alive and reads sidebar
/// rows from the shared registry.
pub struct ServerHandle {
    pub registry: Arc<Registry>,
    pub socket_path: PathBuf,
}

/// `$TINYTERM_SOCKET` if set, else `~/.local/share/tinyterm/agent.sock`.
/// (Multi-instance disambiguation lands with env injection in M1.)
pub fn default_socket_path() -> PathBuf {
    if let Ok(path) = std::env::var(tinyterm_protocol::ENV_SOCKET) {
        return PathBuf::from(path);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("tinyterm")
        .join("agent.sock")
}

/// Bind the control socket and start serving on background threads.
pub fn start_server(bridge: Arc<dyn AgentGuiBridge>) -> Result<ServerHandle> {
    let socket_path = default_socket_path();
    let dir = socket_path
        .parent()
        .context("socket path has no parent directory")?;
    std::fs::create_dir_all(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    // Remove a stale socket from a previous run; fail loudly if another
    // instance is actively listening.
    if socket_path.exists() {
        if UnixStream::connect(&socket_path).is_ok() {
            anyhow::bail!(
                "another tinyterm is already listening on {}",
                socket_path.display()
            );
        }
        std::fs::remove_file(&socket_path)?;
    }
    let listener = UnixListener::bind(&socket_path)
        .with_context(|| format!("binding {}", socket_path.display()))?;
    std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600))?;
    log::info!("tinyterm-agent listening on {}", socket_path.display());

    let registry = Arc::new(Registry::new());
    let accept_registry = Arc::clone(&registry);
    std::thread::Builder::new()
        .name("tinyterm-agent-accept".to_string())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let registry = Arc::clone(&accept_registry);
                        let bridge = Arc::clone(&bridge);
                        if let Err(err) = std::thread::Builder::new()
                            .name("tinyterm-agent-conn".to_string())
                            .spawn(move || serve_connection(stream, registry, bridge))
                        {
                            log::error!("failed to spawn connection thread: {err:#}");
                        }
                    }
                    Err(err) => log::error!("accept error on control socket: {err:#}"),
                }
            }
        })?;

    Ok(ServerHandle {
        registry,
        socket_path,
    })
}

fn serve_connection(stream: UnixStream, registry: Arc<Registry>, bridge: Arc<dyn AgentGuiBridge>) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(err) => {
            log::error!("cannot clone control stream: {err:#}");
            return;
        }
    });
    let mut writer = BufWriter::new(stream);

    loop {
        let request: Request = match read_frame(&mut reader) {
            Ok(Some(req)) => req,
            Ok(None) => return, // clean disconnect
            Err(err) => {
                log::warn!("control connection read error: {err:#}");
                return;
            }
        };
        let response = handle_request(&request, &registry, &bridge);
        // The client may have died while we were handling (e.g. its pane was
        // killed mid-dialog) — tolerate the broken pipe, don't crash.
        if let Err(err) = write_frame(&mut writer, &response) {
            log::warn!("control connection reply failed (client gone?): {err:#}");
            return;
        }
    }
}

fn handle_request(
    request: &Request,
    registry: &Registry,
    bridge: &Arc<dyn AgentGuiBridge>,
) -> Response {
    let respond = |result: ResponseResult| Response {
        version: PROTOCOL_VERSION,
        request_id: request.request_id.clone(),
        result,
    };
    let error = |code: ErrorCode, message: String| {
        respond(ResponseResult::Error { code, message })
    };

    if request.version != PROTOCOL_VERSION {
        return error(
            ErrorCode::VersionMismatch,
            format!(
                "server speaks protocol v{PROTOCOL_VERSION}, client sent v{}",
                request.version
            ),
        );
    }

    match &request.body {
        RequestBody::Register { workspace } => {
            let Some(session_id) = request.session_id.as_deref() else {
                return error(
                    ErrorCode::BadRequest,
                    "register requires a session_id (set TINYTERM_SESSION_ID)".to_string(),
                );
            };
            registry.register(session_id, workspace.as_deref());
            log::info!("session {session_id} registered (workspace {workspace:?})");
            bridge.invalidate();
            respond(ResponseResult::Registered {
                session_id: session_id.to_string(),
            })
        }
        RequestBody::Status { status } => {
            let Some(session_id) = request.session_id.as_deref() else {
                return error(
                    ErrorCode::BadRequest,
                    "status requires a session_id (set TINYTERM_SESSION_ID)".to_string(),
                );
            };
            if registry.set_status(session_id, *status) {
                log::info!("session {session_id} status -> {status:?}");
                bridge.invalidate();
                respond(ResponseResult::Ok)
            } else {
                error(
                    ErrorCode::UnknownSession,
                    format!("session {session_id} has not registered"),
                )
            }
        }
        RequestBody::SpawnPane {
            workspace,
            cwd: _,
            command: _,
        } => {
            // Session id for the NEW pane is generated server-side (two-phase
            // association, phase 1). Full wiring lands in M1.
            let new_session_id = generate_session_id();
            let env = [
                (
                    tinyterm_protocol::ENV_SESSION_ID.to_string(),
                    new_session_id.clone(),
                ),
                (
                    tinyterm_protocol::ENV_SOCKET.to_string(),
                    default_socket_path().display().to_string(),
                ),
            ];
            match bridge.spawn_pane(&new_session_id, &env, workspace.as_deref()) {
                Ok(pane_id) => {
                    registry.record_spawn(&new_session_id, workspace.as_deref(), pane_id);
                    bridge.invalidate();
                    respond(ResponseResult::Spawned {
                        session_id: new_session_id,
                        pane_id,
                    })
                }
                Err(err) => error(ErrorCode::Unsupported, format!("{err:#}")),
            }
        }
        RequestBody::Dialog { dialog } => {
            match bridge.show_dialog(request.session_id.as_deref(), dialog.clone()) {
                Ok(result) => respond(ResponseResult::Dialog { result }),
                Err(err) => error(ErrorCode::Unsupported, format!("{err:#}")),
            }
        }
    }
}

fn generate_session_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("tt-{}-{n}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::NoopBridge;
    use tinyterm_protocol::Status;

    /// End-to-end over a real unix socket: register + status round-trip.
    #[test]
    fn socket_round_trip() {
        let dir = std::env::temp_dir().join(format!("tinyterm-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("agent.sock");
        std::env::set_var(tinyterm_protocol::ENV_SOCKET, &sock);

        let handle = start_server(Arc::new(NoopBridge)).unwrap();
        assert_eq!(handle.socket_path, sock);

        let stream = UnixStream::connect(&sock).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = BufWriter::new(stream);

        let send = |writer: &mut BufWriter<UnixStream>,
                    reader: &mut BufReader<UnixStream>,
                    body: RequestBody|
         -> Response {
            let req = Request {
                version: PROTOCOL_VERSION,
                request_id: "t-1".to_string(),
                session_id: Some("sess-t".to_string()),
                body,
            };
            write_frame(writer, &req).unwrap();
            read_frame(reader).unwrap().unwrap()
        };

        let resp = send(&mut writer, &mut reader, RequestBody::Register { workspace: Some("ws".into()) });
        assert!(matches!(resp.result, ResponseResult::Registered { .. }));

        let resp = send(&mut writer, &mut reader, RequestBody::Status { status: Status::Blocked });
        assert!(matches!(resp.result, ResponseResult::Ok));
        assert_eq!(
            handle.registry.get("sess-t").unwrap().status,
            Status::Blocked
        );

        std::env::remove_var(tinyterm_protocol::ENV_SOCKET);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
