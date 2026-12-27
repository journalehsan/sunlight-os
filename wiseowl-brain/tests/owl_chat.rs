use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use wiseowl_brain::chat::{
    ChatOutcome, ChatRetrievalError, GroundedChat, IndexKnowledgeRetriever, KnowledgeRetriever,
};
use wiseowl_index::config::IndexerConfig;
use wiseowl_index::knowledge::QualificationManifest;
use wiseowl_index::service::{IndexCaller, IndexerService};
use wiseowl_memorydb::database::{Database, DbCaller, MemoryStore};
use wiseowl_memorydb::identity::{self, AdoptionPolicy, StoreDisposition};
use wiseowl_memorydb::{DbCapability, DbQuotaConfig};

fn collect_markdown(root: &Path, current: &Path, out: &mut Vec<(String, Vec<u8>, Option<u64>)>) {
    for entry in fs::read_dir(current).unwrap() {
        let path = entry.unwrap().path();
        if path.file_name().and_then(|v| v.to_str()) == Some("qualification.tsv") {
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
) {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let corpus = repo.join("docs/wiseowl/informations");
    let manifest = QualificationManifest::parse(
        &fs::read_to_string(corpus.join("qualification.tsv")).unwrap(),
    )
    .unwrap();
    let mut listing = Vec::new();
    collect_markdown(&corpus, &corpus, &mut listing);

    let mut db = Database::<MemoryStore>::open_memory(DbQuotaConfig::default()).unwrap();
    let identity_dir = tempfile::tempdir().unwrap();
    let mut storage = identity::host::HostIdentityStorage::open(identity_dir.path()).unwrap();
    let identity = identity::ensure_identity(
        &mut storage,
        StoreDisposition::Fresh,
        AdoptionPolicy::Disabled,
        |bytes| {
            bytes.fill(23);
            Ok(())
        },
        |_| Ok(()),
    )
    .unwrap();
    db.bind_identity_context(identity);
    let mut service = IndexerService::new(db, IndexerConfig::default());
    let caller = IndexCaller::user(1);
    let mut db_caller = DbCaller::user(1);
    db_caller.caps = db_caller.caps.grant(DbCapability::ReadPayload);
    service.backend.caller = db_caller;
    let root_id = service
        .register_root(&caller, corpus.to_string_lossy().into_owned(), true, 16)
        .unwrap();
    service
        .scan_qualified_listing(&caller, root_id, &listing, &manifest)
        .unwrap();
    (service, caller)
}

#[test]
fn grounded_multi_turn_chat_uses_real_qualified_retrieval() {
    let (mut service, caller) = setup();
    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut service, caller.clone()));

    let first = chat.respond("Rust ownership borrowing lifetimes");
    println!(
        "User: Rust ownership borrowing lifetimes\nWise Owl: {}",
        first.text
    );
    assert_eq!(first.outcome, ChatOutcome::Grounded);
    assert_eq!(
        first
            .reference
            .as_ref()
            .map(|reference| reference.document_id.as_str()),
        Some("WOK-RUST-001")
    );

    let second = chat.respond("Can you say more about that?");
    println!(
        "User: Can you say more about that?\nWise Owl: {}",
        second.text
    );
    assert_eq!(second.outcome, ChatOutcome::FollowUpGrounded, "{second:?}");
    assert_ne!(first.text, second.text);
    assert_eq!(
        second
            .reference
            .as_ref()
            .map(|reference| reference.document_id.as_str()),
        Some("WOK-RUST-001")
    );

    let (mut service, caller) = setup();
    let mut fresh = GroundedChat::new(IndexKnowledgeRetriever::new(&mut service, caller.clone()));
    assert_eq!(
        fresh.respond("Can you say more about that?").outcome,
        ChatOutcome::ClarificationNeeded
    );

    let off_topic = fresh.respond("quasar chromodynamics");
    assert_eq!(off_topic.outcome, ChatOutcome::NoResult, "{off_topic:?}");
    assert!(fresh.session().latest_grounded().is_none());

    let first = fresh.respond("computer system layers abstraction");
    assert_eq!(first.outcome, ChatOutcome::Grounded, "{first:?}");
    assert_eq!(
        first
            .reference
            .as_ref()
            .map(|reference| reference.document_id.as_str()),
        Some("WOK-GEN-001")
    );
    let follow_up = fresh.respond("Can you say more about that?");
    assert_eq!(
        follow_up.outcome,
        ChatOutcome::FollowUpGrounded,
        "{follow_up:?}"
    );
    assert_eq!(
        follow_up
            .reference
            .as_ref()
            .map(|reference| reference.document_id.as_str()),
        Some("WOK-GEN-001")
    );
}

#[test]
fn greeting_idle_then_grounded_turn_uses_real_qualified_retrieval() {
    let (mut service, caller) = setup();
    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut service, caller));

    assert_eq!(chat.respond("hi").outcome, ChatOutcome::Greeting);
    std::thread::sleep(Duration::from_millis(6_000));

    let reply = chat.respond("rust ownership");
    assert_eq!(reply.outcome, ChatOutcome::Grounded, "{reply:?}");
    assert_eq!(
        reply
            .reference
            .as_ref()
            .map(|reference| reference.document_id.as_str()),
        Some("WOK-RUST-001")
    );
}

