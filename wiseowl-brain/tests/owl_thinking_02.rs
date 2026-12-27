#![cfg(feature = "host")]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use wiseowl_brain::chat::{ChatRetrievalError, CoordinatedReply, GroundedChat, KnowledgeRetriever};
use wiseowl_brain::guidance::{Budget, Output, Profile, Request, RequestIdentity};
use wiseowl_brain::protocol::{
    ConsoleUiResponseWire, CONSOLE_UI_THINKING_ACTIVITY, CONSOLE_UI_THINKING_EVIDENCE,
};
use wiseowl_brain::synthesis::{
    Assertion, Claim, Concept, Facet, Knowledge, Modality, Object, Polarity, Predicate,
    Proposition, REVIEWED_V1,
};
use wiseowl_brain::thinking::{
    grounded::{MemoryAmount, MemoryEvidence, Node},
    Failure, Stage, Unit,
};
use wiseowl_index::protocol::SearchHit;
use wiseowl_index::qualified_evidence::{EvidenceLocator, QualifiedChunk};
use wiseowl_logic::{Rational, Value};

const DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const HEADING: &str = "Fixtures/Main content";
const RAM: &str = "RAM budget";
const MEMBERSHIP: &str = "fixture assembly";
const IMPLICATION: &str = "fixture admission";

const fn fact(subject: &'static str) -> Proposition {
    Proposition::new(
        subject,
        Predicate::Holds,
        Facet::Role,
        Object::Phrase("confirmed"),
    )
    .scoped(IMPLICATION)
}

const fn implies(from: &'static str, to: &'static str) -> Proposition {
    Proposition::new(from, Predicate::Implies, Facet::Role, Object::Concept(to)).scoped(IMPLICATION)
}

const fn component(from: &'static str, to: &'static str) -> Proposition {
    Proposition::new(
        from,
        Predicate::PartOf,
        Facet::Membership,
        Object::Concept(to),
    )
    .scoped(MEMBERSHIP)
}

const fn amount(
    subject: &'static str,
    predicate: Predicate,
    value: u32,
    unit: &'static str,
) -> Proposition {
    Proposition::new(
        subject,
        predicate,
        Facet::Measurement,
        Object::Quantity { value, unit },
    )
    .scoped(RAM)
}

macro_rules! entities {
    ($(($id:literal, $alias:literal $(, $other:literal)?)),+ $(,)?) => {
        &[$(Concept::new($id, $alias, &[$alias $(, $other)?])),+]
    };
}
macro_rules! catalog {
    ($(($id:literal, $doc:literal, $prop:expr)),+ $(,)?) => {
        const FIXTURE_TEXT: &[(&str, &str)] = &[$(($doc, $id)),+];
        const FIXTURE: Knowledge = Knowledge {
            concepts: entities![
                ("arg", "argon active"), ("jade", "jade signed"), ("quartz", "quartz admitted"),
                ("copper", "copper ready"), ("tin", "tin ready"), ("opal", "opal ready"),
                ("rose", "rose ready"), ("denied", "denied accepted"),
                ("iris", "iris plate"), ("cedar", "cedar body"), ("mica", "mica housing"),
                ("garnet", "garnet housing"),
                ("one", "first marker"), ("two", "second marker"), ("three", "third marker"),
                ("four", "fourth marker"), ("five", "fifth marker"), ("six", "sixth marker"), ("seven", "seventh marker"),
                ("beacon", "beacon enclosure", "enclosure"), ("clash", "conflicting enclosure", "enclosure"),
                ("reef", "reef pool"), ("cliff", "cliff pool"), ("turbine", "turbine pool"),
                ("willow", "willow pool"), ("fog", "fog pool"), ("anvil", "anvil enclosure"),
            ],
            claims: &[$(Claim::new($id, $prop)),+],
            assertions: &[$(Assertion::reviewed($id, $id, $doc, DIGEST, HEADING, $id)),+],
        };
    };
}

