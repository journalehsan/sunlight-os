use std::fs;
use std::path::Path;

use wiseowl_brain::chat::{ChatOutcome, GroundedChat, IndexKnowledgeRetriever, ResponseMode};
use wiseowl_brain::synthesis::{
    Assertion, Claim, Concept, Disposition, Facet, Knowledge, Object, Predicate, Proposition,
    REVIEWED_V1,
};
use wiseowl_index::config::IndexerConfig;
use wiseowl_index::digest::digest_bytes;
use wiseowl_index::knowledge::QualificationManifest;
use wiseowl_index::operational_state::{decode_state, encode_state};
use wiseowl_index::service::{IndexCaller, IndexerService};
use wiseowl_index::HostMemoryDbBackend;
use wiseowl_memorydb::database::{Database, DbCaller, FsStore};
use wiseowl_memorydb::identity::{self, AdoptionPolicy, LoadedIdentity, StoreDisposition};
use wiseowl_memorydb::{DbCapability, DbQuotaConfig};

type Service = IndexerService<HostMemoryDbBackend<FsStore>>;
type Listing = Vec<(String, Vec<u8>, Option<u64>)>;

fn setup(path: &Path) -> (LoadedIdentity, IndexCaller) {
    let mut storage = identity::host::HostIdentityStorage::open(path).unwrap();
    let identity = identity::ensure_identity(
        &mut storage,
        StoreDisposition::Fresh,
        AdoptionPolicy::Disabled,
        |bytes| {
            bytes.fill(33);
            Ok(())
        },
        |_| Ok(()),
    )
    .unwrap();
    (identity, IndexCaller::user(1))
}

fn open(path: &Path, identity: LoadedIdentity) -> Service {
    let mut db = Database::open_fs(path, DbQuotaConfig::default()).unwrap();
    db.bind_identity_context(identity);
    let mut service = IndexerService::new(db, IndexerConfig::default());
    let mut caller = DbCaller::user(1);
    caller.caps = caller.caps.grant(DbCapability::ReadPayload);
    service.backend.caller = caller;
    service
}

fn corpus() -> (QualificationManifest, Listing) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/wiseowl/informations");
    let manifest =
        QualificationManifest::parse(&fs::read_to_string(root.join("qualification.tsv")).unwrap())
            .unwrap();
    let listing = manifest
        .entries()
        .iter()
        .map(|entry| {
            (
                entry.relative_path.clone(),
                fs::read(root.join(&entry.relative_path)).unwrap(),
                None,
            )
        })
        .collect();
    (manifest, listing)
}

#[test]
fn frozen_cases_select_supported_facets_in_real_qualified_index() {
    let dir = tempfile::tempdir().unwrap();
    let (identity, caller) = setup(dir.path());
    let mut index = open(dir.path(), identity);
    let root = index
        .register_root(&caller, "/fixture/corpus".into(), true, 16)
        .unwrap();
    let (manifest, listing) = corpus();
    let report = index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    assert_eq!(
        (report.documents_accepted, report.chunks_generated),
        (48, 385)
    );

    let fixture = include_str!("../../docs/wiseowl/OWL-SYNTHESIS-01/cases.tsv");
    for line in fixture.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut index, caller.clone()));
        let (reply, trace) = fields[4]
            .split('|')
            .map(|question| chat.respond_independently(question, REVIEWED_V1, || 0))
            .last()
            .unwrap();
        let expected = fields[2];
        if expected == "Greeting" {
            assert_eq!(reply.mode, ResponseMode::LocalGreeting);
            assert!(trace.is_none());
            continue;
        }
        let trace = trace.unwrap();
        match expected {
            "Unsupported" => assert_eq!(reply.outcome, ChatOutcome::NoResult),
            "Clarification" => assert_eq!(trace.plan.disposition, Disposition::Clarification),
            "Insufficient" => assert_eq!(trace.plan.disposition, Disposition::Insufficient),
            "Fallback" => assert_eq!(reply.mode, ResponseMode::FallbackExtractive),
            shape => {
                assert_eq!(
                    reply.mode,
                    ResponseMode::IndependentSynthesis,
                    "{line}: {trace:?}"
                );
                assert_eq!(format!("{:?}", trace.plan.intent.unwrap()), shape);
                let claims: Vec<_> = trace.plan.claims().collect();
                for id in fields[3].split(',') {
                    assert!(
                        claims.iter().any(|c| c.claim.id == id),
                        "{line}: missing {id}"
                    );
                }
                for claim in claims {
                    assert!(!claim.evidence.is_empty());
                    for e in &claim.evidence {
                        let source = &listing.iter().find(|row| row.0 == e.source_path).unwrap().1;
                        assert_eq!(digest_bytes(source).to_hex(), e.source_digest);
                        assert!(std::str::from_utf8(source).unwrap().contains(e.quote));
                    }
                }
            }
        }
    }
}

