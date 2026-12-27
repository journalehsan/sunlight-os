//! Typed selection and bounded execution contracts for Brain conversation.

use alloc::string::String;

use wiseowl_logic::{ComputationRequest, Error as LogicError, Value};
use wiseowl_muscle::{Discovery, MatchCandidate, ProcedureRegistry};

use crate::chat::{GroundedReference, ResponseMode};
use crate::synthesis::{Knowledge, Trace};

#[cfg(feature = "host")]
use crate::inference::{GenerationResult, InferenceProvider};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RequestIdentity {
    pub request: u64,
    pub conversation: u64,
    pub session: u64,
    /// Set from authenticated transport metadata, never from conversation text.
    pub principal: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub identity: RequestIdentity,
    pub original: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Greeting,
    Identity,
    Logic,
    Procedure,
    Context,
    Retrieval,
    Extraction,
    Synthesis,
    Inference,
    Thinking,
    Verification,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Ready,
    Configured,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contract {
    RecognizedText,
    RuntimeSnapshot,
    Expression,
    ProcedureBindings,
    ConversationReference,
    QualifiedQuery,
    QualifiedEvidence,
    ConversationReply,
    ExactValue,
    VerifiedProcedure,
    VerifiedClaims,
    AttributedGeneration,
    StructuredGoal,
    VerifiedConclusion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Local,
    QualifiedRead,
    ConfiguredEndpointOptIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verification {
    NoneRequired,
    ExactEvaluation,
    ProcedurePostconditions,
    QualifiedProvenance,
    RevalidatedClaims,
    UnverifiedGeneration,
    GoalAndConstraints,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resources {
    Local,
    QualifiedLocator,
    LexicalIndex,
    ReviewedClaimsAndLocators,
    ExternalInference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cancellation {
    PublicationCheckpoint,
    HostIndexWait,
    ProviderDeadline,
}

#[derive(Debug, Clone, Copy)]
pub struct Descriptor {
    pub capability: Capability,
    pub id: &'static str,
    pub input: Contract,
    pub output: Contract,
    pub access: Access,
    pub resources: Resources,
    pub cancellation: Cancellation,
    pub verification: Verification,
    pub limitation: &'static str,
}

/// Stable logical capabilities. No descriptor grants an IPC or tool permission.
/// All operations support cancellation at the publication boundary. In-flight
/// interruption is subject to the backend contract.
pub const CAPABILITIES: &[Descriptor] = &[
    Descriptor {
        capability: Capability::Greeting,
        id: "owl.greeting.v1",
        input: Contract::RecognizedText,
        output: Contract::ConversationReply,
        access: Access::Local,
        resources: Resources::Local,
        cancellation: Cancellation::PublicationCheckpoint,
        verification: Verification::NoneRequired,
        limitation: "Standalone English greetings",
    },
    Descriptor {
        capability: Capability::Identity,
        id: "owl.identity.v1",
        input: Contract::RuntimeSnapshot,
        output: Contract::ConversationReply,
        access: Access::QualifiedRead,
        resources: Resources::QualifiedLocator,
        cancellation: Cancellation::HostIndexWait,
        verification: Verification::QualifiedProvenance,
        limitation: "Reviewed identity source; runtime metadata is not a service health probe",
    },
    Descriptor {
        capability: Capability::Logic,
        id: "owl.logic.v1",
        input: Contract::Expression,
        output: Contract::ExactValue,
        access: Access::Local,
        resources: Resources::Local,
        cancellation: Cancellation::PublicationCheckpoint,
        verification: Verification::ExactEvaluation,
        limitation: "Bounded rational arithmetic, comparisons and Boolean expressions",
    },
    Descriptor {
        capability: Capability::Procedure,
        id: "owl.procedure.v1",
        input: Contract::ProcedureBindings,
        output: Contract::VerifiedProcedure,
        access: Access::Local,
        resources: Resources::Local,
        cancellation: Cancellation::PublicationCheckpoint,
        verification: Verification::ProcedurePostconditions,
        limitation: "Reviewed templates and current exact bindings",
    },
    Descriptor {
        capability: Capability::Context,
        id: "owl.context.v1",
        input: Contract::ConversationReference,
        output: Contract::ConversationReference,
        access: Access::Local,
        resources: Resources::Local,
        cancellation: Cancellation::PublicationCheckpoint,
        verification: Verification::NoneRequired,
        limitation: "Previous numeric result and bounded qualified topic/focus",
    },
    Descriptor {
        capability: Capability::Retrieval,
        id: "owl.retrieval.v1",
        input: Contract::QualifiedQuery,
        output: Contract::QualifiedEvidence,
        access: Access::QualifiedRead,
        resources: Resources::LexicalIndex,
        cancellation: Cancellation::HostIndexWait,
        verification: Verification::QualifiedProvenance,
        limitation: "Qualified Index data; no arbitrary memory or tools",
    },
    Descriptor {
        capability: Capability::Extraction,
        id: "owl.extract.v1",
        input: Contract::QualifiedEvidence,
        output: Contract::ConversationReply,
        access: Access::Local,
        resources: Resources::Local,
        cancellation: Cancellation::PublicationCheckpoint,
        verification: Verification::QualifiedProvenance,
        limitation: "Ranked, coverage-checked passages",
    },
    Descriptor {
        capability: Capability::Synthesis,
        id: "owl.synthesis.v1",
        input: Contract::RecognizedText,
        output: Contract::VerifiedClaims,
        access: Access::QualifiedRead,
        resources: Resources::ReviewedClaimsAndLocators,
        cancellation: Cancellation::HostIndexWait,
        verification: Verification::RevalidatedClaims,
        limitation: "Enabled reviewed claim set and qualified evidence transport",
    },
    Descriptor {
        capability: Capability::Thinking,
        id: "owl.thinking.v1",
        input: Contract::StructuredGoal,
        output: Contract::VerifiedConclusion,
        access: Access::Local,
        resources: Resources::Local,
        cancellation: Cancellation::PublicationCheckpoint,
        verification: Verification::GoalAndConstraints,
        limitation: "Bounded numeric, implication and reviewed multi-source goals",
    },
    Descriptor {
        capability: Capability::Verification,
        id: "owl.verify.goal.v1",
        input: Contract::StructuredGoal,
        output: Contract::VerifiedConclusion,
        access: Access::Local,
        resources: Resources::Local,
        cancellation: Cancellation::PublicationCheckpoint,
        verification: Verification::GoalAndConstraints,
        limitation: "Exact goal binding, inverse arithmetic and supported constraints",
    },
    Descriptor {
        capability: Capability::Inference,
        id: "owl.inference.v1",
        input: Contract::QualifiedEvidence,
        output: Contract::AttributedGeneration,
        access: Access::ConfiguredEndpointOptIn,
        resources: Resources::ExternalInference,
        cancellation: Cancellation::ProviderDeadline,
        verification: Verification::UnverifiedGeneration,
        limitation:
            "One configured endpoint; no streaming, tools or verification of generated claims",
    },
];

#[derive(Debug, Clone, Copy)]
pub struct Budget {
    pub input_bytes: usize,
    pub retrieval_calls: u8,
    pub search_hits: u32,
    pub model_calls: u8,
    pub wall_ms: u64,
}

impl Budget {
    pub const CONVERSATION: Self = Self {
        input_bytes: 4096,
        retrieval_calls: 3,
        search_hits: 32,
        model_calls: 1,
        wall_ms: 6500,
    };
}

#[derive(Clone, Copy, Default)]
pub struct Profile<'a> {
    pub synthesis: Option<Knowledge>,
    pub independent_only: bool,
    pub local_only: bool,
    #[cfg(feature = "host")]
    pub provider: Option<&'a dyn InferenceProvider>,
    #[cfg(not(feature = "host"))]
    pub(crate) lifetime: core::marker::PhantomData<&'a ()>,
}

impl Profile<'_> {
    pub fn availability(&self, capability: Capability, index: Availability) -> Availability {
        match capability {
            Capability::Retrieval | Capability::Extraction => index,
            #[cfg(not(sunlight_native))]
            Capability::Identity => index,
            Capability::Synthesis if self.synthesis.is_some() => index,
            Capability::Synthesis => Availability::Unavailable,
            Capability::Inference => {
                #[cfg(feature = "host")]
                if !self.independent_only
                    && self
                        .provider
                        .is_some_and(|provider| !self.local_only || provider.is_loopback())
                {
                    return Availability::Configured;
                }
                Availability::Unavailable
            }
            _ => Availability::Ready,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Success,
    PartialSuccess,
    InsufficientEvidence,
    Unsupported,
    Ambiguous,
    MissingParameters,
    InvalidInput,
    Unavailable,
    ResourceLimit,
    Timeout,
    Cancelled,
    AuthorizationDenied,
    VerificationFailure,
    InvalidPlan,
    ExecutionFailure,
    ConflictingPremises,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    Greeting,
    Identity,
    Logic,
    ContextLogic,
    Procedure,
    Thinking,
    Knowledge,
    KnowledgeFollowUp,
    Synthesis,
    Inference,
    Clarify,
    Reject,
}

impl Strategy {
    /// Ordered capability requirements. Execution may terminate at any
    /// checkpoint, so this is not an invocation record.
    pub const fn required(self) -> &'static [Capability] {
        use Capability::*;
        match self {
            Self::Greeting => &[Greeting],
            Self::Identity => &[Identity],
            Self::Logic => &[Logic],
            Self::ContextLogic => &[Context, Logic],
            Self::Procedure => &[Procedure, Logic],
            Self::Thinking => &[Thinking, Logic, Verification],
            Self::Knowledge => &[Retrieval, Extraction],
            Self::KnowledgeFollowUp => &[Context, Retrieval, Extraction],
            Self::Synthesis => &[Synthesis, Retrieval],
            Self::Inference => &[Retrieval, Inference],
            Self::Clarify | Self::Reject => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    UnrecognizedSynthesis,
    ProviderUnavailable,
    ProviderTimeout,
    ProviderFailure,
    ProviderLimit,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Usage {
    pub lexical_calls: u8,
    pub evidence_calls: u8,
    pub model_calls: u8,
    pub logic_calls: u8,
    pub thinking_calls: u8,
    pub procedure_calls: u8,
    pub verification_calls: u8,
}

#[derive(Debug)]
pub enum Output {
    Conversation,
    Computation(wiseowl_logic::ComputationResult),
    BoundAddition {
        previous: Value,
        operand: Value,
        result: Value,
    },
    Procedure(wiseowl_muscle::ExecutionResult),
    Synthesis(Trace),
    Thinking(alloc::boxed::Box<crate::thinking::Execution>),
    #[cfg(feature = "host")]
    Generation(GenerationResult),
}

#[derive(Debug)]
pub struct Report {
    pub identity: RequestIdentity,
    pub strategy: Strategy,
    pub outcome: Outcome,
    pub fallback: Option<Fallback>,
    pub usage: Usage,
    pub budget: Budget,
    pub normalization_us: u64,
    pub selection_us: u64,
    pub procedure_lookup_bind_us: u64,
    pub duration_us: u64,
    pub mode: ResponseMode,
    pub verification: Option<Verification>,
}

/// Guidance selects a typed capability and the bounded continuation it may run.
pub(crate) struct Plan<'a> {
    pub strategy: Strategy,
    pub input: &'a str,
    pub operation: Operation<'a>,
    pub procedure_lookup_bind_us: u64,
}

pub(crate) enum Operation<'a> {
    Greeting,
    Identity(IdentityQuestion),
    Compute(Result<ComputationRequest, LogicError>),
    AddToPrevious {
        previous: Value,
        operand: &'a str,
    },
    Procedure(MatchCandidate),
    Think(alloc::boxed::Box<Result<crate::thinking::Problem, crate::thinking::Failure>>),
    ThinkWithEvidence(
        Knowledge,
        Result<crate::thinking::grounded::Question, crate::thinking::Failure>,
    ),
    Retrieve,
    FollowUp,
    Synthesize(Knowledge),
    #[cfg(feature = "host")]
    Generate(&'a dyn InferenceProvider),
    Stop(Outcome, &'static str),
    MissingProcedureInput(String),
}

#[derive(Clone, Copy)]
pub(crate) enum IdentityQuestion {
    Role,
    Models,
    Capabilities,
    ExternalProvider,
}

const GREETINGS: &[&str] = &[
    "hi",
    "hello",
    "hey",
    "good morning",
    "good afternoon",
    "good evening",
];
const FOLLOW_UPS: &[&str] = &[
    "can you say more about that",
    "could you say more about that",
    "tell me more about that",
    "can you explain that",
    "could you explain that",
    "please explain that",
    "what else can you tell me about that",
];
const UNRESOLVED: &[&str] = &[
    "what about that",
    "what about it",
    "what does that mean",
    "what does it mean",
    "what does this mean",
    "what is that",
    "what is it",
    "can you explain this",
    "can you clarify that",
    "can you clarify it",
    "tell me more",
    "more about that",
];

fn phrase(input: &str, variants: &[&str]) -> bool {
    variants.iter().any(|variant| {
        if input.eq_ignore_ascii_case(variant) {
            return true;
        }
        let mut words = input.split_whitespace();
        variant.split_whitespace().all(|word| {
            words
                .next()
                .is_some_and(|candidate| candidate.eq_ignore_ascii_case(word))
        }) && words.next().is_none()
    })
}

pub fn is_standalone_greeting(input: &str) -> bool {
    phrase(
        input
            .trim()
            .trim_end_matches(['.', ',', '!', '?', ';', ':'])
            .trim(),
        GREETINGS,
    )
}

pub fn is_supported_follow_up(input: &str) -> bool {
    phrase(trim_question(input), FOLLOW_UPS)
}

pub fn is_unresolved_follow_up(input: &str) -> bool {
    phrase(trim_question(input), UNRESOLVED)
}

fn trim_question(input: &str) -> &str {
    input.trim().trim_end_matches(['?', '!', '.']).trim_end()
}

fn identity(input: &str) -> Option<IdentityQuestion> {
    [
        (
            &[
                "who are you",
                "what are you",
                "what is wise owl",
                "what operating system are you part of",
                "which operating system are you part of",
            ][..],
            IdentityQuestion::Role,
        ),
        (
            &[
                "are you qwen",
                "are you sunllm",
                "do you need a language model",
            ][..],
            IdentityQuestion::Models,
        ),
        (&["what can you do"][..], IdentityQuestion::Capabilities),
        (
            &["are you connected to an external ai"][..],
            IdentityQuestion::ExternalProvider,
        ),
    ]
    .into_iter()
    .find_map(|(phrases, question)| phrase(input, phrases).then_some(question))
}

pub(crate) fn select<'a>(
    input: &'a str,
    budget: Budget,
    profile: Profile<'a>,
    implicit_inference: bool,
    muscle: &ProcedureRegistry,
    previous: Option<Value>,
    grounded: Option<&GroundedReference>,
    has_focus: bool,
    clock_us: impl Fn() -> u64,
) -> Plan<'a> {
    use Operation::*;
    let lookup_bind = core::cell::Cell::new(0);
    let plan = |strategy, operation| Plan {
        strategy,
        input,
        operation,
        procedure_lookup_bind_us: lookup_bind.get(),
    };
    if input.len() > budget.input_bytes {
        return plan(
            Strategy::Reject,
            Stop(
                Outcome::ResourceLimit,
                "This request exceeds the conversation input limit.",
            ),
        );
    }
    if input.is_empty() {
        return plan(
            Strategy::Reject,
            Stop(Outcome::InvalidInput, "Enter a conversation request."),
        );
    }

    let normalized = trim_question(input);
    if is_standalone_greeting(input) {
        return plan(Strategy::Greeting, Greeting);
    }
    if let Some(question) = identity(normalized) {
        return plan(Strategy::Identity, Identity(question));
    }
    // Complete ordinary expressions bypass procedure matching. The two
    // overlapping conversational wrappers can also bind reviewed templates.
    let computation = crate::logic::recognize_request(input);
    let overlaps_procedure = input
        .split_whitespace()
        .next()
        .is_some_and(|word| word.eq_ignore_ascii_case("what") || word.eq_ignore_ascii_case("is"));
    let computation = match computation {
        Some(Ok(expression)) if !overlaps_procedure => {
            return plan(Strategy::Logic, Compute(Ok(expression)))
        }
        computation => computation,
    };
    let start = clock_us();
    let discovery = muscle.discover(input);
    lookup_bind.set(clock_us().saturating_sub(start));
    match discovery {
        Discovery::Match(bound) => return plan(Strategy::Procedure, Procedure(bound)),
        Discovery::Ambiguous(_) => {
            return plan(
                Strategy::Procedure,
                Stop(
                    Outcome::Ambiguous,
                    "Which supported calculation do you want me to apply?",
                ),
            )
        }
        Discovery::MissingInput { input: missing, .. } => {
            if let Some(Ok(expression)) = computation {
                return plan(Strategy::Logic, Compute(Ok(expression)));
            }
            return plan(Strategy::Procedure, MissingProcedureInput(missing));
        }
        Discovery::NoMatch => {}
    }
    if let Some(expression) = computation {
        return plan(Strategy::Logic, Compute(expression));
    }
    if let Some(problem) = crate::thinking::understand(input) {
        return plan(Strategy::Thinking, Think(alloc::boxed::Box::new(problem)));
    }
    let knowledge = profile.synthesis.unwrap_or(crate::synthesis::REVIEWED_V1);
    if let Some(question) = crate::thinking::grounded::understand(input, knowledge) {
        return plan(Strategy::Thinking, ThinkWithEvidence(knowledge, question));
    }
    let mut words = normalized.split_whitespace();
    if let Some(first) = words.next().filter(|word| word.eq_ignore_ascii_case("add")) {
        let mut tail = words.rev();
        if let (Some(that), Some(to)) = (tail.next(), tail.next()) {
            if that.eq_ignore_ascii_case("that") && to.eq_ignore_ascii_case("to") {
                let operand = normalized[first.len()..normalized.len() - that.len()].trim_end();
                let operand = operand[..operand.len() - to.len()].trim();
                if operand.is_empty() {
                    return plan(
                        Strategy::Clarify,
                        Stop(Outcome::MissingParameters, "What quantity should I add?"),
                    );
                }
                return match previous {
                    Some(previous @ Value::Number(_)) => {
                        plan(Strategy::ContextLogic, AddToPrevious { previous, operand })
                    }
                    _ => plan(
                        Strategy::Clarify,
                        Stop(Outcome::Ambiguous, "Which numeric value should I add to?"),
                    ),
                };
            }
        }
    }
    if is_unresolved_follow_up(normalized) {
        return plan(
            Strategy::Clarify,
            Stop(
                Outcome::Ambiguous,
                "What topic would you like me to explain?",
            ),
        );
    }
    if is_supported_follow_up(normalized) {
        if let Some(knowledge) = profile.synthesis.filter(|_| has_focus) {
            return plan(Strategy::Synthesis, Synthesize(knowledge));
        }
        return if grounded.is_some() {
            plan(Strategy::KnowledgeFollowUp, FollowUp)
        } else {
            plan(
                Strategy::Clarify,
                Stop(
                    Outcome::Ambiguous,
                    "What topic would you like me to explain?",
                ),
            )
        };
    }

    let mut model_words = input.splitn(2, char::is_whitespace);
    let explicit_model =
        (model_words.next() == Some("/model")).then(|| model_words.next().unwrap_or("").trim());
    if explicit_model == Some("") {
        return plan(
            Strategy::Clarify,
            Stop(
                Outcome::MissingParameters,
                "What should the optional model answer?",
            ),
        );
    }
    if explicit_model.is_some() || implicit_inference {
        if profile.independent_only {
            return plan(
                Strategy::Reject,
                Stop(
                    Outcome::AuthorizationDenied,
                    "Model inference is disabled in this independent-only conversation.",
                ),
            );
        }
        if budget.model_calls == 0 {
            return plan(
                Strategy::Reject,
                Stop(
                    Outcome::ResourceLimit,
                    "This request cannot use a model within its budget.",
                ),
            );
        }
        #[cfg(feature = "host")]
        if let Some(provider) = profile.provider {
            if profile.local_only && !provider.is_loopback() {
                return plan(
                    Strategy::Reject,
                    Stop(
                        Outcome::AuthorizationDenied,
                        "This local-only conversation requires a loopback model endpoint.",
                    ),
                );
            }
            return Plan {
                strategy: Strategy::Inference,
                input: explicit_model.unwrap_or(input),
                operation: Generate(provider),
                procedure_lookup_bind_us: lookup_bind.get(),
            };
        }
        return plan(
            Strategy::Reject,
            Stop(
                Outcome::Unavailable,
                "No optional model is configured for this conversation.",
            ),
        );
    }
    if let Some(knowledge) = profile.synthesis {
        return plan(Strategy::Synthesis, Synthesize(knowledge));
    }
    plan(Strategy::Knowledge, Retrieve)
}
