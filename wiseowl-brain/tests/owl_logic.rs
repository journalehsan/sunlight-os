use wiseowl_brain::chat::{
    ChatOutcome, ChatRetrievalError, GroundedChat, KnowledgeRetriever, ResponseMode,
};

struct NoRetrieval;
impl KnowledgeRetriever for NoRetrieval {
    fn retrieve(
        &mut self,
        _: &str,
        _: u32,
    ) -> Result<Vec<wiseowl_index::protocol::SearchHit>, ChatRetrievalError> {
        Ok(Vec::new())
    }
}

#[test]
fn computation_fast_path_is_conservative_and_reusable() {
    let mut chat = GroundedChat::new(NoRetrieval);
    let first = chat.respond("2 * 2");
    assert_eq!(first.outcome, ChatOutcome::Computed);
    assert_eq!(first.mode, ResponseMode::DeterministicComputation);
    assert_eq!(first.text, "4");
    let second = chat.respond("Add 8 to that");
    assert_eq!(second.outcome, ChatOutcome::Computed);
    assert_eq!(second.text, "12");
}

#[test]
fn wrappers_and_knowledge_questions_do_not_collide() {
    let mut chat = GroundedChat::new(NoRetrieval);
    assert_eq!(chat.respond("Calculate 15% of 240").text, "36");
    assert_eq!(chat.respond("Is 9 greater than 4?").text, "TRUE");
    let result = chat.respond("What does 2 * 2 mean in Rust?");
    assert_eq!(
        result.outcome,
        ChatOutcome::NoResult,
        "the technical question must fall through to ordinary routing"
    );
}

#[test]
fn written_division_bypasses_knowledge_and_optional_inference() {
    use wiseowl_brain::{inference::*, synthesis::REVIEWED_V1};
    struct Forbidden;
    impl KnowledgeRetriever for Forbidden {
        fn retrieve(
            &mut self,
            _: &str,
            _: u32,
        ) -> Result<Vec<wiseowl_index::protocol::SearchHit>, ChatRetrievalError> {
            panic!("pure computation reached retrieval");
        }
    }
    impl InferenceProvider for Forbidden {
        fn descriptor(&self) -> ProviderDescriptor {
            panic!("pure computation inspected an inference provider")
        }
        fn generate(&self, _: &GenerationRequest) -> Result<GenerationResult, InferenceError> {
            panic!("pure computation reached inference");
        }
    }
    let mut chat = GroundedChat::new(Forbidden);
    for reply in [
        chat.respond("2 divided by one"),
        chat.respond_independently("2 divided by one", REVIEWED_V1, || 0)
            .0,
        chat.respond_with_inference("2 divided by one", &Forbidden),
    ] {
        assert_eq!(reply.text, "2");
        assert_eq!(reply.outcome, ChatOutcome::Computed);
        assert_eq!(reply.mode, ResponseMode::DeterministicComputation);
        assert!(reply.reference.is_none());
    }
    let procedure =
        chat.respond("Calculate the area of a triangle with base twelve and height eight");
    assert_eq!(procedure.mode, ResponseMode::DeterministicProcedure);
    assert!(procedure.text.contains("48"));
    let malformed = chat.respond("calculate two divided by");
    assert_eq!(malformed.outcome, ChatOutcome::ComputationError);
}