const A: &str =
    include_str!("../../docs/wiseowl/OWL-SYNTHESIS-01/overlays/wok-fix-001-lab-finch-queue-a.md");
const B: &str =
    include_str!("../../docs/wiseowl/OWL-SYNTHESIS-01/overlays/wok-fix-002-lab-finch-queue-b.md");
const C: &str =
    include_str!("../../docs/wiseowl/OWL-SYNTHESIS-01/overlays/wok-fix-003-bench-finch-label.md");
const PATH_A: &str = "wok-fix-001-lab-finch-queue-a.md";
const PATH_B: &str = "wok-fix-002-lab-finch-queue-b.md";
const PATH_C: &str = "wok-fix-003-bench-finch-label.md";
static CONCEPTS: &[Concept] = &[
    Concept::new(
        "lab.depth",
        "the Lab Finch queue depth",
        &["lab finch", "lab finch queue depth"],
    ),
    Concept::new("bench.label", "the Bench Finch label", &["bench finch"]),
];
static CLAIMS: &[Claim] = &[
    Claim::new(
        "depth-four",
        Proposition::new(
            "lab.depth",
            Predicate::Measures,
            Facet::Measurement,
            Object::Quantity {
                value: 4,
                unit: "entries",
            },
        )
        .version(1),
    ),
    Claim::new(
        "depth-eight",
        Proposition::new(
            "lab.depth",
            Predicate::Measures,
            Facet::Measurement,
            Object::Quantity {
                value: 8,
                unit: "entries",
            },
        )
        .version(1),
    ),
    Claim::new(
        "label-amber",
        Proposition::new(
            "bench.label",
            Predicate::Property,
            Facet::Role,
            Object::Phrase("amber"),
        )
        .version(1),
    ),
];
static ASSERTIONS: &[Assertion] = &[
    Assertion::reviewed(
        "lab.a",
        "depth-four",
        "WOK-FIX-001",
        "01e290f752a52291eabcf289c09359df7c016bbaf9597f12f9b8b454c256b021",
        "Lab Finch reference A/Main content",
        "In revision 1 of the Lab Finch fixture, the queue depth is 4 entries.",
    ),
    Assertion::reviewed(
        "lab.b",
        "depth-eight",
        "WOK-FIX-002",
        "afc1943a987cf0af4be6269f6a79de86546a762ecbee5232948702e265d6dd1b",
        "Lab Finch reference B/Main content",
        "In revision 1 of the Lab Finch fixture, the queue depth is 8 entries.",
    ),
    Assertion::reviewed(
        "bench.label",
        "label-amber",
        "WOK-FIX-003",
        "aa56f97de13a0950199e6ef876d315ac0cff501c61b6388069b6de0bc855e07d",
        "Bench Finch reference/Main content",
        "In revision 1 of Bench Finch, the label color is amber.",
    ),
];

const REVIEWED_B: Assertion = Assertion::reviewed(
    "lab.b.revised",
    "depth-four",
    "WOK-FIX-002",
    "32ecf8d26d323c04b83b06acaf7cfcc22d6331ba26ed2f2896b476a7a1eb522f",
    "Lab Finch reference B/Main content",
    "In revision 1 of the Lab Finch fixture, the queue depth is 4 entries.",
);

fn resolve(
    index: &mut Service,
    caller: &IndexCaller,
    question: &str,
) -> wiseowl_brain::synthesis::Trace {
    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(index, caller.clone()));
    let knowledge = Knowledge {
        concepts: CONCEPTS,
        claims: CLAIMS,
        assertions: ASSERTIONS,
    };
    chat.respond_independently(question, knowledge, || 0)
        .1
        .unwrap()
}

