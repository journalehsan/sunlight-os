#![cfg(feature = "host")]

use wiseowl_brain::chat::{ChatRetrievalError, GroundedChat, KnowledgeRetriever};
use wiseowl_brain::guidance::{
    Budget, Outcome, Output, Profile, Request, RequestIdentity, Strategy,
};
use wiseowl_index::protocol::SearchHit;
use wiseowl_logic::{Rational, Value};

struct NoRetrieval;

impl KnowledgeRetriever for NoRetrieval {
    fn retrieve(&mut self, _: &str, _: u32) -> Result<Vec<SearchHit>, ChatRetrievalError> {
        panic!("this turn must not retrieve");
    }
}

#[test]
fn exact_results_and_procedure_metadata_survive_coordination() {
    let identity = RequestIdentity {
        request: 91,
        conversation: 22,
        session: 11,
        principal: 5,
    };
    let mut chat = GroundedChat::new(NoRetrieval);
    let mut ask = |original| {
        chat.coordinate(
            Request { identity, original },
            Profile::default(),
            Budget::CONVERSATION,
            || 0,
        )
    };

    let result = ask("Calculate 15 percent of 240");
    assert_eq!(result.report.identity, identity);
    assert_eq!(result.report.strategy, Strategy::Procedure);
    assert_eq!(
        result.report.usage.lexical_calls + result.report.usage.evidence_calls,
        0
    );
    assert_eq!(result.report.usage.model_calls, 0);
    let Output::Procedure(result) = result.output else {
        panic!("missing procedure result");
    };
    assert_eq!(result.procedure_id, "percentage-of");
    assert_eq!(result.value, Value::Number(Rational::integer(36)));
    assert!(!result.trace.is_empty());

    let result = ask("Add 1 / 3 to that");
    let Output::BoundAddition {
        previous, result, ..
    } = result.output
    else {
        panic!("missing bound result");
    };
    assert_eq!(previous, Value::Number(Rational::integer(36)));
    assert_eq!(result, Value::Number(Rational::new(109, 3).unwrap()));
    assert_eq!(ask("TRUE AND NOT FALSE").report.outcome, Outcome::Success);
    assert_eq!(ask("Add two to that").report.outcome, Outcome::Ambiguous);
    assert_eq!(
        ask("Calculate the area of a triangle with base 5")
            .report
            .outcome,
        Outcome::MissingParameters
    );
    assert_eq!(ask("1 / 0").report.outcome, Outcome::InvalidInput);
    assert_eq!(
        ask("/model What is an operating system?").report.outcome,
        Outcome::Unavailable
    );
}

#[test]
fn budgets_and_profile_stop_work_before_retrieval() {
    let mut chat = GroundedChat::new(NoRetrieval);
    let request = Request {
        identity: RequestIdentity::default(),
        original: "What is an operating system?",
    };
    let result = chat.coordinate(
        request,
        Profile::default(),
        Budget {
            retrieval_calls: 0,
            ..Budget::CONVERSATION
        },
        || 0,
    );
    assert_eq!(result.report.outcome, Outcome::ResourceLimit);
    assert_eq!(result.report.usage.lexical_calls, 0);
    let result = chat.coordinate(
        request,
        Profile::default(),
        Budget {
            input_bytes: 8,
            ..Budget::CONVERSATION
        },
        || 0,
    );
    assert_eq!(result.report.outcome, Outcome::ResourceLimit);

    let request = Request {
        original: "/model What is an operating system?",
        ..request
    };
    let profile = Profile {
        independent_only: true,
        ..Profile::default()
    };
    let result = chat.coordinate(request, profile, Budget::CONVERSATION, || 0);
    assert_eq!(result.report.outcome, Outcome::AuthorizationDenied);
    let result = chat.coordinate_cancellable(
        request,
        Profile::default(),
        Budget::CONVERSATION,
        || 0,
        || true,
    );
    assert_eq!(result.report.outcome, Outcome::Cancelled);
}

#[test]
fn local_only_rejects_an_endpoint_without_a_loopback_transport() {
    struct ExternalProvider;

    impl wiseowl_brain::inference::InferenceProvider for ExternalProvider {
        fn descriptor(&self) -> wiseowl_brain::inference::ProviderDescriptor {
            panic!("local-only rejected this provider before reading the descriptor");
        }

        fn generate(
            &self,
            _: &wiseowl_brain::inference::GenerationRequest,
        ) -> Result<
            wiseowl_brain::inference::GenerationResult,
            wiseowl_brain::inference::InferenceError,
        > {
            panic!("local-only must not call this provider");
        }
    }

    let mut chat = GroundedChat::new(NoRetrieval);
    let result = chat.coordinate(
        Request {
            identity: RequestIdentity::default(),
            original: "/model What is an operating system?",
        },
        Profile {
            local_only: true,
            provider: Some(&ExternalProvider),
            ..Profile::default()
        },
        Budget::CONVERSATION,
        || 0,
    );
    assert_eq!(result.report.outcome, Outcome::AuthorizationDenied);
    assert_eq!(result.report.usage.model_calls, 0);
}
