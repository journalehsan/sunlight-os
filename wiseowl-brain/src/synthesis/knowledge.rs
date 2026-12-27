// Reviewed annotation schema v1. Clause fragments below are reusable propositions.
// Evidence is checked against the qualified active document, heading and exact quote.
use super::{Assertion, Claim, Concept, Facet, Modality, Object, Polarity, Predicate, Proposition};

pub(super) const CONCEPTS: &[Concept] = &[
    Concept::new(
        "rust.ownership",
        "Rust ownership",
        &["ownership", "rust ownership"],
    ),
    Concept::new(
        "rust.borrow",
        "Rust borrowing",
        &["borrowing", "rust borrowing", "borrow", "borrows"],
    ),
    Concept::new(
        "rust.mutable",
        "a mutable borrow",
        &[
            "mutable borrowing",
            "mutable borrow",
            "mutable borrows",
            "mutable reference",
            "reference",
        ],
    )
    .comparison_aliases(&["mutable"]),
    Concept::new(
        "rust.shared",
        "a shared borrow",
        &[
            "immutable borrowing",
            "immutable borrow",
            "immutable borrows",
            "shared borrowing",
            "shared borrow",
            "shared borrows",
            "immutable reference",
            "shared reference",
            "reference",
        ],
    )
    .comparison_aliases(&["immutable"]),
    Concept::new(
        "rust.lifetime",
        "a Rust lifetime",
        &["lifetime", "lifetimes", "rust lifetime"],
    ),
    Concept::new(
        "rust.safety",
        "Rust's memory safety rules",
        &["rust memory safety", "memory safety"],
    )
    .plural(),
    Concept::new(
        "rust.traits",
        "the Send and Sync traits",
        &["send and sync", "send sync"],
    )
    .plural(),
    Concept::new("rust.raii", "RAII", &["raii", "resource cleanup"]),
    Concept::new("os.process", "a process", &["process", "processes"]),
    Concept::new("os.thread", "a thread", &["thread", "threads"]),
    Concept::new(
        "os.scheduler",
        "a scheduler",
        &["scheduler", "schedulers", "scheduling"],
    ),
];

const RUST: &str = "WOK-RUST-001";
const TRAITS: &str = "WOK-RUST-002";
const PROC: &str = "WOK-PROC-001";
const SCHED: &str = "WOK-PROC-002";

pub(super) const ASSERTIONS: &[Assertion] = &[
    Assertion::reviewed("owner.main", "owner", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "Rust assigns each value an owner."),
    Assertion::reviewed("borrow.terms", "borrow-def", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Definitions and terminology",
        "**Borrow:** temporary reference to a value."),
    Assertion::reviewed("borrow.main", "borrow-access", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "Moving a value transfers ownership; borrowing gives temporary access under rules that prevent invalid aliasing and use-after-free."),
    Assertion::reviewed("borrow.example", "borrow-inspect", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Practical examples",
        "A function can accept `&[u8]` to inspect a caller-owned byte buffer without taking ownership."),
    Assertion::reviewed("mutable.main", "mutable-access", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "A mutable borrow is exclusive for its duration, while shared borrows are read-only."),
    Assertion::reviewed("shared.main", "shared-access", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "A mutable borrow is exclusive for its duration, while shared borrows are read-only."),
    Assertion::reviewed("lifetime.terms", "lifetime-def", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Definitions and terminology",
        "**Lifetime:** region in which a reference is valid."),
    Assertion::reviewed("lifetime.main", "lifetime-borrow", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "Lifetimes describe relationships between references and ensure a reference does not outlive the data it points to."),
    Assertion::reviewed("safety.main", "safety-protect", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "These rules protect a large class of memory errors, but they do not prove protocol correctness, absence of deadlock or validity of data from outside the program."),
    Assertion::reviewed("safety.deadlock", "safety-deadlock", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "These rules protect a large class of memory errors, but they do not prove protocol correctness, absence of deadlock or validity of data from outside the program."),
    Assertion::reviewed("safety.protocol", "safety-protocol", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "These rules protect a large class of memory errors, but they do not prove protocol correctness, absence of deadlock or validity of data from outside the program."),
    Assertion::reviewed("safety.input", "safety-input", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Main content",
        "These rules protect a large class of memory errors, but they do not prove protocol correctness, absence of deadlock or validity of data from outside the program."),
    Assertion::reviewed("cleanup.terms", "cleanup", RUST, super::digests::RUST, "Rust Ownership, Borrowing and Lifetimes/Definitions and terminology",
        "**RAII:** resource cleanup tied to object lifetime."),
    Assertion::reviewed("traits.deadlock", "traits-deadlock", TRAITS, super::digests::TRAITS, "Rust Traits, Errors and Concurrency/Main content",
        "These traits prevent some races but do not prevent deadlock or a protocol that waits forever."),
    Assertion::reviewed("process.main", "process-def", PROC, super::digests::PROC, "Processes and Threads/Main content",
        "A process is a resource and protection container."),
    Assertion::reviewed("process.resources", "process-address", PROC, super::digests::PROC, "Processes and Threads/Main content",
        "It usually has an address space, open handles, credentials, signal state and relationships to child processes."),
    Assertion::reviewed("thread.main", "thread-def", PROC, super::digests::PROC, "Processes and Threads/Main content",
        "A thread is an execution stream within a process; threads share process resources but have independent registers, stacks and scheduling state."),
    Assertion::reviewed("thread.terms", "thread-def", PROC, super::digests::PROC, "Processes and Threads/Definitions and terminology",
        "**Thread:** a schedulable execution stream."),
    Assertion::reviewed("thread.parent", "thread-part", PROC, super::digests::PROC, "Processes and Threads/Main content",
        "A thread is an execution stream within a process; threads share process resources but have independent registers, stacks and scheduling state."),
    Assertion::reviewed("thread.registers", "thread-registers", PROC, super::digests::PROC, "Processes and Threads/Main content",
        "A thread is an execution stream within a process; threads share process resources but have independent registers, stacks and scheduling state."),
    Assertion::reviewed("scheduler.main", "scheduler-def", SCHED, super::digests::SCHED, "Scheduling and Responsiveness/Main content",
        "A scheduler chooses which runnable thread receives CPU time."),
];

