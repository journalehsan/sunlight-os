use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use wiseowl_brain::native_ipc::{
    BrainIpcHeader, BrainOp, BRAIN_IPC_HEADER_LEN, NATIVE_PROTOCOL_VERSION,
};
use wiseowl_brain::protocol::{
    ConsoleEvidenceMode as Mode, ConsoleUiCommandWire, ConsoleUiRequestWire,
    ConsoleUiResponseWire as Wire, CONSOLE_UI_CITATION_SET_V1, CONSOLE_UI_RESPONSE_MODES,
    CONSOLE_UI_THINKING_ACTIVITY,
};

const TRAINING: &str = "Increase 100 by 20 percent then decrease by 20 percent";
const ACTIVATION_HOLDOUT: &str = "Increase 76 by 50 percent then decrease by 25 percent";
const MATCHED: [(&str, &str); 3] = [
    (
        "Increase 80 by 50 percent then decrease by 30 percent",
        "84",
    ),
    (
        "Increase 2.5 by 25 percent then decrease by 13 percent",
        "2.71875",
    ),
    (
        "Increase 31 by 10 percent then decrease by 40 percent",
        "20.46",
    ),
];

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        unsafe { libc::kill(self.0.id() as i32, libc::SIGTERM) };
        let _ = self.0.wait();
    }
}

struct Stack {
    socket: PathBuf,
    registry: PathBuf,
    log: PathBuf,
}

impl Stack {
    fn start(&self) -> Daemon {
        let daemon = Daemon(
            Command::new(env!("CARGO_BIN_EXE_wiseowl-braind"))
                .env("WISEOWL_BRAIN_SOCKET", &self.socket)
                .env("WISEOWL_PROCEDURE_DIR", &self.registry)
                .env("WISEOWL_INDEPENDENT_SYNTHESIS", "1")
                .env("WISEOWL_GUIDANCE_TRACE", "1")
                .env("WISEOWL_SYNTHESIS_TRACE", "1")
                .env_remove("WISEOWL_INFERENCE_URL")
                .env_remove("WISEOWL_INFERENCE_API_KEY")
                .stderr(Stdio::from(
                    File::options()
                        .create(true)
                        .append(true)
                        .open(&self.log)
                        .unwrap(),
                ))
                .spawn()
                .unwrap(),
        );
        for _ in 0..100 {
            if UnixStream::connect(&self.socket).is_ok() {
                return daemon;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("{}", self.logs())
    }

    fn logs(&self) -> String {
        fs::read_to_string(&self.log).unwrap()
    }

    fn admin(&self, action: &str) -> (bool, String, u64) {
        let start = Instant::now();
        let process = Command::new(env!("CARGO_BIN_EXE_wiseowl-brainctl"))
            .env("WISEOWL_PROCEDURE_DIR", &self.registry)
            .args(["procedure", action])
            .output()
            .unwrap();
        let us = start.elapsed().as_micros() as u64;
        let text = if process.status.success() {
            process.stdout
        } else {
            process.stderr
        };
        (
            process.status.success(),
            String::from_utf8(text).unwrap().trim().into(),
            us,
        )
    }

    fn send(&self, id: u64, conversation: u64, question: &str) -> UnixStream {
        let mut connection = UnixStream::connect(&self.socket).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(8)))
            .unwrap();
        let payload = ConsoleUiRequestWire {
            session_id: 14,
            conversation_id: conversation,
            request_id: id,
            runtime_snapshot_generation: 0,
            command: ConsoleUiCommandWire::SubmitTurn {
                locale: "en".try_into().unwrap(),
                text: question.try_into().unwrap(),
            },
        }
        .encode();
        let header = BrainIpcHeader {
            operation: BrainOp::ConsoleUi.as_u16(),
            request_id: id,
            protocol_version: NATIVE_PROTOCOL_VERSION,
            body_len: payload.len() as u32,
            reserved: 0,
            flags: CONSOLE_UI_RESPONSE_MODES
                | CONSOLE_UI_CITATION_SET_V1
                | CONSOLE_UI_THINKING_ACTIVITY,
        };
        connection.write_all(&header.encode()).unwrap();
        connection.write_all(&payload).unwrap();
        connection
    }

    fn call(&self, id: u64, conversation: u64, text: &str) -> Wire {
        let mut connection = self.send(id, conversation, text);
        let mut header = [0; BRAIN_IPC_HEADER_LEN];
        connection.read_exact(&mut header).unwrap();
        let header = BrainIpcHeader::decode(&header).unwrap();
        assert_eq!(header.request_id, id);
        let mut body = vec![0; header.body_len as usize];
        connection.read_exact(&mut body).unwrap();
        let reply = Wire::decode(&body).unwrap().0;
        assert_eq!(reply.request_id(), id);
        reply
    }

