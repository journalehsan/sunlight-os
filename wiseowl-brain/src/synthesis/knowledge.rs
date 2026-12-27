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
    Concept::new("sun.limine", "Limine", &["limine"]).reasoning_only(),
    Concept::new(
        "sun.kernel",
        "the SunlightOS kernel",
        &["sunlightos kernel", "kernel", "ring 0"],
    )
    .reasoning_only(),
    Concept::new("sun.init", "init", &["init"]).reasoning_only(),
    Concept::new(
        "sun.manager",
        "sunlightd",
        &["sunlightd", "service manager"],
    )
    .reasoning_only(),
    Concept::new(
        "sun.session",
        "Session Manager",
        &["session manager", "sunlight-sessiond"],
    )
    .reasoning_only(),
    Concept::new(
        "sun.devvm",
        "the DEVVM-01 configuration",
        &["devvm-01", "development vm"],
    )
    .reasoning_only(),
    Concept::new(
        "owl.memoryd",
        "the default Memory service quota",
        &["memory service quota", "memoryd quota"],
    )
    .reasoning_only(),
    Concept::new("sun.ipc", "IPC transport", &["ipc transport"]).reasoning_only(),
    Concept::new(
        "sun.vfs",
        "runtime VFS authority",
        &["runtime vfs authority", "vfs runtime authority"],
    )
    .reasoning_only(),
    Concept::new("sun.display", "window management", &["window management"]).reasoning_only(),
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
    Assertion::reviewed("boot.loader.main", "boot.loader", "WOK-SUN-003", "e839109dbe15cbf8728633a481943476e016ff408495b0abf2b2139f9b39d3ab", "Boot, Login and Sessions/Main content",
        "The documented path begins with Limine loading the kernel."),
    Assertion::reviewed("boot.init.main", "boot.init", "WOK-SUN-002", "a74d4d12d7727f3c94440a4301ad1e05053d72080080ba73e05002ddb28b0ba8", "Kernel and User-space Ownership/Main content",
        "It starts the bootstrap `init`, `vfs_server` and `tty_server` processes."),
    Assertion::reviewed("boot.manager.main", "boot.manager", "WOK-SUN-002", "a74d4d12d7727f3c94440a4301ad1e05053d72080080ba73e05002ddb28b0ba8", "Kernel and User-space Ownership/Main content",
        "`init` owns the bootstrap registry and starts `sunlightd`;"),
    Assertion::reviewed("boot.session.main", "boot.session", "WOK-SUN-006", "10f550a90a0500e43cbb5431e55c6248e0b25d100b0e538870cd9691f01901f6", "SunlightOS Applications, Desktop and User Controls/Service and session startup",
        "In the documented ordinary system startup, sunlightd launches the Session Manager service (sunlight-sessiond)."),
    Assertion::reviewed("budget.devvm.main", "budget.devvm", "WOK-SUN-001", "456e771735e27fe062ff975953bfc01e49b0912779730b1d75811fea1a159791", "SunlightOS Platform Overview/Development VM reference configuration",
        "The DEVVM-01 reference configuration assigns 2048 MiB of guest RAM."),
    Assertion::reviewed("budget.memoryd.main", "budget.memoryd", "WOK-OWL-001", "4b8e865e8058bee380c02f254063422957ab40e8e7529c0a22016e25d61e6e08", "Wise Owl Memory Layers/Memory service quota",
        "The default working and hot RAM accounting ceiling for wiseowl-memoryd is 2 MiB."),
    Assertion::reviewed("roles.ipc.main", "roles.ipc", "WOK-SUN-001", "456e771735e27fe062ff975953bfc01e49b0912779730b1d75811fea1a159791", "SunlightOS Platform Overview/Main content",
        "Ring 0 owns privileged mechanisms such as memory, scheduling, interrupts, IPC transport, process credentials, capability enforcement, hardware access and ELF loading."),
    Assertion::reviewed("roles.vfs.main", "roles.vfs", "WOK-SUN-002", "a74d4d12d7727f3c94440a4301ad1e05053d72080080ba73e05002ddb28b0ba8", "Kernel and User-space Ownership/Main content",
        "VFS runtime authority is assigned to Ring 3 in the ownership inventory, while the kernel retains bootstrap images, transport and enforcement mechanisms."),
    Assertion::reviewed("roles.display.main", "roles.display", "WOK-SUN-006", "10f550a90a0500e43cbb5431e55c6248e0b25d100b0e538870cd9691f01901f6", "SunlightOS Applications, Desktop and User Controls/Main content",
        "Display owns composition, window management and input routing."),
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
    Claim::new(
        "boot.loader",
        Proposition::new(
            "sun.limine",
            Predicate::Starts,
            Facet::Role,
            Object::Concept("sun.kernel"),
        )
        .scoped("SunlightOS documented startup"),
    ),
    Claim::new(
        "boot.init",
        Proposition::new(
            "sun.kernel",
            Predicate::Starts,
            Facet::Role,
            Object::Concept("sun.init"),
        )
        .scoped("SunlightOS documented startup"),
    ),
    Claim::new(
        "boot.manager",
        Proposition::new(
            "sun.init",
            Predicate::Starts,
            Facet::Role,
            Object::Concept("sun.manager"),
        )
        .scoped("SunlightOS documented startup"),
    ),
    Claim::new(
        "boot.session",
        Proposition::new(
            "sun.manager",
            Predicate::Starts,
            Facet::Role,
            Object::Concept("sun.session"),
        )
        .scoped("SunlightOS documented startup"),
    ),
    Claim::new(
        "budget.devvm",
        Proposition::new(
            "sun.devvm",
            Predicate::Capacity,
            Facet::Measurement,
            Object::Quantity {
                value: 2048,
                unit: "MiB",
            },
        )
        .scoped("RAM budget"),
    ),
    Claim::new(
        "budget.memoryd",
        Proposition::new(
            "owl.memoryd",
            Predicate::Reservation,
            Facet::Measurement,
            Object::Quantity {
                value: 2,
                unit: "MiB",
            },
        )
        .scoped("RAM budget"),
    ),
    Claim::new(
        "roles.ipc",
        Proposition::new(
            "sun.ipc",
            Predicate::Holds,
            Facet::Role,
            Object::Phrase("owned by Ring 0"),
        )
        .scoped("SunlightOS documented ownership"),
    ),
    Claim::new(
        "roles.vfs",
        Proposition::new(
            "sun.vfs",
            Predicate::Holds,
            Facet::Role,
            Object::Phrase("assigned to Ring 3"),
        )
        .scoped("SunlightOS documented ownership"),
    ),
    Claim::new(
        "roles.display",
        Proposition::new(
            "sun.display",
            Predicate::Holds,
            Facet::Role,
            Object::Phrase("owned by Display"),
        )
        .scoped("SunlightOS documented ownership"),
    ),
];