catalog![
    ("anchor", "FIX-A", fact("arg")),
    ("edge-two", "FIX-C", implies("jade", "quartz")),
    ("edge-one", "FIX-B", implies("arg", "jade")),
    ("copper-tin", "FIX-D", implies("copper", "tin")),
    ("tin-copper", "FIX-E", implies("tin", "copper")),
    ("opal-rose", "FIX-A", implies("opal", "rose")),
    ("rose-asserted", "FIX-B", fact("rose")),
    (
        "denied-asserted",
        "FIX-A",
        fact("denied").qualified(Modality::Asserted, Polarity::Negative, None)
    ),
    ("denied-implied", "FIX-B", implies("arg", "denied")),
    ("iris-cedar", "FIX-D", component("iris", "cedar")),
    ("cedar-mica", "FIX-E", component("cedar", "mica")),
    ("mica-iris", "FIX-F", component("mica", "iris")),
    (
        "cedar-garnet",
        "FIX-E",
        component("cedar", "garnet").scoped("other assembly")
    ),
    (
        "beacon-cap",
        "FIX-F",
        amount("beacon", Predicate::Capacity, 1, "GiB")
    ),
    (
        "reef-use",
        "FIX-G",
        amount("reef", Predicate::Reservation, 917, "MiB")
    ),
    (
        "cliff-use",
        "FIX-H",
        amount("cliff", Predicate::Reservation, 1025, "MiB")
    ),
    (
        "turbine-use",
        "FIX-I",
        amount("turbine", Predicate::Reservation, 7, "seconds")
    ),
    (
        "willow-use",
        "FIX-I",
        amount("willow", Predicate::Reservation, 10, "MiB").qualified(
            Modality::Can,
            Polarity::Positive,
            Some("if cold")
        )
    ),
    (
        "fog-use",
        "FIX-I",
        amount("fog", Predicate::Reservation, 117, "MiB").scoped("GPU budget")
    ),
    (
        "clash-a",
        "FIX-J",
        amount("clash", Predicate::Capacity, 2, "GiB")
    ),
    (
        "clash-b",
        "FIX-K",
        amount("clash", Predicate::Capacity, 3, "GiB")
    ),
    (
        "anvil-cap",
        "FIX-L",
        amount("anvil", Predicate::Capacity, 997, "MiB")
    ),
    (
        "iris-requires-cedar",
        "FIX-D",
        Proposition::new(
            "iris",
            Predicate::DependsOn,
            Facet::Role,
            Object::Concept("cedar")
        )
        .scoped("fixture dependency")
    ),
    (
        "cedar-requires-garnet",
        "FIX-E",
        Proposition::new(
            "cedar",
            Predicate::DependsOn,
            Facet::Role,
            Object::Concept("garnet")
        )
        .scoped("fixture dependency")
    ),
    ("edge-12", "FIX-M", component("one", "two")),
    ("edge-23", "FIX-N", component("two", "three")),
    ("edge-34", "FIX-N", component("three", "four")),
    ("edge-45", "FIX-N", component("four", "five")),
    ("edge-56", "FIX-N", component("five", "six")),
    ("edge-67", "FIX-N", component("six", "seven")),
];

#[derive(Default)]
struct Index {
    calls: u8,
    absent: Vec<String>,
    reverse: bool,
    unavailable: bool,
    change_on: Option<u8>,
}

impl KnowledgeRetriever for Index {
    fn retrieve(&mut self, _: &str, _: u32) -> Result<Vec<SearchHit>, ChatRetrievalError> {
        panic!("Typed evidence must use reviewed locators");
    }

