use super::*;

pub(super) const COMPOUND_PATTERN: &str =
    "increase {initial} by {rise} percent then decrease by {fall} percent";

pub fn understand(input: &str) -> Option<Result<Problem, Failure>> {
    if input.len() > crate::guidance::Budget::CONVERSATION.input_bytes {
        return Some(Err(Failure::Limit));
    }
    let first = input.split_whitespace().next()?;
    if !["reason:", "remaining", "a", "increase", "share", "given"]
        .iter()
        .any(|prefix| first.eq_ignore_ascii_case(prefix))
    {
        return None;
    }
    let normalized = input
        .trim()
        .trim_end_matches(['?', '!', '.'])
        .split_whitespace()
        .collect::<alloc::vec::Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let explicit = normalized.strip_prefix("reason: ");
    let input = explicit.unwrap_or(&normalized);
    if let Some(rest) = input.strip_prefix("remaining budget: ") {
        return Some(compact_budget(rest));
    }
    if let Some(rest) = input.strip_prefix("a process uses ") {
        return Some(narrative_budget(rest));
    }
    if let Some(rest) = input
        .strip_prefix("increase ")
        .filter(|rest| rest.contains("then decrease"))
    {
        return Some(compound(rest));
    }
    if let Some(rest) = input
        .strip_prefix("share ")
        .filter(|rest| rest.contains("after reserving"))
    {
        return Some(share(rest));
    }
    if let Some(rest) = input
        .strip_prefix("given ")
        .filter(|rest| rest.contains(" implies ") || rest.contains("; does "))
    {
        return Some(deduce(rest));
    }
    explicit.map(|_| Err(Failure::Unsupported))
}

fn parts<'a>(input: &'a str, separator: &str) -> Result<(&'a str, &'a str), Failure> {
    input.split_once(separator).ok_or(Failure::MissingPremise)
}

fn literal(input: &str) -> Result<Value, Failure> {
    let input = input.trim();
    if input.is_empty() {
        return Err(Failure::MissingPremise);
    }
    if input.len() > wiseowl_logic::MAX_INPUT_BYTES {
        return Err(Failure::Limit);
    }
    if let Some(number) = wiseowl_logic::number_word(input) {
        return Ok(super::number(number as i128));
    }
    let digits = input.strip_prefix(['+', '-']).unwrap_or(input);
    if digits.is_empty()
        || !digits
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
    {
        return Err(Failure::Ambiguous);
    }
    wiseowl_logic::evaluate(&wiseowl_logic::ComputationRequest::expression(input))
        .map(|result| result.value)
        .map_err(Failure::Execution)
}

pub(super) fn memory(input: &str) -> Result<(Value, Unit), Failure> {
    let (value, unit) = input.trim().rsplit_once(' ').ok_or(Failure::Units)?;
    let unit = match unit {
        "mib" => Unit::MiB,
        "gib" => Unit::GiB,
        _ => return Err(Failure::Units),
    };
    Ok((literal(value)?, unit))
}

fn compact_budget(input: &str) -> Result<Problem, Failure> {
    let (capacity, usage) = parts(input, " total, ")?;
    let (usage, rate) = parts(usage, " used, increase by ")?;
    budget(
        capacity,
        usage,
        rate.strip_suffix(" percent")
            .ok_or(Failure::MissingPremise)?,
    )
}

fn narrative_budget(input: &str) -> Result<Problem, Failure> {
    let (usage, rest) = parts(input, ". its usage increases by ")?;
    let (rate, capacity) = parts(rest, " percent. how much remains from a ")?;
    budget(
        capacity
            .strip_suffix(" budget")
            .ok_or(Failure::MissingPremise)?,
        usage.strip_suffix(" of memory").unwrap_or(usage),
        rate,
    )
}

