//! Candidate-local English expression normalization. Evaluation stays in Logic.

use alloc::{string::String, vec::Vec};

use super::{ComputationRequest, Error};

const NUMBERS: [&str; 21] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];
const OPERATORS: &[(&[&str], &str)] = &[
    (&["plus"], "+"),
    (&["minus"], "-"),
    (&["times"], "*"),
    (&["multiplied", "by"], "*"),
    (&["divided", "by"], "/"),
    (&["greater", "than"], ">"),
    (&["less", "than"], "<"),
    (&["equal", "to"], "="),
];

pub fn number_word(word: &str) -> Option<usize> {
    NUMBERS
        .iter()
        .position(|candidate| word.eq_ignore_ascii_case(candidate))
}

fn operand(word: &str, expression: &mut String) -> bool {
    if let Some(number) = number_word(word) {
        use core::fmt::Write;
        let _ = write!(expression, "{number}");
    } else {
        let digits = word.strip_prefix(['+', '-']).unwrap_or(word);
        if !digits.bytes().any(|b| b.is_ascii_digit())
            || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            return false;
        }
        expression.push_str(word);
    }
    true
}

pub(super) fn recognize(input: &str) -> Option<Result<ComputationRequest, Error>> {
    let line = input.trim_end_matches(['?', '!']).trim();
    let mut words: Vec<_> = line.split_whitespace().collect();
    if words
        .last()
        .is_some_and(|word| word.ends_with('.') && word.bytes().any(|b| b.is_ascii_alphabetic()))
    {
        *words.last_mut()? = words.last()?.trim_end_matches('.');
    }
    let (words, comparison_only, explicit) = match words.as_slice() {
        ["calculate", tail @ ..] => (tail, false, true),
        ["what", "is", tail @ ..] => (tail, false, true),
        ["is", tail @ ..] => (tail, true, false),
        tail => (tail, false, false),
    };
    let (first, mut rest) = words.split_first()?;
    let mut expression = String::new();
    if !operand(first, &mut expression) {
        return None;
    }
    let mut comparisons = 0;
    let mut operators = 0;
    while !rest.is_empty() {
        let Some((phrase, symbol)) = OPERATORS
            .iter()
            .find(|(phrase, _)| rest.starts_with(phrase))
        else {
            // A bare explanatory sentence can begin with a number. Only take an
            // incomplete operator at the end of an otherwise mathematical input.
            return OPERATORS
                .iter()
                .any(|(phrase, _)| phrase.starts_with(rest))
                .then_some(Err(Error::InvalidExpression));
        };
        let Some((next, tail)) = rest[phrase.len()..].split_first() else {
            return Some(Err(Error::InvalidExpression));
        };
        expression.push_str(symbol);
        if !operand(next, &mut expression) {
            return (explicit || phrase.len() > 1 && tail.is_empty())
                .then_some(Err(Error::InvalidExpression));
        }
        comparisons += usize::from(matches!(*symbol, ">" | "<" | "="));
        operators += 1;
        rest = tail;
    }
    if operators == 0 || comparison_only && comparisons == 0 {
        return None;
    }
    if comparisons > 1 {
        return Some(Err(Error::InvalidExpression));
    }
    Some(Ok(ComputationRequest::expression(&expression)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{evaluate, recognize_request};

    #[test]
    fn development_and_held_out_expressions() {
        let development = [
            ("two plus two", "2+2", "4"),
            ("2 divided by one", "2/1", "2"),
            ("seven minus three", "7-3", "4"),
            ("six times eight", "6*8", "48"),
            ("10 multiplied by 5", "10*5", "50"),
            ("what is four plus eight", "4+8", "12"),
            ("calculate twelve divided by three", "12/3", "4"),
            ("is nine greater than four", "9>4", "TRUE"),
        ];
        let held_out = [
            ("Nineteen divided by four?", "19/4", "4.75"),
            ("calculate one plus eleven times two", "1+11*2", "23"),
            ("is thirteen less than seventeen?", "13<17", "TRUE"),
            ("is sixteen equal to fifteen?", "16=15", "FALSE"),
            ("ZERO minus fourteen.", "0-14", "-14"),
            ("2.5 multiplied by twelve", "2.5*12", "30"),
        ];
        for (input, normalized, expected) in development.into_iter().chain(held_out) {
            let request = recognize_request(input).unwrap().unwrap();
            assert_eq!(request.expression, normalized, "{input}");
            assert_eq!(
                evaluate(&request).unwrap().value.as_text(),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn explanatory_and_incidental_numbers_remain_literal() {
        for input in [
            "What does division mean in Rust?",
            "Why is division by zero undefined?",
            "Explain one-to-one mapping.",
            "What is one of the benefits of Rust?",
            "Compare two operating systems.",
            "SunlightOS uses four CPU cores. Why?",
            "Two plus two is an arithmetic example.",
            "Is nine greater than four CPUs in this configuration?",
        ] {
            assert!(recognize_request(input).is_none(), "{input}");
        }
        for input in [
            "two divided by",
            "2 divided by banana",
            "what is two times x",
            "calculate a compound word problem",
            "is two greater than one greater than zero",
        ] {
            assert!(recognize_request(input).unwrap().is_err(), "{input}");
        }
        let oversized = alloc::format!("calculate {}", "1".repeat(crate::MAX_INPUT_BYTES));
        assert!(matches!(
            recognize_request(&oversized),
            Some(Err(Error::LimitExceeded("input")))
        ));
    }
}

#[cfg(all(test, not(target_os = "none")))]
#[test]
#[ignore = "release-mode recognition timing"]
fn recognition_timing() {
    extern crate std;
    use core::hint::black_box;

    let start = std::time::Instant::now();
    for _ in 0..50_000 {
        for input in [
            "2 divided by one",
            "calculate nineteen plus five times three",
            "What does division mean in Rust?",
        ] {
            let _ = black_box(super::recognize_request(black_box(input)));
        }
    }
    std::println!(
        "english_recognition mean_ns={}",
        start.elapsed().as_nanos() / 150_000
    );
}