struct FailingRetriever;
impl KnowledgeRetriever for FailingRetriever {
    fn retrieve(
        &mut self,
        _: &str,
        _: u32,
    ) -> Result<Vec<wiseowl_index::protocol::SearchHit>, ChatRetrievalError> {
        Err(ChatRetrievalError::Failed)
    }
}

#[test]
fn retrieval_failure_is_distinct_and_does_not_overwrite_topic() {
    let mut chat = GroundedChat::new(FailingRetriever);
    assert_eq!(
        chat.respond("Can you say more about that?").outcome,
        ChatOutcome::ClarificationNeeded
    );
    assert_eq!(
        chat.respond("Any topic").outcome,
        ChatOutcome::RetrievalFailure
    );
    assert!(chat.session().latest_grounded().is_none());
}

#[test]
fn greeting_variants_bypass_unavailable_index() {
    let mut chat = GroundedChat::new(FailingRetriever);
    for input in ["hi", " HI! ", "hello.", "HeY?!"] {
        let reply = chat.respond(input);
        assert_eq!(reply.outcome, ChatOutcome::Greeting, "{input:?}");
        assert_eq!(
            reply.text, "Hi! I’m Wise Owl. What would you like to know?",
            "{input:?}"
        );
    }
    assert!(chat.session().latest_grounded().is_none());
}

#[test]
fn context_goal_is_released_after_each_chat_request() {
    let mut chat = GroundedChat::new(FailingRetriever);
    let _ = chat.respond("a bounded context request");
    let stats = chat.context_manager().stats();
    assert_eq!(stats.item_count, 0);
    assert_eq!(stats.pin_count, 0);
}

struct RecordingRetriever {
    queries: Vec<String>,
}

impl KnowledgeRetriever for RecordingRetriever {
    fn retrieve(
        &mut self,
        query: &str,
        _: u32,
    ) -> Result<Vec<wiseowl_index::protocol::SearchHit>, ChatRetrievalError> {
        self.queries.push(query.to_owned());
        Ok(Vec::new())
    }
}

#[test]
fn mixed_greeting_and_non_greeting_use_retrieval() {
    let mut chat = GroundedChat::new(RecordingRetriever {
        queries: Vec::new(),
    });
    assert_eq!(
        chat.respond("Hi, what is swap?").outcome,
        ChatOutcome::NoResult
    );
    assert_eq!(chat.respond("history").outcome, ChatOutcome::NoResult);
}

#[test]
fn greeting_between_grounded_turns_preserves_follow_up_topic() {
    let (mut service, caller) = setup();
    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut service, caller));
    let first = chat.respond("Rust ownership borrowing lifetimes");
    assert_eq!(first.outcome, ChatOutcome::Grounded, "{first:?}");
    let greeting = chat.respond("hi");
    assert_eq!(greeting.outcome, ChatOutcome::Greeting, "{greeting:?}");
    let follow_up = chat.respond("Can you say more about that?");
    assert_eq!(
        follow_up.outcome,
        ChatOutcome::FollowUpGrounded,
        "{follow_up:?}"
    );
    assert_ne!(first.text, follow_up.text);
    assert_eq!(
        follow_up
            .reference
            .as_ref()
            .map(|reference| reference.document_id.as_str()),
        Some("WOK-RUST-001")
    );
}

#[test]
fn fresh_session_greeting_does_not_create_follow_up_topic() {
    let (mut service, caller) = setup();
    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut service, caller));
    assert_eq!(chat.respond("hello").outcome, ChatOutcome::Greeting);
    assert!(chat.session().latest_grounded().is_none());
    let follow_up = chat.respond("Can you say more about that?");
    assert_eq!(
        follow_up.outcome,
        ChatOutcome::ClarificationNeeded,
        "{follow_up:?}"
    );
}

#[test]
fn greeting_knowledge_short_query_and_follow_up_share_one_pipeline() {
    let (mut service, caller) = setup();
    let mut chat = GroundedChat::new(IndexKnowledgeRetriever::new(&mut service, caller));

    assert_eq!(chat.respond("hello").outcome, ChatOutcome::Greeting);

    let question = chat.respond("What is Rust memory safety?");
    assert_eq!(question.outcome, ChatOutcome::Grounded, "{question:?}");
    assert!(question.reference.is_some());
    assert!(!question.text.contains("received your message"));

    let short_query = chat.respond("Rust memory safety");
    assert_eq!(
        short_query.outcome,
        ChatOutcome::Grounded,
        "{short_query:?}"
    );
    assert!(short_query.reference.is_some());
    assert!(!short_query.text.contains("received your message"));

    let follow_up = chat.respond("Can you say more about that?");
    assert_eq!(
        follow_up.outcome,
        ChatOutcome::FollowUpGrounded,
        "{follow_up:?}"
    );
    assert!(follow_up.reference.is_some());
}