fn budget(capacity: &str, usage: &str, rate: &str) -> Result<Problem, Failure> {
    let mut problem = Problem::new(Goal::Remaining);
    let (capacity, capacity_unit) = memory(capacity)?;
    let (usage, usage_unit) = memory(usage)?;
    let cap = problem.fact("Capacity", capacity, capacity_unit, 0)?;
    let used = problem.fact("Initial usage", usage, usage_unit, 1)?;
    let rise = problem.fact("Increase", literal(rate)?, Unit::Percent, 2)?;
    for node in [cap, used, rise] {
        problem.require(Constraint::AtLeast(node, 0))?;
    }
    let increase = problem.push(Relation::PercentOf(used, rise))?;
    let allocated = problem.push(Relation::Sum(used, increase))?;
    // Convert usage to the budget's unit before subtracting.
    let used_in_budget_unit = problem.push(Relation::InUnit(allocated, capacity_unit))?;
    problem.goal_node = problem.push(Relation::Difference(cap, used_in_budget_unit))?;
    Ok(problem)
}

fn compound(input: &str) -> Result<Problem, Failure> {
    let (initial, change) = parts(input, " by ")?;
    let (rise, fall) = parts(change, " percent then decrease by ")?;
    let fall = fall
        .strip_suffix(" percent")
        .ok_or(Failure::MissingPremise)?;
    let mut problem = Problem::new(Goal::FinalAmount);
    let initial = problem.fact("initial", literal(initial)?, Unit::Scalar, 0)?;
    let rise = problem.fact("rise", literal(rise)?, Unit::Percent, 1)?;
    let fall = problem.fact("fall", literal(fall)?, Unit::Percent, 2)?;
    for node in [initial, rise, fall] {
        problem.require(Constraint::AtLeast(node, 0))?;
    }
    problem.require(Constraint::AtMost(fall, 100))?;
    let increase = problem.push(Relation::PercentOf(initial, rise))?;
    let increased = problem.push(Relation::Sum(initial, increase))?;
    let decrease = problem.push(Relation::PercentOf(increased, fall))?;
    problem.goal_node = problem.push(Relation::Difference(increased, decrease))?;
    Ok(problem)
}

fn share(input: &str) -> Result<Problem, Failure> {
    let (total, rest) = parts(input, " equally among ")?;
    let (recipients, reserve) = parts(rest, " recipients after reserving ")?;
    let mut problem = Problem::new(Goal::EqualShare);
    let total = problem.fact("Total", literal(total)?, Unit::Scalar, 0)?;
    let count = literal(recipients)?;
    if !matches!(count, Value::Number(value) if value.denominator == 1) {
        return Err(Failure::Constraint);
    }
    let count = problem.fact("Recipients", count, Unit::Scalar, 1)?;
    let reserve = problem.fact("Reserve", literal(reserve)?, Unit::Scalar, 2)?;
    for node in [total, count, reserve] {
        problem.require(Constraint::AtLeast(node, 0))?;
    }
    let available = problem.push(Relation::Difference(total, reserve))?;
    problem.goal_node = problem.push(Relation::Quotient(available, count))?;
    Ok(problem)
}

fn proposition(input: &str) -> Result<&str, Failure> {
    if input.is_empty()
        || input.len() > 24
        || !input.bytes().all(|c| c.is_ascii_lowercase() || c == b'_')
    {
        return Err(Failure::Unsupported);
    }
    Ok(input)
}

enum Premise<'a> {
    Assertion(&'a str, bool),
    Implication(&'a str, &'a str),
}