    fn qualified_evidence(
        &mut self,
        locators: &[EvidenceLocator],
    ) -> Result<Vec<QualifiedChunk>, ChatRetrievalError> {
        self.calls += 1;
        if self.unavailable {
            return Err(ChatRetrievalError::Failed);
        }
        let mut chunks = Vec::new();
        for (locator, key) in locators.iter().enumerate() {
            if self.absent.contains(&key.document_id) {
                continue;
            }
            let source_id = key.document_id.bytes().fold(0u64, |id, byte| {
                id.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
            let text = if key.document_id.starts_with("FIX-") {
                FIXTURE_TEXT
                    .iter()
                    .filter(|(doc, _)| *doc == key.document_id)
                    .map(|(_, quote)| *quote)
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                let (path, _) = include_str!("../../docs/wiseowl/informations/qualification.tsv")
                    .lines()
                    .filter_map(|line| line.split_once('\t'))
                    .find_map(|(id, rest)| {
                        (id == key.document_id).then(|| rest.split_once('\t').unwrap())
                    })
                    .unwrap();
                let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../docs/wiseowl/informations")
                    .join(path);
                let file = std::fs::read_to_string(path).unwrap();
                assert_eq!(
                    wiseowl_index::digest::digest_bytes(file.as_bytes()).to_hex(),
                    key.source_digest
                );
                let (_, heading) = key.heading.split_once('/').unwrap();
                file.split_once(&format!("## {heading}\n"))
                    .unwrap()
                    .1
                    .split("\n## ")
                    .next()
                    .unwrap()
                    .into()
            };
            let revision = if self.change_on.is_some_and(|call| self.calls >= call) {
                2
            } else {
                1
            };
            chunks.push(QualifiedChunk {
                locator: locator as u8,
                source_id,
                source_revision: revision,
                ordinal: 1,
                memory_id: source_id + u64::from(revision),
                chunk_digest: wiseowl_index::digest::digest_bytes(text.as_bytes()).to_hex(),
                source_path: key.document_id.clone(),
                text,
            });
        }
        if self.reverse {
            chunks.reverse();
        }
        Ok(chunks)
    }
}

fn turn(
    chat: &mut GroundedChat<Index>,
    knowledge: Knowledge,
    question: &str,
    budget: Budget,
) -> CoordinatedReply {
    let answer = chat.coordinate(
        Request {
            original: question,
            identity: RequestIdentity {
                request: 11,
                conversation: 22,
                session: 33,
                principal: 44,
            },
        },
        Profile {
            synthesis: Some(knowledge),
            independent_only: true,
            ..Profile::default()
        },
        budget,
        || 0,
    );
    let context = chat.context_manager().stats();
    assert_eq!(
        (context.item_count, context.pin_count, context.working_bytes),
        (0, 0, 0)
    );
    assert_eq!(answer.report.usage.model_calls, 0);
    answer
}

#[test]
fn held_out_typed_goals_and_essential_source_removal() {
    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    for row in include_str!("../../docs/wiseowl/OWL-THINKING-02/held-out.tsv")
        .lines()
        .filter(|s| !s.starts_with('#'))
    {
        let fields: Vec<_> = row.split('\t').collect();
        let [category, case, status, value, docs, question] = fields[..] else {
            panic!("{row}");
        };
        let knowledge = if matches!(
            case,
            "two-real-sources"
                | "three-real-sources"
                | "reverse-start"
                | "authority"
                | "documented-budget"
                | "fits"
        ) {
            REVIEWED_V1
        } else {
            FIXTURE
        };
        for reverse in [false, true] {
            let mut chat = GroundedChat::new(Index {
                reverse,
                ..Index::default()
            });
            let answer = turn(&mut chat, knowledge, question, Budget::CONVERSATION);
            assert_eq!(
                format!("{:?}", answer.report.outcome),
                status,
                "{case}: {}",
                answer.reply.text
            );
            let Output::Thinking(execution) = &answer.output else {
                panic!("{case}")
            };
            if value == "-" {
                assert!(execution.grounded.is_none(), "{case}");
                assert!(execution.candidate.is_none(), "{case}");
                if status == "ConflictingPremises" {
                    assert_eq!(execution.conflicts.len(), 2);
                }
                continue;
            }
            assert_eq!(
                execution
                    .result
                    .as_ref()
                    .unwrap()
                    .value
                    .as_text()
                    .to_ascii_lowercase(),
                value,
                "{case}"
            );
            let proof = execution.grounded.as_ref().unwrap();
            assert!(proof.retained_items >= 3 && proof.retained_bytes > 0);
            let expected: BTreeSet<_> = docs.split(',').collect();
            let cited: BTreeSet<_> = proof
                .sources()
                .map(|source| {
                    assert_eq!(source.revision, 1);
                    assert!(source.source_id != 0 && source.memory_id != 0);
                    assert!(source.byte_end > source.byte_start);
                    source.document
                })
                .collect();
            assert_eq!(cited, expected, "{case}");
            for (i, node) in proof.nodes.iter().enumerate() {
                if let Node::Derived { left, right, .. } = node {
                    assert!(*left < i && *right < i && left != right, "{case}");
                }
            }
            let response = answer
                .console_response(CONSOLE_UI_THINKING_ACTIVITY | CONSOLE_UI_THINKING_EVIDENCE);
            let bytes = response.encode();
            assert_eq!(
                ConsoleUiResponseWire::decode(&bytes).unwrap(),
                (response, bytes.len())
            );
            for doc in expected {
                let mut ablated = GroundedChat::new(Index {
                    absent: vec![doc.into()],
                    reverse,
                    ..Index::default()
                });
                let answer = turn(&mut ablated, knowledge, question, Budget::CONVERSATION);
                assert_ne!(
                    format!("{:?}", answer.report.outcome),
                    "Success",
                    "{case} without {doc}"
                );
            }
        }
        *totals.entry(category).or_default() += 1;
    }
    println!("held-out cases by category (both document orders checked): {totals:?}");
}

#[derive(Default)]
struct Memory(Mutex<Option<MemoryAmount>>);
impl MemoryEvidence for Memory {
    fn ram(&self, owner: u64, label: &str) -> Result<Option<MemoryAmount>, Failure> {
        assert_eq!((owner, label), (44, "cedar bench"));
        Ok(self.0.lock().unwrap().clone())
    }
}

#[test]
fn memory_and_hypotheses_do_not_create_cached_facts() {
    const SAVED: &str =
        "How much RAM is left after reserving memoryd quota from remembered cedar bench RAM?";
    let memory = Arc::new(Memory(Mutex::new(Some(MemoryAmount {
        id: 21,
        revision: 1,
        value: Value::Number(Rational::integer(7)),
        unit: Unit::GiB,
    }))));
    let mut chat = GroundedChat::new(Index::default()).with_memory(memory.clone());
    let saved = turn(&mut chat, REVIEWED_V1, SAVED, Budget::CONVERSATION);
    assert!(
        saved.reply.text.contains("6.998046875 GiB"),
        "{}",
        saved.reply.text
    );
    let Output::Thinking(run) = saved.output else {
        panic!()
    };
    assert!(run.grounded.unwrap().conditional);
    let candidate = run.candidate.unwrap();
    assert_eq!(
        candidate.qualification,
        wiseowl_muscle::QualificationStatus::Candidate
    );
    assert!(wiseowl_brain::thinking::qualify_candidate(&candidate).is_err());
    *memory.0.lock().unwrap() = None;
    let forgotten = turn(&mut chat, REVIEWED_V1, SAVED, Budget::CONVERSATION);
    assert_eq!(
        format!("{:?}", forgotten.report.outcome),
        "MissingParameters"
    );
    let hypothetical = turn(
        &mut chat,
        REVIEWED_V1,
        "How much RAM remains after reserving memory service quota from a hypothetical 9 GiB?",
        Budget::CONVERSATION,
    );
    assert!(hypothetical.reply.text.contains("8.998046875 GiB"));
    assert!(hypothetical.reply.text.starts_with("Using your assumed"));
    let deficit = turn(
        &mut chat,
        REVIEWED_V1,
        "How much RAM remains after reserving memoryd quota from a hypothetical 1 MiB?",
        Budget::CONVERSATION,
    );
    assert!(deficit.reply.text.contains("short by 1 MiB"));
    let Output::Thinking(deficit_run) = deficit.output else {
        panic!()
    };
    assert!(deficit_run.grounded.unwrap().conditional);
    assert!(deficit_run.candidate.is_none());
    let unavailable = turn(
        &mut GroundedChat::new(Index::default()),
        REVIEWED_V1,
        SAVED,
        Budget::CONVERSATION,
    );
    assert_eq!(format!("{:?}", unavailable.report.outcome), "Unavailable");
}

#[test]
fn revisions_limits_and_services_fail_closed() {
    const QUERY: &str = "Does Limine indirectly start Session Manager?";
    for (index, budget, expected) in [
        (
            Index {
                change_on: Some(3),
                ..Index::default()
            },
            Budget::CONVERSATION,
            Failure::EvidenceChanged,
        ),
        (
            Index::default(),
            Budget {
                retrieval_calls: 2,
                ..Budget::CONVERSATION
            },
            Failure::Limit,
        ),
        (
            Index {
                unavailable: true,
                ..Index::default()
            },
            Budget::CONVERSATION,
            Failure::IndexUnavailable,
        ),
    ] {
        let mut chat = GroundedChat::new(index);
        let reply = turn(&mut chat, REVIEWED_V1, QUERY, budget);
        let Output::Thinking(run) = reply.output else {
            panic!()
        };
        assert_eq!(run.result.unwrap_err(), expected);
        assert!(run.grounded.is_none());
        assert_eq!(run.events.last().unwrap().stage, Stage::Failed);
    }
}
