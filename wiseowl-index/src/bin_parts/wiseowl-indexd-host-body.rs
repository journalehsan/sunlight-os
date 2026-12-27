use std::io;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::net::{UnixListener, UnixStream};
use wiseowl_platform::{
    admin_uid, monotonic_ms, peer_credentials_fd, prepare_socket, WiseOwlPaths,
};
use wiseowl_runtime::tokio;

use wiseowl_index::memorydb_backend::TokioMemoryDbBackend;
use wiseowl_index::protocol::{IndexRequest, IndexResponse};
use wiseowl_index::service::{IndexCaller, IndexerService};
use wiseowl_index::{IndexHealth, IndexerConfig};
type HostSvc = IndexerService<TokioMemoryDbBackend>;

fn main() -> io::Result<()> {
    wiseowl_runtime::block_on(async_main())
}

async fn async_main() -> io::Result<()> {
    let paths = WiseOwlPaths::from_env();
    paths.ensure_private().expect("create Wise Owl XDG paths");
    let socket = std::env::var("WISEOWL_INDEX_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| paths.socket("index"));
    let state_dir = std::env::var("WISEOWL_INDEX_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| paths.service_state("index"));
    let memorydb_socket = std::env::var("WISEOWL_MEMORYDB_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| paths.socket("memorydb"));

    if let Some(parent) = PathBuf::from(&socket).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::create_dir_all(&state_dir)?;
    prepare_socket(&socket).expect("prepare socket");

    let mut svc = IndexerService::with_backend(
        TokioMemoryDbBackend::new(memorydb_socket.clone()),
        IndexerConfig::default(),
    );

    if let Some(root) = std::env::var_os("WISEOWL_QUALIFIED_ROOT") {
        let snapshot = state_dir.join("qualified.owis");
        svc = tokio::task::spawn_blocking(move || provision(svc, root.into(), snapshot)).await??;
    } else if let Ok(home) = std::env::var("HOME") {
        let caller = IndexCaller::user(1);
        let _ = svc.maybe_register_documents_root(&caller, &home);
    }

    let svc = Arc::new(Mutex::new(svc));
    let listener = UnixListener::bind(&socket)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        .expect("socket permissions");
    eprintln!(
        "wiseowl-indexd listening on {} (state {})",
        socket.display(),
        state_dir.display()
    );
    eprintln!(
        "endpoint wiseowl.index.v1 — Phase 3.5 (Tokio UDS MemoryDB backend {})",
        memorydb_socket.display()
    );
    eprintln!("content digest: SHA-256 v1 | manifest: v2");

    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            _ = tasks.join_next(), if !tasks.is_empty() => {}
            result = listener.accept(), if tasks.len() < 32 => {
                let (stream, _) = result?;
                let svc = Arc::clone(&svc);
                tasks.spawn_local(async move {
                    if let Err(error) = handle_client(stream, svc).await {
                        eprintln!("client error: {error}");
                    }
                });
            }
            _ = tokio::signal::ctrl_c() => {
                eprintln!("wiseowl-indexd shutting down");
                break;
            }
            _ = terminate.recv() => {
                eprintln!("wiseowl-indexd shutting down");
                break;
            }
        }
    }
    tasks.shutdown().await;
    drop(listener);
    std::fs::remove_file(&socket)?;
    Ok(())
}

async fn handle_client(mut stream: UnixStream, svc: Arc<Mutex<HostSvc>>) -> io::Result<()> {
    let peer = peer_credentials_fd(stream.as_raw_fd())?;
    if peer.uid != unsafe { libc::geteuid() } {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unauthorized peer",
        ));
    }
    let qualified = std::env::var_os("WISEOWL_QUALIFIED_ROOT").is_some();
    let caller = if admin_uid() == Some(peer.uid) {
        IndexCaller::admin()
    } else {
        IndexCaller::user(peer.uid as u64)
    };
    loop {
        let frame = match wiseowl_runtime::read_frame(&mut stream).await? {
            Some(r) => r,
            None => return Ok(()),
        };
        let req: IndexRequest = bincode::deserialize(&frame)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if qualified
            && matches!(
                req,
                IndexRequest::RegisterRoot { .. }
                    | IndexRequest::RemoveRoot { .. }
                    | IndexRequest::StartScan { .. }
                    | IndexRequest::RetrySource { .. }
                    | IndexRequest::ReindexSource { .. }
                    | IndexRequest::ForgetSource { .. }
            )
        {
            let response = IndexResponse::from_error(wiseowl_index::IndexError::Unauthorized(
                "qualified root is managed at startup",
            ));
            let bytes = bincode::serialize(&response).map_err(io::Error::other)?;
            wiseowl_runtime::write_frame(&mut stream, &bytes).await?;
            continue;
        }
        let svc_ref = Arc::clone(&svc);
        let caller = caller.clone();
        let response = tokio::task::spawn_blocking(move || {
            let mut guard = svc_ref.lock().expect("svc mutex");
            guard.set_now_ns(monotonic_ms().saturating_mul(1_000_000).max(1));
            let mut response = dispatch(&mut guard, &caller, req);
            if qualified {
                if let IndexResponse::Search { hits, .. } = &mut response {
                    hits.retain(|hit| {
                        hit.source_id.is_some_and(|id| {
                            guard.is_active_qualified_source(&caller, id, &hit.source_path)
                        })
                    });
                }
            }
            response
        })
        .await
        .map_err(|e| io::Error::new(io::ErrorKind::Interrupted, e))?;
        let bytes = bincode::serialize(&response)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        wiseowl_runtime::write_frame(&mut stream, &bytes).await?;
    }
}