fn deduce(input: &str) -> Result<Problem, Failure> {
    let mut premises = heapless::Vec::<Premise<'_>, 7>::new();
    let (clauses, goal) = input
        .rsplit_once("; does ")
        .ok_or(Failure::MissingPremise)?;
    let goal = proposition(goal.strip_suffix(" follow").ok_or(Failure::Unsupported)?)?;
    for clause in clauses.split("; ") {
        let clause = if let Some((from, to)) = clause.split_once(" implies ") {
            Premise::Implication(proposition(from)?, proposition(to)?)
        } else {
            let (name, truth) = parts(clause, " is ")?;
            let truth = match truth {
                "true" => true,
                "false" => false,
                _ => return Err(Failure::Ambiguous),
            };
            Premise::Assertion(proposition(name)?, truth)
        };
        premises.push(clause).map_err(|_| Failure::Limit)?;
    }
    for (index, premise) in premises.iter().enumerate() {
        if let Premise::Assertion(name, truth) = premise {
            if premises[..index]
                .iter()
                .any(|other| matches!(other, Premise::Assertion(n, t) if n == name && t != truth))
            {
                return Err(Failure::Conflict);
            }
        }
    }

    let mut problem = Problem::new(Goal::Conclusion);
    problem.conclusion = Some(heapless::String::try_from(goal).map_err(|_| Failure::Limit)?);
    let mut path = heapless::Vec::<(&str, u8), 3>::new();
    let mut target = goal;
    let mut denied = false;
    let (source, assertion) = loop {
        if path.iter().any(|(visited, _)| *visited == target) {
            return Err(Failure::InvalidPlan);
        }
        let mut asserted_true = None;
        let mut asserted_false = false;
        let mut incoming = None;
        for (index, premise) in premises.iter().enumerate() {
            match premise {
                Premise::Assertion(name, truth) if *name == target => {
                    if *truth {
                        asserted_true = Some(index as u8);
                    } else {
                        asserted_false = true;
                    }
                }
                Premise::Implication(from, to) if *to == target => {
                    if incoming.replace((*from, index as u8)).is_some() {
                        return Err(Failure::Ambiguous);
                    }
                }
                _ => {}
            }
        }
        // A negative statement cannot be used as evidence for a positive conclusion.
        denied |= asserted_false;
        if let Some(index) = asserted_true {
            break (target, index);
        }
        let (from, index) = incoming.ok_or(Failure::UnknownConclusion)?;
        path.push((target, index)).map_err(|_| Failure::Limit)?;
        target = from;
    };
    if denied {
        return Err(Failure::Conflict);
    }
    if path.is_empty() {
        return Err(Failure::Unsupported);
    }
    let boolean = Value::Boolean(true);
    let mut result = problem.fact("Stated premise", boolean, Unit::Truth, assertion)?;
    let mut from = source;
    for (to, index) in path.iter().copied().rev() {
        let rule = problem.fact("Stated implication", boolean, Unit::Truth, index)?;
        problem
            .relations_evidence
            .push(Implication {
                from: heapless::String::try_from(from).map_err(|_| Failure::Limit)?,
                to: heapless::String::try_from(to).map_err(|_| Failure::Limit)?,
                premise: index,
            })
            .map_err(|_| Failure::Limit)?;
        result = problem.push(Relation::ModusPonens(result, rule))?;
        from = to;
    }
    problem.goal_node = result;
    Ok(problem)
}

impl Problem {
    pub(super) fn new(goal: Goal) -> Self {
        Self {
            goal,
            goal_node: 0,
            relations: heapless::Vec::new(),
            constraints: heapless::Vec::new(),
            conclusion: None,
            relations_evidence: heapless::Vec::new(),
        }
    }

    pub(super) fn push(&mut self, relation: Relation) -> Result<usize, Failure> {
        let index = self.relations.len();
        self.relations.push(relation).map_err(|_| Failure::Limit)?;
        Ok(index)
    }

    fn require(&mut self, condition: Constraint) -> Result<(), Failure> {
        self.constraints.push(condition).map_err(|_| Failure::Limit)
    }

    pub(super) fn fact(
        &mut self,
        role: &'static str,
        value: Value,
        unit: Unit,
        premise: u8,
    ) -> Result<usize, Failure> {
        self.push(Relation::Fact(Fact {
            role,
            value,
            unit,
            premise,
        }))
    }
}