#[test]
fn active_assertions_follow_revision_deletion_and_database_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let (identity, caller) = setup(dir.path());
    let mut index = open(dir.path(), identity.clone());
    let root = index
        .register_root(&caller, "/fixture/overlay".into(), false, 1)
        .unwrap();
    let manifest = QualificationManifest::parse(&format!(
        "WOK-FIX-001\t{PATH_A}\tqualified\nWOK-FIX-002\t{PATH_B}\tqualified\nWOK-FIX-003\t{PATH_C}\tqualified\n",
    )).unwrap();
    let mut listing: Listing = [(PATH_A, A), (PATH_B, B), (PATH_C, C)]
        .into_iter()
        .map(|(path, text)| (path.into(), text.as_bytes().to_vec(), None))
        .collect();
    index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();

    let question = "What properties does Lab Finch have in revision 1?";
    let conflict = resolve(&mut index, &caller, question);
    assert_eq!(
        conflict.plan.disposition,
        Disposition::Conflict,
        "{conflict:?}"
    );
    assert!(conflict.text.contains("4 entries in revision 1"));
    assert!(conflict.text.contains("8 entries in revision 1"));
    assert_eq!(
        conflict
            .plan
            .claims()
            .map(|claim| claim.evidence[0].document)
            .collect::<Vec<_>>(),
        ["WOK-FIX-001", "WOK-FIX-002"]
    );
    let denied = resolve(&mut index, &IndexCaller::user(2), question);
    assert_eq!(denied.plan.disposition, Disposition::Insufficient);

    let first_state = encode_state(&index.state).unwrap();
    drop(index);
    let mut index = open(dir.path(), identity.clone());
    index.state = decode_state(&first_state).unwrap();
    assert_eq!(
        index
            .register_root(&caller, "/fixture/overlay".into(), false, 1)
            .unwrap(),
        root
    );
    let report = index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    assert_eq!(report.chunks_generated, 0);
    let reopened = resolve(&mut index, &caller, question);
    assert_eq!(reopened.text, conflict.text);
    assert_eq!(
        reopened
            .plan
            .claims()
            .map(|c| &c.evidence)
            .collect::<Vec<_>>(),
        conflict
            .plan
            .claims()
            .map(|c| &c.evidence)
            .collect::<Vec<_>>()
    );

    // Even an edit outside the cited span invalidates the old review.
    listing[1]
        .1
        .extend_from_slice(b"\n## Errata\n\nReview pending.\n");
    index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    let revised = resolve(&mut index, &caller, question);
    assert_eq!(revised.plan.disposition, Disposition::Answer);
    assert_eq!(revised.plan.missing, ["depth-eight"]);
    assert!(!revised.text.contains("8 entries"));

    listing.remove(0);
    index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    let deleted = resolve(&mut index, &caller, question);
    assert_eq!(deleted.plan.disposition, Disposition::Insufficient);
    assert!(deleted.plan.units.is_empty());

    // Bind the new review to the replacement. Its import revision is
    // independent of the product revision in the proposition.
    listing[0].1 = B.replace("8 entries", "4 entries").into_bytes();
    listing[0]
        .1
        .extend_from_slice(b"\n## Errata\n\nQueue depth corrected.\n");
    index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    static UPDATED_ASSERTIONS: &[Assertion] = &[ASSERTIONS[0], REVIEWED_B, ASSERTIONS[2]];
    let updated = Knowledge {
        concepts: CONCEPTS,
        claims: CLAIMS,
        assertions: UPDATED_ASSERTIONS,
    };
    listing.push((PATH_A.into(), A.as_bytes().to_vec(), None));
    index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    {
        let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut index, caller.clone()));
        let (_, trace) = chat.respond_independently(question, updated, || 0);
        let trace = trace.unwrap();
        assert_eq!(trace.plan.claims().next().unwrap().evidence.len(), 2);
    }
    listing.pop();
    index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut index, caller.clone()));
    let (reply, trace) = chat.respond_independently(question, updated, || 0);
    assert_eq!(reply.mode, ResponseMode::IndependentSynthesis);
    let trace = trace.unwrap();
    let evidence = &trace.plan.claims().next().unwrap().evidence;
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0].document, "WOK-FIX-002");
    assert_eq!(evidence[0].revision, 3);

    let unrelated = resolve(
        &mut index,
        &caller,
        "What properties does Bench Finch have in revision 1?",
    );
    assert_eq!(unrelated.plan.disposition, Disposition::Answer);
    assert!(unrelated.text.contains("amber in revision 1"));
    assert!(!unrelated.text.contains("ORANGE"));
    let unavailable = resolve(
        &mut index,
        &caller,
        "What properties does Bench Finch have in revision 2?",
    );
    assert_eq!(unavailable.plan.disposition, Disposition::Insufficient);
}

