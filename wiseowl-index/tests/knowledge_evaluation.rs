use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use wiseowl_index::config::IndexerConfig;
use wiseowl_index::knowledge::QualificationManifest;
use wiseowl_index::service::{IndexCaller, IndexerService};
use wiseowl_memorydb::database::{Database, DbCaller, MemoryStore};
use wiseowl_memorydb::identity::{self, AdoptionPolicy, StoreDisposition};
use wiseowl_memorydb::{DbCapability, DbQuotaConfig};

fn collect_markdown(root: &Path, current: &Path, out: &mut Vec<(String, Vec<u8>, Option<u64>)>) {
    for entry in fs::read_dir(current).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().and_then(|v| v.to_str()) == Some("qualified") {
            continue;
        }
        if path.is_dir() {
            collect_markdown(root, &path, out);
        } else if path.extension().and_then(|v| v.to_str()) == Some("md") {
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push((relative, fs::read(path).unwrap(), None));
        }
    }
}

fn setup() -> (
    IndexerService<wiseowl_index::HostMemoryDbBackend<MemoryStore>>,
    IndexCaller,
    u64,
    Vec<(String, Vec<u8>, Option<u64>)>,
    QualificationManifest,
) {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let corpus = repo.join("docs/wiseowl/informations");
    let manifest_text = fs::read_to_string(corpus.join("qualification.tsv")).unwrap();
    let manifest = QualificationManifest::parse(&manifest_text).unwrap();
    let mut listing = Vec::new();
    collect_markdown(&corpus, &corpus, &mut listing);

    let db = Database::<MemoryStore>::open_memory(DbQuotaConfig::default()).unwrap();
    let identity_dir = tempfile::tempdir().unwrap();
    let mut storage = identity::host::HostIdentityStorage::open(identity_dir.path()).unwrap();
    let identity = identity::ensure_identity(
        &mut storage,
        StoreDisposition::Fresh,
        AdoptionPolicy::Disabled,
        |bytes| {
            bytes.fill(9);
            Ok(())
        },
        |_| Ok(()),
    )
    .unwrap();
    let mut db = db;
    db.bind_identity_context(identity);
    let mut service = IndexerService::new(db, IndexerConfig::default());
    let caller = IndexCaller::user(1);
    let mut db_caller = DbCaller::user(1);
    db_caller.caps = db_caller.caps.grant(DbCapability::ReadPayload);
    service.backend.caller = db_caller;
    let root_id = service
        .register_root(&caller, corpus.to_string_lossy().into_owned(), true, 16)
        .unwrap();
    let ingest_start = Instant::now();
    let report = service
        .scan_qualified_listing(&caller, root_id, &listing, &manifest)
        .unwrap();
    println!(
        "OWL-KNOWLEDGE-02 ingestion: accepted={} rejected={} chunks={} token_cap_chunks={} avg_chunk_tokens={:.1} max_chunk_tokens={} ingest_ms={}",
        report.documents_accepted,
        report.documents_rejected,
        report.chunks_generated,
        report.chunks_at_token_limit,
        service.stats().chunk_tokens_total as f64 / service.stats().chunks_created.max(1) as f64,
        service.stats().max_chunk_tokens,
        ingest_start.elapsed().as_millis()
    );
    assert_eq!(report.documents_accepted, 48);
    assert_eq!(report.documents_rejected, 2);
    (service, caller, root_id, listing, manifest)
}

#[test]
fn qualified_corpus_evaluation_runs_against_real_index() {
    let (mut service, caller, _root_id, _listing, _manifest) = setup();
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let eval =
        fs::read_to_string(repo.join("docs/wiseowl/OWL-KNOWLEDGE-02-evaluation.tsv")).unwrap();
    let query_start = Instant::now();
    let mut relevant = 0u32;
    let mut first = 0u32;
    let mut no_result_correct = 0u32;
    let mut no_result_total = 0u32;
    let mut duplicate_hits = 0u32;
    let mut hit_count = 0u32;
    let mut reciprocal_rank_sum = 0.0f64;
    for line in eval
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let fields: Vec<_> = line.split('\t').collect();
        let question = fields[1];
        let expected = fields[2];
        let wants_result = fields[3] == "yes";
        let hits = service.search_lexical(&caller, question, 5).unwrap();
        hit_count += hits.len() as u32;
        for pair in hits.windows(2) {
            if pair[0].memory_id == pair[1].memory_id {
                duplicate_hits += 1;
            }
        }
        if wants_result {
            if let Some(rank) = hits.iter().position(|hit| hit.document_id == expected) {
                relevant += 1;
                first += u32::from(rank == 0);
                reciprocal_rank_sum += 1.0 / (rank as f64 + 1.0);
            }
        } else {
            no_result_total += 1;
            if hits.is_empty() {
                no_result_correct += 1;
            }
        }
    }
    println!(
        "OWL-KNOWLEDGE-02 evaluation: recall@1={:.3} recall@5={:.3} mrr={:.3} no_result_accuracy={:.3} duplicate_rate={:.3} query_ms={}",
        first as f64 / 46.0,
        relevant as f64 / 46.0,
        reciprocal_rank_sum / 46.0,
        no_result_correct as f64 / no_result_total as f64,
        duplicate_hits as f64 / hit_count.max(1) as f64,
        query_start.elapsed().as_millis()
    );
    assert_eq!(no_result_correct, no_result_total);
    assert!(service.stats().files_indexed >= 46);
}

