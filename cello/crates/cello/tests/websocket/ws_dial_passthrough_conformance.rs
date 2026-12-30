// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Modified by Ryuz Corp (Cello): a WebSocket dialed with fetch() passes
// through as the response. Apache-2.0.

// A black-box runner, not node code: it boots the binary, copies fixtures,
// and speaks raw WebSocket framing over TCP with wall-clock deadlines.
#![allow(clippy::disallowed_methods)]

//! An object returns the 101 it got from `fetch()` or `getTcpPort().fetch()`
//! as its own response: the client talks to the upstream, under the
//! subprotocol the upstream chose. The dialed socket used to have no way out
//! of the isolate, so the client's socket ended at once with 1006, and the
//! chosen subprotocol was missing from the response headers.

use super::common;
use base64::Engine as _;
use common::{announced, cello_command, forward_announce};
use sha1::{Digest, Sha1};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const PROTOCOL: &str = "v5.channel.k8s.io";
const TEXT: u8 = 0x1;
const BINARY: u8 = 0x2;
const CLOSE: u8 = 0x8;

struct TestNode {
    child: Child,
    public: String,
    _project: tempfile::TempDir,
}

impl TestNode {
    fn boot() -> Self {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ws-dial");
        let project = tempfile::Builder::new()
            .prefix("cello-ws-dial-")
            .tempdir()
            .expect("fixture tempdir");
        for file in ["wrangler.json", "worker.js"] {
            std::fs::copy(fixture.join(file), project.path().join(file)).expect("copy fixture");
        }
        let mut child = spawn(project.path());
        let mut stdout = child.stdout.take().expect("piped stdout");
        let stderr = child.stderr.take().expect("piped stderr");
        std::thread::spawn(move || {
            let _ = stdout.read_to_end(&mut Vec::new());
        });
        let lines: Arc<Mutex<Vec<String>>> = Arc::default();
        forward_announce(stderr, Arc::clone(&lines));
        let mut node = Self {
            child,
            public: String::new(),
            _project: project,
        };
        let start = Instant::now();
        loop {
            if let Some(status) = node.child.try_wait().expect("poll child") {
                panic!("cello dev exited during boot: {status}");
            }
            if let Some(addr) = announced(&lines, "cello listening on ") {
                if answers(&addr) {
                    node.public = addr;
                    return node;
                }
            }
            assert!(start.elapsed() < Duration::from_secs(120), "boot timed out");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn spawn(project: &Path) -> Child {
    cello_command(project, [("NO_COLOR", "1")])
        .arg("dev")
        .arg(project)
        .args(["--port", "0", "--no-watch", "--logs"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn cello dev")
}

impl Drop for TestNode {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn answers(addr: &str) -> bool {
    let Ok(mut stream) = TcpStream::connect(addr) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let request = format!("GET / HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    let mut reply = String::new();
    stream.write_all(request.as_bytes()).is_ok()
        && stream.read_to_string(&mut reply).is_ok()
        && reply.starts_with("HTTP/1.1 200")
}

fn read_head(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut byte = [0u8];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).expect("read head");
        head.push(byte[0]);
    }
    String::from_utf8(head).expect("head utf8")
}

fn header(head: &str, name: &str) -> Option<String> {
    head.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name)
            .then(|| value.trim().to_string())
    })
}

fn write_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8], mask: bool) {
    let mut frame = vec![0x80 | opcode];
    let bit = if mask { 0x80 } else { 0 };
    if payload.len() < 126 {
        frame.push(bit | payload.len() as u8);
    } else {
        frame.push(bit | 127);
        frame.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    }
    let key: [u8; 4] = if mask {
        [0x11, 0x22, 0x33, 0x44]
    } else {
        [0; 4]
    };
    if mask {
        frame.extend_from_slice(&key);
    }
    frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ key[i % 4]));
    stream.write_all(&frame).expect("write frame");
}

/// One whole frame, or `None` once the transport ended.
fn read_frame(stream: &mut TcpStream) -> Option<(u8, Vec<u8>)> {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).ok()?;
    let len = match head[1] & 0x7f {
        126 => {
            let mut ext = [0u8; 2];
            stream.read_exact(&mut ext).ok()?;
            u16::from_be_bytes(ext) as usize
        }
        127 => {
            let mut ext = [0u8; 8];
            stream.read_exact(&mut ext).ok()?;
            u64::from_be_bytes(ext) as usize
        }
        len => len as usize,
    };
    let mut key = [0u8; 4];
    if head[1] & 0x80 != 0 {
        stream.read_exact(&mut key).ok()?;
    }
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload).ok()?;
    for (index, byte) in payload.iter_mut().enumerate() {
        *byte ^= key[index % 4];
    }
    Some((head[0] & 0x0f, payload))
}