    fn expect(&self, id: u64, mode: Mode, text: &str, expected: &str) -> Value {
        let reply = self.call(id, id % 2 + 1, text);
        let Wire::AssistantWithEvidence {
            body,
            mode: actual,
            citations,
            activity,
            ..
        } = reply
        else {
            panic!("{reply:?}")
        };
        assert_eq!(actual, mode, "{text}");
        assert!(body.contains(expected), "{text}: {body}");
        assert_eq!(!activity.is_empty(), mode == Mode::IndependentThinking);
        json!({
            "request_id": id, "body": body, "mode": actual.label(),
            "evidence": citations.iter().map(|citation| &citation.document_id).collect::<Vec<_>>(),
            "stages": activity.iter().map(|event| [json!(event.stage.label()), json!(event.elapsed_us)]).collect::<Vec<_>>(),
        })
    }

    fn matched(&self, first_id: u64, mode: Mode) -> Value {
        let mut times = Vec::new();
        for index in 0..90 {
            let (question, oracle) = MATCHED[index % MATCHED.len()];
            let start = Instant::now();
            let reply = self.call(first_id + index as u64, 1, question);
            times.push(start.elapsed().as_micros() as u64);
            let Wire::AssistantWithEvidence {
                body, mode: actual, ..
            } = reply
            else {
                panic!("{reply:?}")
            };
            assert_eq!(actual, mode);
            assert_eq!(
                body.lines().next(),
                Some(format!("Final amount · {oracle}").as_str()),
                "{question}: {body}"
            );
        }
        stats(&times)
    }
}

fn stats(times: &[u64]) -> Value {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    json!({
        "count": sorted.len(),
        "median": sorted[(sorted.len() - 1) / 2],
        "p95": sorted[(sorted.len() * 95).div_ceil(100) - 1],
    })
}

fn resource(pid: u32) -> Value {
    let read = |file| fs::read_to_string(format!("/proc/{pid}/{file}")).unwrap();
    let value = |text: &str, key: &str| -> u64 {
        text.lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let rollup = read("smaps_rollup");
    let status = read("status");
    let cpu = read("stat");
    let fields: Vec<_> = cpu.rsplit_once(')').unwrap().1.split_whitespace().collect();
    json!({
        "private_kib": value(&rollup, "Private_Clean:") + value(&rollup, "Private_Dirty:"),
        "rss_hwm_kib": value(&status, "VmHWM:"),
        "cpu_ticks": fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap(),
    })
}

fn traces(log: &str, prefix: &str) -> Vec<Value> {
    log.lines()
        .filter_map(|line| line.strip_prefix(prefix))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn trace_stats(rows: &[Value], fields: &[&str], start: u64) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|field| {
                let values: Vec<_> = rows
                    .iter()
                    .filter(|row| {
                        row["request_id"]
                            .as_u64()
                            .is_some_and(|id| (start..start + 90).contains(&id))
                    })
                    .map(|row| row[*field].as_u64().unwrap())
                    .collect();
                ((*field).to_string(), stats(&values))
            })
            .collect(),
    )
}