#[test]
fn qualified_ingestion_is_idempotent_and_updates_changed_sources() {
    let (mut service, caller, root_id, listing, manifest) = setup();
    let first_generation_count = service.stats().database_generations_created;
    service
        .scan_qualified_listing(&caller, root_id, &listing, &manifest)
        .unwrap();
    assert_eq!(
        service.stats().database_generations_created,
        first_generation_count
    );

    let mut changed = listing.clone();
    let target = changed
        .iter_mut()
        .find(|(path, _, _)| {
            path.ends_with("wok-rust-001-rust-ownership-borrowing-and-lifetimes.md")
        })
        .unwrap();
    target.1.extend_from_slice(b"\n\nqualified_change_marker\n");
    service
        .scan_qualified_listing(&caller, root_id, &changed, &manifest)
        .unwrap();
    assert!(service.stats().database_generations_created > first_generation_count);
    let hits = service
        .search_lexical(&caller, "qualified_change_marker", 5)
        .unwrap();
    assert!(!hits.is_empty());
    assert_eq!(hits[0].document_id, "WOK-RUST-001");
    service
        .scan_qualified_listing(&caller, root_id, &listing, &manifest)
        .unwrap();
    assert!(service
        .search_lexical(&caller, "qualified_change_marker", 5)
        .unwrap()
        .is_empty());
}

#[test]
#[ignore = "requires isolated OWL-HOST-01 daemons"]
fn live_linux_index() {
    use wiseowl_index::protocol::{IndexRequest, IndexResponse};
    let path = std::env::var_os("WISEOWL_INDEX_SOCKET").unwrap();
    let mut times = Vec::new();
    let (mut first, mut relevant, mut rr, mut absent) = (0, 0, 0.0, 0);
    wiseowl_runtime::block_on(async {
        let mut stream = wiseowl_runtime::tokio::net::UnixStream::connect(path)
            .await
            .unwrap();
        for line in include_str!("../../docs/wiseowl/OWL-KNOWLEDGE-02-evaluation.tsv")
            .lines()
            .filter(|s| !s.starts_with('#') && !s.is_empty())
        {
            let fields: Vec<_> = line.split('\t').collect();
            let req = IndexRequest::SearchText {
                text: fields[1].into(),
                limit: 5,
            };
            let start = Instant::now();
            wiseowl_runtime::write_frame(&mut stream, &bincode::serialize(&req).unwrap())
                .await
                .unwrap();
            let frame = wiseowl_runtime::read_frame(&mut stream)
                .await
                .unwrap()
                .unwrap();
            let IndexResponse::Search { hits, .. } = bincode::deserialize(&frame).unwrap() else {
                panic!("index error")
            };
            times.push(start.elapsed().as_micros());
            if fields[3] == "no" {
                absent += usize::from(hits.is_empty());
            } else if let Some(rank) = hits.iter().position(|h| h.document_id == fields[2]) {
                first += usize::from(rank == 0);
                relevant += 1;
                rr += 1.0 / (rank + 1) as f64;
            }
        }
    });
    times.sort_unstable();
    println!("live recall@1={first}/46 recall@5={relevant}/46 mrr={:.3} no_result={absent}/4 median_us={} p95_us={}",rr/46.0,times[25],times[47]);
    assert_eq!(times.len(), 50);
    assert!(first >= 29 && relevant >= 33 && absent == 4);
}

#[test]
#[ignore = "requires isolated OWL-HOST-01 daemons"]
fn live_alias_evaluation() {
    use wiseowl_index::protocol::{IndexRequest, IndexResponse};
    let path = std::env::var_os("WISEOWL_INDEX_SOCKET").unwrap();
    wiseowl_runtime::block_on(async {
        let mut stream = wiseowl_runtime::tokio::net::UnixStream::connect(path)
            .await
            .unwrap();
        for line in include_str!("../../docs/wiseowl/OWL-REFINEMENT-01-aliases.tsv")
            .lines()
            .filter(|s| !s.starts_with('#'))
        {
            let fields: Vec<_> = line.split('\t').collect();
            let request = IndexRequest::SearchText {
                text: fields[2].into(),
                limit: 5,
            };
            let start = Instant::now();
            wiseowl_runtime::write_frame(&mut stream, &bincode::serialize(&request).unwrap())
                .await
                .unwrap();
            let frame = wiseowl_runtime::read_frame(&mut stream)
                .await
                .unwrap()
                .unwrap();
            let IndexResponse::Search { hits, .. } = bincode::deserialize(&frame).unwrap() else {
                panic!("index error")
            };
            let rank = hits
                .iter()
                .position(|hit| hit.document_id == fields[3])
                .map_or(0, |index| index + 1);
            println!(
                "alias\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                fields[0],
                fields[1],
                fields[2],
                fields[3],
                rank,
                hits.len(),
                start.elapsed().as_micros()
            );
        }
    });
}