fn close(code: u16, reason: &str) -> Vec<u8> {
    [&code.to_be_bytes()[..], reason.as_bytes()].concat()
}

/// An upstream that selects a subprotocol, greets in the same write as its
/// 101, echoes every message, closes with 4001 on `bye`, and drops the
/// transport on `drop`. The close payloads it receives go to `closes`.
fn upstream() -> (String, mpsc::Receiver<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind upstream");
    let port = listener.local_addr().expect("upstream addr").port();
    let (sender, closes) = mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let sender = sender.clone();
            std::thread::spawn(move || serve(stream, &sender));
        }
    });
    (format!("http%3A%2F%2F127.0.0.1%3A{port}%2F"), closes)
}

fn serve(mut stream: TcpStream, closes: &mpsc::Sender<Vec<u8>>) {
    let head = read_head(&mut stream);
    assert_eq!(
        header(&head, "sec-websocket-protocol").as_deref(),
        Some(PROTOCOL),
        "the client's offer reaches the upstream"
    );
    let mut hasher = Sha1::new();
    hasher.update(header(&head, "sec-websocket-key").expect("key"));
    hasher.update(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let accept = base64::engine::general_purpose::STANDARD.encode(hasher.finalize());
    let mut opening = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {accept}\r\nSec-WebSocket-Protocol: {PROTOCOL}\r\n\r\n"
    )
    .into_bytes();
    opening.extend_from_slice(b"\x81\x05hello");
    stream.write_all(&opening).expect("write 101");
    while let Some((opcode, payload)) = read_frame(&mut stream) {
        match (opcode, payload.as_slice()) {
            (TEXT, b"bye") => write_frame(&mut stream, CLOSE, &close(4001, "over"), false),
            (TEXT, b"drop") => return,
            (CLOSE, _) => {
                let _ = closes.send(payload);
                return;
            }
            _ => write_frame(&mut stream, opcode, &payload, false),
        }
    }
}

fn client(node: &TestNode, target: &str) -> TcpStream {
    let mut stream = TcpStream::connect(&node.public).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .expect("read timeout");
    let request = format!(
        "GET /object?target={target} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\n\
         Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
         Sec-WebSocket-Version: 13\r\nSec-WebSocket-Protocol: {PROTOCOL}\r\n\r\n",
        node.public
    );
    stream.write_all(request.as_bytes()).expect("write request");
    let head = read_head(&mut stream);
    assert!(head.starts_with("HTTP/1.1 101"), "{head}");
    assert_eq!(
        header(&head, "sec-websocket-protocol").as_deref(),
        Some(PROTOCOL),
        "the upstream's choice reaches the client"
    );
    assert_eq!(
        read_frame(&mut stream),
        Some((TEXT, b"hello".to_vec())),
        "the greeting sent with the 101"
    );
    stream
}

#[test]
fn a_dialed_socket_passes_through_as_the_response() {
    let node = TestNode::boot();
    let (target, closes) = upstream();
    // Messages keep their kind and order in both directions, long after
    // the handler returned.
    let mut stream = client(&node, &target);
    let large: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
    for (opcode, payload) in [(TEXT, &b"hi"[..]), (BINARY, &[0, 255, 7]), (BINARY, &large)] {
        write_frame(&mut stream, opcode, payload, true);
        assert!(
            read_frame(&mut stream) == Some((opcode, payload.to_vec())),
            "echo of {} bytes",
            payload.len()
        );
    }
    std::thread::sleep(Duration::from_secs(2));
    write_frame(&mut stream, TEXT, b"still here", true);
    assert_eq!(
        read_frame(&mut stream),
        Some((TEXT, b"still here".to_vec())),
        "an idle socket stays open"
    );
    // The upstream's close reaches the client as it was sent.
    write_frame(&mut stream, TEXT, b"bye", true);
    assert_eq!(
        read_frame(&mut stream),
        Some((CLOSE, close(4001, "over"))),
        "the upstream's close"
    );

    // And the client's reaches the upstream.
    while closes.try_recv().is_ok() {}
    let mut stream = client(&node, &target);
    write_frame(&mut stream, CLOSE, &close(4002, "enough"), true);
    assert_eq!(
        closes.recv_timeout(Duration::from_secs(10)).ok(),
        Some(close(4002, "enough")),
        "the client's close"
    );

    // An upstream that vanishes is not a clean end.
    let mut stream = client(&node, &target);
    write_frame(&mut stream, TEXT, b"drop", true);
    if let Some((opcode, payload)) = read_frame(&mut stream) {
        assert_eq!(opcode, CLOSE);
        assert_eq!(payload[..2], 1011u16.to_be_bytes());
    }
}
