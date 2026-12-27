use wiseowl_logic::Value;
use wiseowl_muscle::{encode_procedure, Discovery, MuscleError, ProcedureRegistry};

#[test]
fn held_out_inputs_are_recomputed_by_the_same_procedures() {
    let registry = ProcedureRegistry::reviewed();
    let cases = [
        ("What is 15% of 240?", "36", "percentage-of"),
        ("What is 7.5% of 800?", "60", "percentage-of"),
        ("Increase 80 by 12.5%", "90", "percentage-increase"),
        ("Decrease 80 by 12.5%", "70", "percentage-decrease"),
        ("What is the ratio of 7 to 2?", "3.5", "ratio"),
        (
            "Calculate the area of a rectangle with length 9 and width 4",
            "36",
            "rectangle-area",
        ),
        (
            "Calculate the area of a triangle with base 19 and height 7",
            "66.5",
            "triangle-area",
        ),
        ("Is 2 greater than 9?", "FALSE", "greater-than"),
    ];
    for (input, expected, procedure) in cases {
        let result = registry.execute_text(input, false).unwrap().unwrap();
        assert_eq!(result.value.as_text(), expected, "{input}");
        assert_eq!(result.procedure_id, procedure, "{input}");
    }
}

#[test]
fn invalid_and_ambiguous_routes_fail_closed() {
    let registry = ProcedureRegistry::reviewed();
    assert!(matches!(
        registry.discover("Calculate the area of a triangle with base 19"),
        Discovery::MissingInput { .. }
    ));
    assert!(matches!(
        registry.execute_text("What is the ratio of 8 to 0?", false),
        Err(MuscleError::PreconditionFailed)
    ));
    assert!(matches!(
        registry.execute_text("What is the formula for triangle area?", false),
        Ok(None)
    ));
    assert!(!matches!(registry.execute_text("2 * 2", false), Err(_)));
}

#[test]
fn boolean_procedure_returns_a_typed_boolean() {
    let registry = ProcedureRegistry::reviewed();
    let result = registry
        .execute_text("Is 11 greater than 4?", true)
        .unwrap()
        .unwrap();
    assert_eq!(result.value, Value::Boolean(true));
    assert!(!result.trace.is_empty());
}

#[test]
fn warm_execution_measurement_is_bounded() {
    let registry = ProcedureRegistry::reviewed();
    let mut samples = Vec::with_capacity(1_000);
    for _ in 0..1_000 {
        let started = std::time::Instant::now();
        let result = registry
            .execute_text("What is 17% of 360?", false)
            .unwrap()
            .unwrap();
        assert_eq!(result.value.as_text(), "61.2");
        samples.push(started.elapsed().as_nanos());
    }
    samples.sort_unstable();
    let p95 = samples[949];
    let registry_bytes: usize = registry
        .procedures()
        .iter()
        .map(|p| encode_procedure(p).unwrap().len())
        .sum();
    println!("warm_match_execute_p95_ns={p95} registry_wire_bytes={registry_bytes}");
    assert!(p95 <= 5_000_000);
}