#[test]
#[ignore = "requires tools/wiseowl-host.sh thinking-check with an isolated Index"]
fn live_linux() {
    let links = Command::new("ip")
        .args(["-j", "link", "show"])
        .output()
        .unwrap();
    assert!(links.status.success());
    let links: Vec<Value> = serde_json::from_slice(&links.stdout).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0]["ifname"], "lo");
    assert_eq!(links[0]["operstate"], "DOWN");
    let root = tempfile::tempdir().unwrap();
    let stack = Stack {
        socket: root.path().join("brain.sock"),
        registry: root.path().join("procedure-db"),
        log: root.path().join("brain.log"),
    };
    let first = stack.start();
    assert!(!stack.admin("status").0);
    let greeting = stack.expect(1, Mode::DeterministicConversation, "hello", "Hi!");
    let direct = stack.expect(2, Mode::DirectComputation, "2 + 7", "9");
    let reviewed = stack.expect(3, Mode::Procedure, "Calculate 15 percent of 240", "36");
    let knowledge = stack.expect(
        4,
        Mode::IndependentSynthesis,
        "Give a short summary of processes, threads and scheduling.",
        "schedul",
    );
    assert!(knowledge["evidence"].as_array().unwrap().len() >= 2);
    let budget = stack.expect(5, Mode::IndependentThinking,
        "A process uses 320 MiB of memory. Its usage increases by 25 percent. How much remains from a 512 MiB budget?", "112 MiB");
    let failure = stack.expect(
        6,
        Mode::IndependentThinking,
        "Share 9 equally among 0 recipients after reserving 2",
        "divide by zero",
    );
    let unsupported = stack.expect(
        7,
        Mode::IndependentThinking,
        "Reason: devise a theorem",
        "outside",
    );
    let mixed = stack.expect(
        8,
        Mode::IndependentThinking,
        "Remaining budget: 1 GiB total, 256 MiB used, increase by 50 percent",
        "0.625 GiB",
    );
    let clarification = stack.expect(
        9,
        Mode::IndependentThinking,
        "Remaining budget: 1 GiB total, 256 MiB used",
        "need all",
    );
    assert!(!stack.admin("status").0);

    let pre_idle = resource(first.0.id());
    thread::sleep(Duration::from_secs(2));
    let idle = resource(first.0.id());
    let training = stack.expect(10, Mode::IndependentThinking, TRAINING, "Final amount · 96");
    let mut candidate = String::new();
    for _ in 0..100 {
        let (ready, summary, _) = stack.admin("status");
        if ready {
            candidate = summary;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(candidate.contains("v1 Candidate"), "{candidate}");
    assert!(!stack.admin("enable").0);
    let before = stack.matched(100, Mode::IndependentThinking);
    let before_settlement = resource(first.0.id());
    assert_eq!(stack.admin("status").1, candidate);
    drop(first);
    let (ok, reopened, _) = stack.admin("status");
    assert!(ok && reopened == candidate);
    let (ok, validated, validation_us) = stack.admin("validate");
    assert!(ok, "{validated}");
    assert!(stack.admin("status").1.contains("v2 Validated"));
    let (ok, enabled, _) = stack.admin("enable");
    assert!(ok, "{enabled}");
    let enabled_revision = stack.admin("status").1;
    assert!(enabled_revision.contains("v3 Enabled"));

    let second = stack.start();
    let reused = stack.expect(
        200,
        Mode::Procedure,
        ACTIVATION_HOLDOUT,
        "Final amount · 85.5",
    );
    let after = stack.matched(300, Mode::Procedure);
    let post_load = resource(second.0.id());
    thread::sleep(Duration::from_secs(2));
    let settled = resource(second.0.id());
    thread::scope(|scope| {
        let first = scope.spawn(|| {
            stack.expect(
                401,
                Mode::IndependentThinking,
                "Share 27 equally among 3 recipients after reserving 3",
                "Amount per recipient · 8",
            )
        });
        let second = scope.spawn(|| {
            stack.expect(
                402,
                Mode::IndependentThinking,
                "Share 40 equally among 4 recipients after reserving 12",
                "Amount per recipient · 7",
            )
        });
        first.join().unwrap();
        second.join().unwrap();
    });

    let index_pid: i32 = std::env::var("WISEOWL_THINKING_INDEX_PID")
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(unsafe { libc::kill(index_pid, libc::SIGSTOP) }, 0);
    struct Resume(i32);
    impl Drop for Resume {
        fn drop(&mut self) {
            unsafe { libc::kill(self.0, libc::SIGCONT) };
        }
    }
    let resume = Resume(index_pid);
    let cancelled = stack.send(403, 1, "What is Rust ownership?");
    thread::sleep(Duration::from_millis(40));
    drop(cancelled);
    // Let the disconnect reach Brain before checking the previous conversation state.
    thread::sleep(Duration::from_millis(50));
    drop(resume);
    stack.expect(404, Mode::DirectComputation, "7 + 4", "11");
    let after_disconnect = resource(second.0.id());
    let mut direct_us = Vec::new();
    for id in 600..630 {
        let start = Instant::now();
        let reply = stack.call(id, 1, "7 + 4");
        direct_us.push(start.elapsed().as_micros() as u64);
        assert!(
            matches!(reply, Wire::AssistantWithEvidence { mode: Mode::DirectComputation, body, .. } if body == "11")
        );
    }
    drop(second);

    let (ok, disabled, _) = stack.admin("disable");
    assert!(ok, "{disabled}");
    let third = stack.start();
    stack.expect(
        500,
        Mode::IndependentThinking,
        MATCHED[0].0,
        "Final amount · 84",
    );
    drop(third);
    let (ok, retired, _) = stack.admin("retire");
    assert!(ok, "{retired}");
    assert!(!stack.admin("enable").0);
    let retired_revision = stack.admin("status").1;
    assert!(retired_revision.contains("v5 Deprecated"));
    let fourth = stack.start();
    stack.expect(
        501,
        Mode::IndependentThinking,
        MATCHED[1].0,
        "Final amount · 2.71875",
    );
    assert_eq!(unsafe { libc::kill(index_pid, libc::SIGTERM) }, 0);
    for _ in 0..100 {
        let socket = std::env::var_os("WISEOWL_INDEX_SOCKET").unwrap();
        if UnixStream::connect(socket).is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    stack.expect(
        502,
        Mode::IndependentAbstention,
        "What is Rust ownership?",
        "could not verify",
    );
    stack.expect(
        503,
        Mode::IndependentThinking,
        "Share 40 equally among 4 recipients after reserving 12",
        "Amount per recipient · 7",
    );
    drop(fourth);

    let log = stack.logs();
    let turns = traces(&log, "guidance_turn ");
    let thinking = traces(&log, "thinking_turn ");
    let synthesis = traces(&log, "synthesis_trace ");
    let retrieval = &synthesis.iter().find(|row| row["request_id"] == 4).unwrap()["plan"]
        ["stage_us"]["retrieval"];
    let total_calls = |key: &str| {
        turns
            .iter()
            .filter_map(|row| row[key].as_u64())
            .sum::<u64>()
    };
    assert_eq!(total_calls("model_calls"), 0);
    assert_eq!(
        thinking.iter().filter(|t| t["request_id"] == 200).count(),
        0
    );
    assert!(
        turns
            .iter()
            .any(|row| row["request_id"] == 403 && row["outcome"] == "Cancelled"),
        "{log}"
    );
    let turn_fields = [
        "duration_us",
        "selection_us",
        "procedure_lookup_bind_us",
        "logic_calls",
        "verification_calls",
    ];
    let result = json!({
        "network": "Linux net namespace with only loopback present and down",
        "sample_turns": [greeting, direct, reviewed, knowledge, budget, failure, unsupported, mixed, clarification, training, reused],
        "capability_counts": {
            "traced_turns": turns.len(), "model": total_calls("model_calls"), "logic": total_calls("logic_calls"),
            "verification": total_calls("verification_calls"), "thinking": total_calls("thinking_calls"),
            "procedure": total_calls("procedure_calls"), "lexical_index": total_calls("lexical_calls"),
            "qualified_evidence": total_calls("evidence_calls"),
        },
        "thinking_records": thinking.iter().filter(|row| row["request_id"].as_u64().unwrap() < 100).collect::<Vec<_>>(),
        "learning": {
            "candidate": candidate, "reopen_identical": true, "validation_cli_us": validation_us,
            "validated": validated, "enabled": enabled, "enabled_revision": enabled_revision,
            "disabled": disabled, "retired": retired, "retired_revision": retired_revision,
            "held_out_reused_without_thinking": true, "held_out_first_seen_after_activation": true,
            "duplicate_registration_did_not_change_revision": true,
        },
        "resources": { "before_idle": pre_idle, "idle_after_2s": idle, "before_restart": before_settlement,
            "after_reuse": post_load, "after_reuse_settled_2s": settled, "after_index_wait_disconnect": after_disconnect },
        "direct_arithmetic_uds_us": stats(&direct_us),
        "qualified_synthesis_retrieval_us_single_sample": retrieval,
        "matched": {
            "before_uds_us": before, "after_uds_us": after,
            "before_guidance": trace_stats(&turns, &turn_fields, 100),
            "after_guidance": trace_stats(&turns, &turn_fields, 300),
            "before_thinking": trace_stats(&thinking, &[
                "planning_us", "execution_us", "verification_us", "abstraction_us", "relation_visits",
                "completed_steps", "value_peak", "value_storage_bytes", "candidates",
            ], 100),
            "after_thinking_invocations": thinking.iter().filter(|row| row["request_id"].as_u64()
                .is_some_and(|id| (300..390).contains(&id))).count(),
        },
        "lifecycle": { "concurrent_conversations": 2, "index_wait_disconnect": "Cancelled", "recovered_turn": 404,
            "index_service_stopped": "Knowledge abstains and Thinking remains available" }
    });
    let text = serde_json::to_string_pretty(&result).unwrap();
    if let Some(path) = std::env::var_os("WISEOWL_THINKING_RESULTS") {
        fs::write(Path::new(&path), format!("{text}\n")).unwrap();
    }
    println!("{text}");
}