fn dispatch(svc: &mut HostSvc, caller: &IndexCaller, req: IndexRequest) -> IndexResponse {
    match req {
        IndexRequest::RegisterRoot {
            path,
            owner: _,
            recursive,
            maximum_depth,
        } => match svc.register_root(caller, path, recursive, maximum_depth) {
            Ok(id) => IndexResponse::RootId(id),
            Err(e) => IndexResponse::from_error(e),
        },
        IndexRequest::RemoveRoot { root_id } => match svc.remove_root(caller, root_id) {
            Ok(()) => IndexResponse::Ok,
            Err(e) => IndexResponse::from_error(e),
        },
        IndexRequest::ListRoots => match svc.list_roots(caller) {
            Ok(r) => IndexResponse::Roots(r),
            Err(e) => IndexResponse::from_error(e),
        },
        IndexRequest::StartScan { root_id } => match svc.start_scan(caller, root_id) {
            Ok(()) => IndexResponse::ScanStarted,
            Err(e) => IndexResponse::from_error(e),
        },
        IndexRequest::GetScanStatus => IndexResponse::ScanStatus {
            scanning: svc.engine.scanning,
            last_scan_ns: svc.state.last_successful_scan_ns,
        },
        IndexRequest::ListSources { offset, limit } => {
            match svc.list_sources(caller, offset, limit) {
                Ok((items, more)) => IndexResponse::Sources { items, more },
                Err(e) => IndexResponse::from_error(e),
            }
        }
        IndexRequest::InspectSource { source_id } => match svc.inspect_source(caller, source_id) {
            Ok(s) => IndexResponse::Source(s),
            Err(e) => IndexResponse::from_error(e),
        },
        IndexRequest::RetrySource { source_id } | IndexRequest::ReindexSource { source_id } => {
            match svc.reindex_source(caller, source_id) {
                Ok(()) => IndexResponse::Ok,
                Err(e) => IndexResponse::from_error(e),
            }
        }
        IndexRequest::ForgetSource { source_id, dry_run } => {
            match svc.forget_source(caller, source_id, dry_run) {
                Ok((deleted, more)) => IndexResponse::Forget { deleted, more },
                Err(e) => IndexResponse::from_error(e),
            }
        }
        IndexRequest::TokenizeText { text } => match svc.tokenize_text(caller, &text) {
            Ok((tid, tver, tokens)) => IndexResponse::Tokens {
                tokenizer_id: tid,
                tokenizer_version: tver,
                tokens,
            },
            Err(e) => IndexResponse::from_error(e),
        },
        IndexRequest::QualifiedEvidence(locators) => match svc.qualified_evidence(caller, &locators) {
            Ok(chunks) => IndexResponse::QualifiedEvidence(chunks),
            Err(error) => IndexResponse::from_error(error),
        },
        IndexRequest::SearchEvidence { text, limit } => {
            match svc.search_lexical_evidence(caller, &text, limit.min(32)) {
                Ok(hits) => IndexResponse::Search {
                    label: "lexical evidence".into(),
                    hits,
                },
                Err(e) => IndexResponse::from_error(e),
            }
        }
        IndexRequest::SearchText { text, limit } => {
            match svc.search_lexical(caller, &text, limit) {
                Ok(hits) => IndexResponse::Search {
                    label: "lexical relevance (not intelligence or confidence)".into(),
                    hits,
                },
                Err(e) => IndexResponse::from_error(e),
            }
        }
        IndexRequest::GetStats => IndexResponse::Stats(svc.stats()),
        IndexRequest::GetHealth => {
            svc.refresh_memorydb_health();
            IndexResponse::Health(svc.health())
        }
        IndexRequest::GetTransport => IndexResponse::Transport(svc.transport_info()),
        IndexRequest::GetMemoryDb => match svc.memorydb_health() {
            Ok(h) => IndexResponse::MemoryDb {
                ready: h.ready,
                state: h.state,
                generation: h.database_generation,
            },
            Err(e) => IndexResponse::from_error(e),
        },
        IndexRequest::GetPending => IndexResponse::Pending {
            count: svc.pending_count(),
        },
        IndexRequest::Reconcile => match svc.reconcile(caller) {
            Ok(n) => IndexResponse::Reconciled { count: n },
            Err(e) => IndexResponse::from_error(e),
        },
        IndexRequest::GetDigest { source_id } => match svc.digest_info(caller, source_id) {
            Ok((d, rev, mv, _legacy_present)) => IndexResponse::Digest {
                algorithm: d.algorithm.as_str().into(),
                version: d.version,
                hex_abbrev: d.abbreviated_hex(),
                source_revision: rev,
                manifest_version: mv,
            },
            Err(e) => IndexResponse::from_error(e),
        },
    }
}