#[test]
fn rejects_stale_evidence_at_publication_and_keeps_context_local() {
    use wiseowl_brain::chat::{ChatRetrievalError, KnowledgeRetriever};
    use wiseowl_index::protocol::SearchHit;
    use wiseowl_index::qualified_evidence::{EvidenceLocator, QualifiedChunk};

    struct LosingIndex<R> {
        inner: R,
        reads: usize,
    }
    impl<R: KnowledgeRetriever> KnowledgeRetriever for LosingIndex<R> {
        fn retrieve(
            &mut self,
            query: &str,
            limit: u32,
        ) -> Result<Vec<SearchHit>, ChatRetrievalError> {
            self.inner.retrieve(query, limit)
        }
        fn qualified_evidence(
            &mut self,
            locators: &[EvidenceLocator],
        ) -> Result<Vec<QualifiedChunk>, ChatRetrievalError> {
            self.reads += 1;
            if self.reads == 1 {
                self.inner.qualified_evidence(locators)
            } else {
                Ok(Vec::new())
            }
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let (identity, caller) = setup(dir.path());
    let mut index = open(dir.path(), identity);
    let root = index
        .register_root(&caller, "/fixture/corpus".into(), true, 16)
        .unwrap();
    let (manifest, listing) = corpus();
    index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    let mut chat = GroundedChat::new(LosingIndex {
        inner: IndexKnowledgeRetriever::new(&mut index, caller.clone()),
        reads: 0,
    });
    let (reply, trace) = chat.respond_independently("What is ownership?", REVIEWED_V1, || 0);
    assert_eq!(reply.outcome, ChatOutcome::RetrievalFailure);
    assert!(trace.unwrap().plan.units.is_empty());
    assert!(reply.reference.is_none());

    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut index, caller.clone()));
    let (reply, _) = chat.respond_independently("Define a Rust lifetime", REVIEWED_V1, || 0);
    assert_eq!(reply.mode, ResponseMode::IndependentSynthesis);
    let mut other_chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut index, caller));
    let (reply, _) =
        other_chat.respond_independently("How does that relate to borrowing?", REVIEWED_V1, || 0);
    assert_eq!(reply.outcome, ChatOutcome::ClarificationNeeded);
}

#[test]
fn identity_and_realization_keep_their_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let (identity, caller) = setup(dir.path());
    let mut index = open(dir.path(), identity);
    let root = index
        .register_root(&caller, "/fixture/corpus".into(), true, 16)
        .unwrap();
    let (manifest, listing) = corpus();
    index
        .scan_qualified_listing(&caller, root, &listing, &manifest)
        .unwrap();
    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut index, caller));
    for (question, needle) in [
        (
            "Who are you?",
            "local-first intelligence assistant for SunlightOS",
        ),
        ("What is Wise Owl?", "intelligence assistant for SunlightOS"),
        ("Are you Qwen?", "Qwen is a separate language model"),
        ("What operating system are you part of?", "SunlightOS"),
        (
            "Do you need a language model?",
            "does not need a language model",
        ),
        (
            "What can you do?",
            "qualified search and reviewed synthesis",
        ),
        (
            "Are you connected to an external AI?",
            "no active external inference provider",
        ),
    ] {
        let (reply, trace) = chat.respond_independently(question, REVIEWED_V1, || 0);
        assert!(trace.is_none());
        assert_eq!(reply.mode, ResponseMode::LocalIdentity);
        assert!(reply.text.contains(needle), "{question}: {}", reply.text);
        assert_eq!(reply.reference.unwrap().document_id, "WOK-OWL-007");
    }
    let (a, a_trace) =
        chat.respond_independently("Compare ownership and borrowing", REVIEWED_V1, || 0);
    let (b, b_trace) =
        chat.respond_independently("Contrast ownership and borrowing", REVIEWED_V1, || 0);
    let (c, c_trace) = chat.respond_independently(
        "Compare ownership and borrowing in a table",
        REVIEWED_V1,
        || 0,
    );
    let fingerprint = |trace: wiseowl_brain::synthesis::Trace| {
        trace
            .plan
            .claims()
            .map(|claim| (claim.claim.id, claim.evidence.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(fingerprint(a_trace.unwrap()), fingerprint(b_trace.unwrap()));
    let c_trace = c_trace.unwrap();
    let (_, a_trace) =
        chat.respond_independently("Compare ownership and borrowing", REVIEWED_V1, || 0);
    assert_eq!(fingerprint(a_trace.unwrap()), fingerprint(c_trace));
    assert_ne!(a.text, b.text);
    assert!(c.text.contains("| :--- | :--- |"), "{}", c.text);
}
