//! Reviewed query aliases. Stored postings and source text keep their original spelling.

use alloc::{string::String, vec::Vec};

use super::normalize::normalize_for_retrieval;

#[derive(Clone, Copy)]
pub struct Equivalent {
    pub canonical: &'static str,
    pub forms: &'static [&'static str],
    scope: &'static [&'static str],
}

const EQUIVALENTS: &[Equivalent] = &[
    Equivalent {
        canonical: "operating system",
        forms: &["os", "operating systems"],
        scope: &[],
    },
    Equivalent {
        canonical: "random access memory",
        forms: &["ram", "random-access memory"],
        scope: &[],
    },
    Equivalent {
        canonical: "interprocess communication",
        forms: &[
            "ipc",
            "inter-process communication",
            "inter process communication",
        ],
        scope: &[],
    },
    Equivalent {
        canonical: "central processing unit",
        forms: &["cpu", "central processor"],
        scope: &[],
    },
    Equivalent {
        canonical: "virtual machine",
        forms: &["vm", "virtual machines"],
        scope: &["guest", "hypervisor", "virtualization", "qemu"],
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Broader,
    Narrower,
    Related,
}

/// Direction is from the first concept to the second. These links never expand a query.
pub const CONCEPT_LINKS: &[(&str, Relation, &str)] = &[
    ("memory", Relation::Broader, "physical memory"),
    ("physical memory", Relation::Narrower, "memory"),
    ("kernel", Relation::Related, "operating system"),
];

fn words(text: &str) -> impl Iterator<Item = &str> + Clone {
    text.split_whitespace()
        .map(|word| word.trim_matches(['.', ':']))
}

pub fn contains_phrase(normalized: &str, phrase: &str) -> bool {
    let count = words(phrase).count();
    let mut source = words(normalized);
    while let Some(first) = source.next() {
        if core::iter::once(first)
            .chain(source.clone().take(count.saturating_sub(1)))
            .eq(words(phrase))
        {
            return true;
        }
    }
    false
}

impl Equivalent {
    pub fn matches(self, normalized: &str) -> bool {
        contains_phrase(normalized, self.canonical)
            || self
                .forms
                .iter()
                .any(|phrase| contains_phrase(normalized, phrase))
    }
}

/// At most one replacement and one extra query. Multiple concepts remain literal.
pub fn alternate(query: &str) -> Option<(Equivalent, String)> {
    if query.len() > 256 {
        return None;
    }
    let normalized = normalize_for_retrieval(query);
    let mut found = None;
    for entry in EQUIVALENTS {
        let form = entry.forms.iter().copied().find(|form| {
            contains_phrase(&normalized, form)
                && (*form != "vm"
                    || entry
                        .scope
                        .iter()
                        .any(|scope| contains_phrase(&normalized, scope)))
        });
        let (original, target) = match form {
            Some(form) if !contains_phrase(&normalized, entry.canonical) => (form, entry.canonical),
            None if contains_phrase(&normalized, entry.canonical) => {
                (entry.canonical, entry.forms[0])
            }
            _ => continue,
        };
        if found.is_some() {
            return None;
        }
        let mut query_words: Vec<_> = words(&normalized).collect();
        let size = words(original).count();
        let start = query_words
            .windows(size)
            .position(|window| window.iter().copied().eq(words(original)))?;
        query_words.splice(start..start + size, [target]);
        query_words.retain(|word| {
            !matches!(
                *word,
                "a" | "an" | "the" | "what" | "is" | "are" | "does" | "describe" | "explain"
            )
        });
        found = Some((*entry, query_words.join(" ")));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_equivalent_and_scoped_forms_expand() {
        for (input, expected) in [
            ("An OS?", "operating system"),
            ("OS", "operating system"),
            ("inter-process communication", "interprocess communication"),
            ("physical RAM", "physical random access memory"),
            ("virtualization VM", "virtualization virtual machine"),
            ("central processing unit", "cpu"),
        ] {
            assert_eq!(alternate(input).unwrap().1, expected);
        }
        for input in [
            "sys",
            "/sys",
            "kernel",
            "vm",
            "VM paging",
            "photos",
            "CPU and RAM",
        ] {
            assert!(alternate(input).is_none(), "{input}");
        }
    }
}

#[cfg(all(test, feature = "host"))]
#[test]
#[ignore = "release-mode alias normalization timing"]
fn alias_timing() {
    use core::hint::black_box;

    let start = std::time::Instant::now();
    for _ in 0..50_000 {
        for input in [
            "What is an OS?",
            "Inter-process communication and service readiness",
            "Compare two Unix network services",
        ] {
            let _ = black_box(alternate(black_box(input)));
        }
    }
    println!(
        "alias_normalization mean_ns={} static_lookup_bytes={}",
        start.elapsed().as_nanos() / 150_000,
        core::mem::size_of_val(EQUIVALENTS)
            + EQUIVALENTS
                .iter()
                .map(|entry| {
                    entry.canonical.len()
                        + core::mem::size_of_val(entry.forms)
                        + core::mem::size_of_val(entry.scope)
                        + entry
                            .forms
                            .iter()
                            .chain(entry.scope)
                            .map(|name| name.len())
                            .sum::<usize>()
                })
                .sum::<usize>()
    );
}
