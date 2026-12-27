#![cfg(feature = "host")]

use std::cell::Cell;
use std::time::Instant;

use wiseowl_brain::chat::{ChatRetrievalError, GroundedChat, KnowledgeRetriever, ResponseMode};
use wiseowl_brain::guidance::{
    Availability, Budget, Outcome, Output, Profile, Request, RequestIdentity, Strategy,
};
use wiseowl_brain::protocol::{ConsoleUiResponseWire, CONSOLE_UI_THINKING_ACTIVITY};
use wiseowl_brain::thinking::{self, Failure, Policy, Stage};
use wiseowl_index::protocol::SearchHit;

struct NoRetrieval;

impl KnowledgeRetriever for NoRetrieval {
    fn retrieve(&mut self, _: &str, _: u32) -> Result<Vec<SearchHit>, ChatRetrievalError> {
        panic!("this typed goal cannot retrieve")
    }
}

const DEVELOPMENT: &str = include_str!("../../docs/wiseowl/OWL-THINKING-01/development.tsv");
const HELD_OUT: &str = include_str!("../../docs/wiseowl/OWL-THINKING-01/held-out.tsv");

#[test]
fn development_and_held_out_goals_match_exact_intermediate_evidence() {
    let mut chat = GroundedChat::new(NoRetrieval);
    let start = Instant::now();
    for (index, line) in DEVELOPMENT
        .lines()
        .chain(HELD_OUT.lines())
        .filter(|line| !line.starts_with('#'))
        .enumerate()
    {
        let fields: Vec<_> = line.split('\t').collect();
        let [id, outcome, goal, unit, value, steps, revised, input] = fields[..] else {
            panic!("{line}")
        };
        let request = RequestIdentity {
            request: index as u64 + 1,
            conversation: 2,
            session: 3,
            principal: 4,
        };
        let result = chat.coordinate(
            Request {
                original: input,
                identity: request,
            },
            Profile {
                independent_only: true,
                ..Profile::default()
            },
            Budget::CONVERSATION,
            || start.elapsed().as_micros() as u64,
        );
        assert_eq!(result.report.strategy, Strategy::Thinking, "{id}");
        assert_eq!(
            result.report.mode,
            ResponseMode::IndependentThinking,
            "{id}"
        );
        assert_eq!(format!("{:?}", result.report.outcome), outcome, "{id}");
        assert_eq!(result.report.usage.model_calls, 0, "{id}");
        let Output::Thinking(execution) = &result.output else {
            panic!("{id}")
        };
        assert_eq!(execution.identity, request);
        let actual: Vec<_> = execution
            .steps
            .iter()
            .map(|step| step.result.as_text())
            .collect();
        let expected = if steps == "-" {
            vec![]
        } else {
            steps.split(',').collect()
        };
        assert_eq!(actual, expected, "{id}");
        assert_eq!(
            execution.events.iter().any(|e| e.stage == Stage::Revised),
            revised == "yes",
            "{id}"
        );
        if goal != "-" {
            let conclusion = execution.result.as_ref().unwrap();
            assert_eq!(format!("{:?}", conclusion.goal), goal, "{id}");
            assert_eq!(format!("{:?}", conclusion.unit), unit, "{id}");
            assert_eq!(conclusion.value.as_text(), value, "{id}");
        } else {
            assert!(execution.candidate.is_none(), "{id}");
        }
        let wire = result.console_response(CONSOLE_UI_THINKING_ACTIVITY);
        assert!(matches!(
            wire,
            ConsoleUiResponseWire::AssistantWithEvidence { .. }
        ));
        let bytes = wire.encode();
        assert_eq!(ConsoleUiResponseWire::decode(&bytes).unwrap().0, wire);
        let mut malformed = bytes;
        let last_stage = malformed.len() - 5;
        malformed[last_stage] = 255;
        assert!(ConsoleUiResponseWire::decode(&malformed).is_err());
    }
}

#[test]
fn exhausted_cancelled_and_unavailable_runs_leave_no_candidate() {
    let input = "Increase 80 by 50 percent then decrease by 30 percent";
    let mixed = "Remaining budget: 1 GiB total, 256 MiB used, increase by 50 percent";
    let policy = Policy::from_guidance(Profile::default(), thinking::MAX_WALL_US);
    for (request, policy, expected) in [
        (input, Policy { steps: 2, ..policy }, Failure::Limit),
        (
            mixed,
            Policy {
                candidates: 1,
                ..policy
            },
            Failure::Limit,
        ),
        (
            input,
            Policy {
                logic: Availability::Unavailable,
                ..policy
            },
            Failure::CapabilityUnavailable,
        ),
        (
            input,
            Policy {
                wall_us: 0,
                ..policy
            },
            Failure::Timeout,
        ),
    ] {
        let run = thinking::execute(
            RequestIdentity::default(),
            thinking::understand(request).unwrap(),
            policy,
            &|| 0,
            &|| false,
        );
        assert_eq!(run.result.unwrap_err(), expected);
        assert!(run.candidate.is_none());
        assert_eq!(run.events.last().unwrap().stage, Stage::Failed);
    }
    let checks = Cell::new(0);
    let cancelled = thinking::execute(
        RequestIdentity::default(),
        thinking::understand(input).unwrap(),
        policy,
        &|| 0,
        &|| {
            checks.set(checks.get() + 1);
            checks.get() == 9
        },
    );
    assert!(!cancelled.steps.is_empty());
    assert_eq!(cancelled.result.unwrap_err(), Failure::Cancelled);
    assert_eq!(cancelled.events.last().unwrap().stage, Stage::Cancelled);
    assert!(cancelled.candidate.is_none());
}

#[test]
fn failed_operator_review_cannot_make_mutated_candidate_executable() {
    let mut chat = GroundedChat::new(NoRetrieval);
    let result = chat.coordinate(
        Request {
            original: "Increase 100 by 20 percent then decrease by 20 percent",
            identity: RequestIdentity::default(),
        },
        Profile::default(),
        Budget::CONVERSATION,
        || 0,
    );
    assert_eq!(result.report.outcome, Outcome::Success);
    let Output::Thinking(execution) = result.output else {
        panic!()
    };
    let mut draft = execution.candidate.unwrap();
    thinking::qualify_candidate(&draft).unwrap();
    draft.verification_rules.clear();
    assert!(thinking::qualify_candidate(&draft).is_err());
    assert!(!draft.qualification.executable());
}

#[path = "owl_thinking/hosted.rs"]
mod hosted;