#[allow(dead_code)]
fn _types() {
    let _: Option<IndexHealth> = None;
}

// Finish the entire qualified scan before publishing the listening socket.
fn provision(mut svc: HostSvc, root: PathBuf, snapshot: PathBuf) -> io::Result<HostSvc> {
    use std::fs;
    use std::io::Write;
    use wiseowl_index::{knowledge::QualificationManifest, operational_state, source::SourceState};
    let invalid = |e| io::Error::other(format!("qualified scan: {e:?}"));
    let root = root.canonicalize()?;
    let quotas = &svc.engine.config.quotas;
    if root.join("qualification.tsv").metadata()?.len() > quotas.max_parse_bytes_per_scan {
        return Err(io::Error::other("manifest too large"));
    }
    let manifest =
        QualificationManifest::parse(&fs::read_to_string(root.join("qualification.tsv"))?)
            .map_err(invalid)?;
    let mut listing = Vec::new();
    for entry in manifest.entries().iter().filter(|e| e.status.eligible()) {
        let path = match root.join(&entry.relative_path).canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if !path.starts_with(&root)
            || !path.is_file()
            || path.metadata()?.len() > quotas.max_file_size_bytes
            || listing.len() >= quotas.max_files_parsed_per_scan as usize
        {
            return Err(io::Error::other("invalid qualified source path"));
        }
        listing.push((entry.relative_path.clone(), fs::read(path)?, None));
    }
    listing.sort_by(|a, b| a.0.cmp(&b.0));
    if !manifest.entries().iter().any(|entry| entry.status.eligible()) {
        return Err(io::Error::other("empty qualification manifest"));
    }
    if snapshot.try_exists()? {
        if snapshot.metadata()?.len() > 2 * 1024 * 1024 {
            return Err(io::Error::other("oversized operational state"));
        }
        svc.state = operational_state::decode_state(&fs::read(&snapshot)?).map_err(invalid)?;
    }
    let caller = IndexCaller::user(wiseowl_platform::effective_uid() as u64);
    if svc.state.sources.values().any(|source| {
        source.owner != caller.owner
    }) {
        return Err(io::Error::other(
            "source owner changed; use a fresh isolated profile",
        ));
    }
    let root_path = root.display().to_string();
    let id = match svc.list_roots(&caller).map_err(invalid)?.iter().rev().find(|r| r.path == root_path) {
        Some(registered) => registered.root_id,
        None => svc.register_root(&caller, root_path, true, 16).map_err(invalid)?,
    };
    svc.scan_qualified_listing(&caller, id, &listing, &manifest)
        .map_err(invalid)?;
    let mut chunks = 0;
    for (path, _, _) in &listing {
        let source = svc
            .state
            .get_by_path(id, path)
            .filter(|s| s.state == SourceState::Indexed)
            .ok_or_else(|| io::Error::other(format!("incomplete import: {path}")))?;
        use wiseowl_index::IndexMemoryDb;
        let doc = source
            .document_memory_id
            .and_then(|id| wiseowl_memory::MemoryId::from_raw(id).ok())
            .ok_or_else(|| io::Error::other("missing document id"))?;
        let record = svc.backend.get_record(doc, false).map_err(invalid)?;
        if record.provenance.source_id != Some(source.source_id)
            || record.owner != caller.owner
            || record.revision != source.source_revision
            || !matches!(record.attributes.get("content_digest"),
                Some(wiseowl_memorydb::attributes::AttributeValue::Text(digest)) if *digest == source.content_digest.to_hex())
        {
            return Err(io::Error::other(format!(
                "MemoryDB snapshot mismatch: {path}"
            )));
        }
        chunks += source.chunk_count;
    }
    let tmp = snapshot.with_extension("tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&operational_state::encode_state(&svc.state).map_err(invalid)?)?;
    file.sync_all()?;
    fs::rename(tmp, &snapshot)?;
    fs::File::open(snapshot.parent().unwrap())?.sync_all()?;
    eprintln!(
        "qualified documents={} chunks={chunks} generations={} unchanged={}",
        listing.len(),
        svc.stats().database_generations_created,
        svc.stats().files_unchanged
    );
    Ok(svc)
}
