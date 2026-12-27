use std::sync::atomic::{AtomicUsize, Ordering};
use wiseowl_brain::chat::{
    ChatOutcome, ChatRetrievalError, GroundedChat, KnowledgeRetriever, ResponseMode,
};
use wiseowl_brain::inference::{
    FinishReason, GenerationRequest, GenerationResult, InferenceError, InferenceProvider,
    ModelIdentity, ProviderAvailability, ProviderDescriptor, UsageMetrics,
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

struct CountingProvider {
    calls: AtomicUsize,
}

impl InferenceProvider for CountingProvider {
    fn descriptor(&self) -> ProviderDescriptor {
        ProviderDescriptor {
            provider_id: "test-counter".into(),
            identity: ModelIdentity {
                family: None,
                identifier: None,
                revision: None,
                quantization: None,
                license: None,
            },
            availability: ProviderAvailability::Ready,
            context_limit_tokens: Some(128),
            max_output_tokens: Some(32),
            quantized: Default::default(),
            tool_calls: Default::default(),
            streaming: Default::default(),
            cancellation: Default::default(),
            resources: Default::default(),
        }
    }

    fn generate(&self, _: &GenerationRequest) -> Result<GenerationResult, InferenceError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(GenerationResult {
            text: "unexpected".into(),
            finish_reason: FinishReason::Stop,
            usage: UsageMetrics::default(),
            provider_id: "test-counter".into(),
            model_id: None,
        })
    }
}

#[test]
fn brain_reuses_a_procedure_with_current_inputs_without_retrieval() {
    let mut chat = GroundedChat::new(NoRetrieval);
    let reply = chat.respond("What is 15% of 240?");
    assert_eq!(reply.outcome, ChatOutcome::ProceduralComputed);
    assert_eq!(reply.mode, ResponseMode::DeterministicProcedure);
    assert_eq!(reply.text, "15% of 240 is 36.");

    let reply = chat.respond("Calculate the area of a triangle with base 12 and height 8");
    assert_eq!(reply.outcome, ChatOutcome::ProceduralComputed);
    assert_eq!(reply.text, "The area is 48 square units.");
}

#[test]
fn procedure_explanations_and_incomplete_requests_do_not_fall_into_execution() {
    let mut chat = GroundedChat::new(NoRetrieval);
    let explanation = chat.respond("What is the formula for triangle area?");
    assert_eq!(explanation.outcome, ChatOutcome::NoResult);
    let incomplete = chat.respond("Calculate the area of a triangle with base 12");
    assert_eq!(incomplete.outcome, ChatOutcome::ClarificationNeeded);
    assert!(incomplete.text.contains("height"));
}

#[test]
fn inference_provider_is_not_called_for_a_qualified_procedure() {
    let mut chat = GroundedChat::new(NoRetrieval);
    let provider = CountingProvider {
        calls: AtomicUsize::new(0),
    };
    let reply = chat.respond_with_inference("What is 15% of 240?", &provider);
    assert_eq!(reply.outcome, ChatOutcome::ProceduralComputed);
    assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
}