pub(super) const CLAIMS: &[Claim] = &[
    Claim::new(
        "owner",
        Proposition::new(
            "rust.ownership",
            Predicate::Definition,
            Facet::Role,
            Object::Phrase("Rust's rule that each value has an owner"),
        ),
    ),
    Claim::new(
        "borrow-def",
        Proposition::new(
            "rust.borrow",
            Predicate::Definition,
            Facet::Role,
            Object::Phrase("temporary access through a reference to a value"),
        ),
    ),
    Claim::new(
        "borrow-access",
        Proposition::new(
            "rust.borrow",
            Predicate::Provides,
            Facet::Access,
            Object::Phrase("temporary access to a value under its existing ownership"),
        )
        .related("rust.ownership"),
    ),
    Claim::new(
        "borrow-inspect",
        Proposition::new(
            "rust.borrow",
            Predicate::Permits,
            Facet::Access,
            Object::Phrase(
                "a function to read a caller-owned byte buffer without taking ownership",
            ),
        )
        .qualified(
            Modality::Can,
            Polarity::Positive,
            Some("when it accepts a shared byte slice"),
        ),
    ),
    Claim::new(
        "mutable-access",
        Proposition::new(
            "rust.mutable",
            Predicate::Property,
            Facet::Access,
            Object::Phrase("exclusive"),
        )
        .qualified(
            Modality::Asserted,
            Polarity::Positive,
            Some("for its duration"),
        ),
    ),
    Claim::new(
        "shared-access",
        Proposition::new(
            "rust.shared",
            Predicate::Property,
            Facet::Access,
            Object::Phrase("read-only"),
        ),
    ),
    Claim::new(
        "lifetime-def",
        Proposition::new(
            "rust.lifetime",
            Predicate::Definition,
            Facet::Role,
            Object::Phrase("the region in which a reference is valid"),
        ),
    ),
    Claim::new(
        "lifetime-borrow",
        Proposition::new(
            "rust.lifetime",
            Predicate::Constrains,
            Facet::Validity,
            Object::Phrase("a borrowed reference to the lifetime of the data it points to"),
        )
        .related("rust.borrow"),
    ),
    Claim::new(
        "safety-protect",
        Proposition::new(
            "rust.safety",
            Predicate::Protects,
            Facet::Safety,
            Object::Phrase("a broad class of memory errors"),
        ),
    ),
    Claim::new(
        "safety-deadlock",
        Proposition::new(
            "rust.safety",
            Predicate::Establishes,
            Facet::Deadlock,
            Object::Phrase("freedom from deadlock"),
        )
        .qualified(Modality::Asserted, Polarity::Negative, None),
    ),
    Claim::new(
        "safety-protocol",
        Proposition::new(
            "rust.safety",
            Predicate::Establishes,
            Facet::Protocol,
            Object::Phrase("protocol correctness"),
        )
        .qualified(Modality::Asserted, Polarity::Negative, None),
    ),
    Claim::new(
        "safety-input",
        Proposition::new(
            "rust.safety",
            Predicate::Establishes,
            Facet::Input,
            Object::Phrase("the validity of external input"),
        )
        .qualified(Modality::Asserted, Polarity::Negative, None),
    ),
    Claim::new(
        "cleanup",
        Proposition::new(
            "rust.raii",
            Predicate::Definition,
            Facet::Role,
            Object::Phrase("the practice of tying resource cleanup to an object's lifetime"),
        ),
    ),
    Claim::new(
        "traits-deadlock",
        Proposition::new(
            "rust.traits",
            Predicate::Prevents,
            Facet::Deadlock,
            Object::Phrase("deadlock or indefinite protocol waits"),
        )
        .qualified(Modality::Asserted, Polarity::Negative, None),
    ),
    Claim::new(
        "process-def",
        Proposition::new(
            "os.process",
            Predicate::Definition,
            Facet::Role,
            Object::Phrase("a container for resources and protection state"),
        ),
    ),
    Claim::new(
        "process-address",
        Proposition::new(
            "os.process",
            Predicate::Contains,
            Facet::Resources,
            Object::Phrase("an address space, open handles, credentials and signal state"),
        )
        .qualified(Modality::Usually, Polarity::Positive, None),
    ),
    Claim::new(
        "thread-def",
        Proposition::new(
            "os.thread",
            Predicate::Definition,
            Facet::Role,
            Object::Phrase("a stream of execution"),
        ),
    ),
    Claim::new(
        "thread-part",
        Proposition::new(
            "os.thread",
            Predicate::PartOf,
            Facet::Membership,
            Object::Concept("os.process"),
        ),
    ),
    Claim::new(
        "thread-registers",
        Proposition::new(
            "os.thread",
            Predicate::Contains,
            Facet::Resources,
            Object::Phrase("its own registers, stack and scheduling state"),
        ),
    ),
    Claim::new(
        "scheduler-def",
        Proposition::new(
            "os.scheduler",
            Predicate::Definition,
            Facet::Role,
            Object::Phrase("the component that selects a runnable thread for CPU time"),
        ),
    ),
];
