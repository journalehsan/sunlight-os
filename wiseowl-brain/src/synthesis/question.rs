use alloc::vec::Vec;

use super::{Concept, ConceptId, Intent};
use wiseowl_index::tokenize::normalize_for_retrieval;

pub const MAX_QUESTION_BYTES: usize = 2048;
const MAX_TOKENS: usize = 48;
const MAX_FOCUS: usize = 3;

pub(super) enum Understanding {
    Question(Question),
    Ambiguous,
    Unsupported,
    Unrecognized,
}

#[derive(Debug)]
pub(super) struct Question {
    pub intent: Intent,
    pub focus: Vec<ConceptId>,
    pub version: Option<u16>,
}

pub(super) fn understand(input: &str, prior: &[ConceptId], concepts: &[Concept]) -> Understanding {
    use Understanding::*;
    if input.len() > MAX_QUESTION_BYTES || !input.is_ascii() {
        return Unsupported;
    }
    let input = normalize_for_retrieval(input);
    let input = input.trim_end_matches(['.', ':']);
    if input.split_whitespace().count() > MAX_TOKENS {
        return Unsupported;
    }
    let (intent, topics) = if crate::chat::is_supported_follow_up(input) {
        (Intent::Summary, "it")
    } else if crate::chat::is_unresolved_follow_up(input) {
        (Intent::Definition, "it")
    } else if let Some(shape) = parse_shape(input) {
        shape
    } else {
        if ["which ", "how many ", "how much "]
            .iter()
            .any(|prefix| input.starts_with(prefix))
        {
            return Unsupported;
        }
        return if input
            .split_whitespace()
            .any(|w| matches!(w, "it" | "that" | "them"))
        {
            Ambiguous
        } else {
            Unrecognized
        };
    };

    let (topics, version) = if let Some((topics, version)) = topics.rsplit_once(" in revision ") {
        let Ok(version) = version.parse::<u16>() else {
            return Unsupported;
        };
        (topics, Some(version))
    } else {
        (topics, None)
    };
    let requires_rust = topics.ends_with(" in rust");
    let topics = topics.strip_suffix(" in rust").unwrap_or(topics);
    let topics = if intent == Intent::Property {
        topics.strip_suffix(" have").unwrap_or(topics)
    } else {
        topics
    };
    let topics = topics
        .trim_start_matches("of ")
        .trim_start_matches("between ");
    let mut focus = Vec::new();
    let mut words = topics.split_whitespace().peekable();
    while words.peek().is_some() {
        let remaining = words.clone();
        let word = words.next().unwrap();
        let mut matched = None;
        let mut longest = 0;
        let mut ambiguous = false;
        for concept in concepts.iter().filter(|concept| !concept.reasoning_only) {
            let aliases = concept.aliases.iter().chain(
                concept
                    .comparison_aliases
                    .iter()
                    .filter(|_| intent == Intent::Comparison),
            );
            for &alias in aliases {
                let length = alias.split_whitespace().count();
                if length >= longest && remaining.clone().take(length).eq(alias.split_whitespace())
                {
                    if length > longest {
                        longest = length;
                        matched = Some(concept.id);
                        ambiguous = false;
                    } else if matched != Some(concept.id) {
                        ambiguous = true;
                    }
                }
            }
        }
        if ambiguous {
            return Ambiguous;
        }
        if let Some(id) = matched {
            for _ in 1..longest {
                words.next();
            }
            if !focus.contains(&id) {
                focus.push(id);
            }
        } else {
            match word {
                "it" | "that" | "this" if prior.len() == 1 => {
                    if !focus.contains(&prior[0]) {
                        focus.push(prior[0]);
                    }
                }
                "them" | "both" if prior.len() == 2 => {
                    for &id in prior {
                        if !focus.contains(&id) {
                            focus.push(id);
                        }
                    }
                }
                "it" | "that" | "this" | "them" | "both" => return Ambiguous,
                "a" | "an" | "the" | "and" | "to" | "with" | "versus" | "vs" | "relate" => {}
                _ => {
                    return if focus.is_empty() {
                        Unrecognized
                    } else {
                        Unsupported
                    }
                }
            }
        }
        if focus.len() > MAX_FOCUS {
            return Unsupported;
        }
    }
    if focus.is_empty() {
        return Unrecognized;
    }
    if requires_rust && focus.iter().any(|id| !id.starts_with("rust.")) {
        return Unsupported;
    }
    match (intent, focus.len()) {
        (Intent::Comparison | Intent::Relationship, 2) | (Intent::Summary, 1..=3) => {}
        (Intent::Comparison | Intent::Relationship | Intent::Summary, _) => return Ambiguous,
        (_, 1) => {}
        _ => return Ambiguous,
    }
    Understanding::Question(self::Question {
        intent,
        focus,
        version,
    })
}

fn parse_shape(input: &str) -> Option<(Intent, &str)> {
    use Intent::*;
    let prefixes: &[(Intent, &[&str])] = &[
        (
            Comparison,
            &[
                "compare ",
                "contrast ",
                "what is the difference between ",
                "what s the difference between ",
                "what are the differences between ",
            ],
        ),
        (
            Summary,
            &[
                "summarize ",
                "give a short summary of ",
                "give a summary of ",
                "tell me about ",
            ],
        ),
        (
            Purpose,
            &[
                "what is the purpose of ",
                "what is the use of ",
                "what is the role of ",
            ],
        ),
        (
            Advantage,
            &["what are the benefits of ", "what are the advantages of "],
        ),
        (
            Limitation,
            &["what are the limitations of ", "what are the limits of "],
        ),
        (
            Property,
            &[
                "what properties does ",
                "what properties do ",
                "describe the properties of ",
                "what are the properties of ",
            ],
        ),
        (Definition, &["define ", "what is ", "what are "]),
    ];
    for &(intent, forms) in prefixes {
        for prefix in forms {
            if let Some(rest) = input.strip_prefix(prefix) {
                return Some((intent, rest));
            }
        }
    }
    for prefix in ["how do ", "how does ", "how are ", "how is "] {
        if let Some(rest) = input.strip_prefix(prefix) {
            if let Some(topics) = rest.strip_suffix(" related") {
                return Some((Relationship, topics));
            }
            if rest.contains(" relate to ") {
                return Some((Relationship, rest));
            }
        }
    }
    None
}
