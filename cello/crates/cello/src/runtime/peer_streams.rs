// Not part of ryuzcorp/cello, added here. See MODIFICATIONS.md.
// Copyright 2026 Ryuz Corp. Apache-2.0 license.

//! RPC streams between servers.
//!
//! A stream that crosses RPC stays where it was made and travels as an id: a
//! stub of the object that made it, or an upload of the Worker that did
//! ([`crate::stub_table`], [`crate::upload_table`]). The marker names the
//! server too. A receiver elsewhere opens an upload of its own, and this
//! server fetches the bytes into it with one request per stream. Everything
//! past that upload is what a receiver on the same server has.
//!
//! An id is given out once. The body of the answer is the stream: it ends
//! cleanly only if the stream did, and a receiver that leaves drops it, which
//! cancels the source. Bytes of an object leave through its output gate, like
//! any other answer it gives.

use crate::engine_api::HttpChunkStream;
use crate::engine_api::RpcData;
use crate::host_channels::RpcStubReq;
use crate::host_channels::StubOperation;
use crate::host_channels::STUB_CALL_TX;
use crate::stub_table::OrphanedStub;
use crate::stub_table::ReleaseAction;
use crate::upload_table;
use cello_logic::isolate::HeapId;
use futures_util::StreamExt;
use std::future::Future;
use std::sync::OnceLock;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

/// How long a stream may be on its way to a receiver that never takes it.
/// Longer than any call waits for its turn.
const UNRECEIVED_MS: u64 = 5 * 60 * 1_000;
const UNRECEIVED_PASS: Duration = Duration::from_secs(30);

/// The stream `id` of the server `node`, asked for by an isolate here. Its
/// bytes belong into the upload `upload`.
pub struct PeerStreamReq {
    pub node: String,
    pub id: String,
    pub upload: String,
}

static PEER_STREAMS: OnceLock<(String, UnboundedSender<PeerStreamReq>)> = OnceLock::new();

/// Name this server and the channel its isolates ask on.
pub fn set_peer_streams(node: String, tx: UnboundedSender<PeerStreamReq>) {
    let _ = PEER_STREAMS.set((node, tx));
}

pub(crate) fn this_node() -> Option<&'static str> {
    PEER_STREAMS.get().map(|(node, _)| node.as_str())
}

/// Ask for the stream `id` of `node`. Returns the local upload it arrives in.
pub(crate) fn receive(node: String, id: String) -> Result<String, String> {
    let (_, tx) = PEER_STREAMS.get().ok_or("no peer stream channel")?;
    let upload = upload_table::create_upload(crate::pool::next_heap_id())
        .map_err(|_| upload_table::cap_error())?;
    let request = PeerStreamReq {
        node,
        id,
        upload: upload.clone(),
    };
    if tx.send(request).is_err() {
        upload_table::finish_upload(&upload);
    }
    Ok(upload)
}

/// Copy the body `open` answers into `upload`. Every way out ends the upload,
/// and only the clean end of the body ends it cleanly. A receiver that leaves
/// drops the body at once, however quiet the source is.
pub async fn fill(
    upload: String,
    open: impl Future<Output = Result<HttpChunkStream, String>>,
) -> Result<(), String> {
    struct Finish(String);
    impl Drop for Finish {
        fn drop(&mut self) {
            upload_table::finish_upload(&self.0);
        }
    }
    let upload = Finish(upload);
    let copy = async {
        let mut body = open.await?;
        while let Some(chunk) = body.next().await {
            for part in chunk?.chunks(upload_table::UPLOAD_CHUNK_MAX_BYTES) {
                upload_table::push_upload(&upload.0, part.to_vec()).await?;
            }
        }
        upload_table::close_upload(&upload.0);
        Ok(())
    };
    crate::asyncrt::select_biased! {
        "a reader that is gone ends the copy, even when the next part is there";
        () = upload_table::upload_receiver_gone(&upload.0) => Ok(()),
        copied = copy => copied,
    }
}

/// A stream of this server that another one reads. Dropping it ends the hold,
/// which cancels a source that is not done.
struct Outgoing {
    id: String,
    holder: HeapId,
    /// The object that made it. A stream of a Worker has none: its isolate
    /// pushes into an upload instead.
    owner: Option<String>,
}

impl Outgoing {
    fn claim(id: &str) -> Option<Self> {
        let holder = crate::pool::next_heap_id();
        let owner = if upload_table::claim_upload(id, holder) {
            None
        } else {
            Some(crate::stub_table::claim_host_stream(id, holder)?)
        };
        Some(Self {
            id: id.to_string(),
            holder,
            owner,
        })
    }

    async fn next(&self) -> Result<Option<Vec<u8>>, String> {
        let Some(scope) = &self.owner else {
            let chunk = upload_table::pull_upload(&self.id).await?;
            return Ok((!chunk.done).then_some(chunk.bytes));
        };
        let (reply, answer) = tokio::sync::oneshot::channel();
        let request = RpcStubReq {
            scope: scope.clone(),
            stub_id: self.id.clone(),
            operation: StubOperation::Call {
                path: vec!["__cello$bytes".to_string()],
                args: None,
            },
            caller: Some(self.holder),
            order: None,
            reply,
        };
        let tx = STUB_CALL_TX.get().ok_or("no RPC stub channel")?;
        tx.send(request).map_err(|_| "no RPC stub channel")?;
        let answer = answer.await.map_err(|_| "the stream read was dropped")?;
        match answer.map_err(|error| format!("{error:#}"))? {
            RpcData::V8(bytes) => match bytes.split_first() {
                Some((2, chunk)) => Ok(Some(chunk.to_vec())),
                Some((3, _)) => Ok(None),
                _ => Err("the stream failed at its source".to_string()),
            },
            RpcData::Json(_) => Err("the stream answered no bytes".to_string()),
        }
    }
}

impl Drop for Outgoing {
    fn drop(&mut self) {
        let Some(_) = &self.owner else {
            return upload_table::cancel_upload(&self.id);
        };
        let released = crate::stub_table::release_host_stub_hold(&self.id, self.holder);
        if let ReleaseAction::Route {
            scope_epoch: (scope, epoch),
        } = released
        {
            crate::pool::route_stub_releases(vec![OrphanedStub {
                id: self.id.clone(),
                scope,
                epoch,
            }]);
        }
    }
}

/// The stream `id` of this server, for the one server that asks first.
pub fn serve(id: &str) -> Option<HttpChunkStream> {
    let outgoing = Outgoing::claim(id)?;
    let chunks = futures_util::stream::unfold(Some(outgoing), |outgoing| async {
        let outgoing = outgoing?;
        match outgoing.next().await {
            Ok(Some(bytes)) => Some((Ok(bytes), Some(outgoing))),
            Ok(None) => None,
            Err(error) => Some((Err(error), None)),
        }
    });
    Some(Box::pin(chunks))
}

/// Dispose the streams that reached no receiver, for as long as the server
/// runs.
pub async fn release_unreceived() {
    loop {
        crate::asyncrt::sleep(UNRECEIVED_PASS).await;
        let before_ms = crate::asyncrt::mono_ms().saturating_sub(UNRECEIVED_MS);
        crate::pool::route_stub_releases(crate::stub_table::release_unreceived_streams(before_ms));
    }
}
