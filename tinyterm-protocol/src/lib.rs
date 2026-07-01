//! Wire protocol for the tinyterm agent control socket.
//!
//! This crate is the single source of truth for the JSON schema spoken between
//! `tinyterm-ctl` (or any agent-side client) and the in-process server in
//! `tinyterm-agent`. It deliberately has no wezterm dependencies.
//!
//! Framing: each message is a 4-byte big-endian length prefix followed by that
//! many bytes of UTF-8 JSON. Messages larger than [`MAX_FRAME_LEN`] are
//! rejected.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

/// Bumped on breaking schema changes. Carried in every request/response.
pub const PROTOCOL_VERSION: u16 = 1;

/// Env var holding the control-socket path, injected into spawned sessions.
pub const ENV_SOCKET: &str = "TINYTERM_SOCKET";
/// Env var holding the session id, injected into spawned sessions.
pub const ENV_SESSION_ID: &str = "TINYTERM_SESSION_ID";

/// Upper bound on a single frame, to bound memory per connection.
pub const MAX_FRAME_LEN: u32 = 1024 * 1024;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Working,
    Blocked,
    Done,
}

impl std::str::FromStr for Status {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "working" => Ok(Status::Working),
            "blocked" => Ok(Status::Blocked),
            "done" => Ok(Status::Done),
            other => Err(format!(
                "invalid status {other:?}; expected working|blocked|done"
            )),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u16,
    /// Client-generated correlation id, echoed back in the response.
    pub request_id: String,
    /// The reporting session, when known (from `TINYTERM_SESSION_ID`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub body: RequestBody,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RequestBody {
    /// A session opts in as agentic (and may name its workspace).
    Register {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace: Option<String>,
    },
    /// Report the 3-state status.
    Status { status: Status },
    /// Ask the GUI to spawn a new pane (env-injected with session id + socket).
    SpawnPane {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
        /// Argv to run; empty means the default shell.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        command: Vec<String>,
    },
    /// Pop a Tier-2 native dialog; blocks until the user answers.
    Dialog { dialog: DialogRequest },
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DialogRequest {
    Confirm {
        title: String,
        message: String,
    },
    Input {
        title: String,
        prompt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<String>,
    },
    Select {
        title: String,
        prompt: String,
        options: Vec<String>,
    },
    File {
        title: String,
        #[serde(default)]
        directories: bool,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub version: u16,
    /// Echo of the request's correlation id.
    pub request_id: String,
    pub result: ResponseResult,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ResponseResult {
    Ok,
    Registered {
        session_id: String,
    },
    Spawned {
        session_id: String,
        pane_id: u64,
    },
    Dialog {
        result: DialogResponse,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    VersionMismatch,
    Unsupported,
    UnknownSession,
    Internal,
}

/// A `None` payload means the user cancelled the dialog.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DialogResponse {
    Confirm { accepted: bool },
    Input { value: Option<String> },
    Select { index: Option<usize> },
    File { path: Option<String> },
}

/// Serialize `msg` as one length-prefixed JSON frame.
pub fn write_frame<W: Write, T: Serialize>(w: &mut W, msg: &T) -> std::io::Result<()> {
    let bytes = serde_json::to_vec(msg).map_err(std::io::Error::other)?;
    let len = u32::try_from(bytes.len()).map_err(std::io::Error::other)?;
    if len > MAX_FRAME_LEN {
        return Err(std::io::Error::other(format!(
            "frame of {len} bytes exceeds MAX_FRAME_LEN"
        )));
    }
    w.write_all(&len.to_be_bytes())?;
    w.write_all(&bytes)?;
    w.flush()
}

/// Read one frame. `Ok(None)` on clean EOF at a frame boundary.
pub fn read_frame<R: Read, T: DeserializeOwned>(r: &mut R) -> std::io::Result<Option<T>> {
    let mut len_buf = [0u8; 4];
    match r.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_be_bytes(len_buf);
    if len > MAX_FRAME_LEN {
        return Err(std::io::Error::other(format!(
            "incoming frame of {len} bytes exceeds MAX_FRAME_LEN"
        )));
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf)?;
    let msg = serde_json::from_slice(&buf).map_err(std::io::Error::other)?;
    Ok(Some(msg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_status_request() {
        let req = Request {
            version: PROTOCOL_VERSION,
            request_id: "42-1".to_string(),
            session_id: Some("sess-abc".to_string()),
            body: RequestBody::Status {
                status: Status::Blocked,
            },
        };
        let mut buf = Vec::new();
        write_frame(&mut buf, &req).unwrap();
        let mut cursor = std::io::Cursor::new(buf);
        let back: Request = read_frame(&mut cursor).unwrap().unwrap();
        assert_eq!(back.request_id, "42-1");
        assert!(matches!(
            back.body,
            RequestBody::Status {
                status: Status::Blocked
            }
        ));
        // clean EOF after the single frame
        let end: Option<Request> = read_frame(&mut cursor).unwrap();
        assert!(end.is_none());
    }

    #[test]
    fn unknown_fields_rejected() {
        let json = format!(
            r#"{{"version":{PROTOCOL_VERSION},"request_id":"1","body":{{"type":"status","status":"working"}},"surprise":true}}"#
        );
        assert!(serde_json::from_str::<Request>(&json).is_err());
    }

    #[test]
    fn dialog_round_trip() {
        let req = DialogRequest::Select {
            title: "t".into(),
            prompt: "p".into(),
            options: vec!["a".into(), "b".into()],
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains(r#""kind":"select""#));
        let resp = DialogResponse::Select { index: None };
        let json = serde_json::to_string(&resp).unwrap();
        let back: DialogResponse = serde_json::from_str(&json).unwrap();
        assert!(matches!(back, DialogResponse::Select { index: None }));
    }
}
