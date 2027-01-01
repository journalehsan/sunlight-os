use super::*;
mod pipeline_core;
mod pipeline_errors;
mod pipeline_foreach;
mod pipeline_measure;
mod pipeline_select;
mod pipeline_sort;
mod pipeline_where;
mod regression;

fn run(line: &str, input: impl Iterator<Item = Object>) -> Vec<Object> {
    let args: Vec<String> = line.split_whitespace().map(String::from).collect();
    pipeline::apply(&args[0], &args[1..], Box::new(input), &|e| panic!("{e:?}"))
        .unwrap()
        .collect()
}
fn files() -> impl Iterator<Item = Object> {
    [("b", 2), ("a", 2), ("C", 1), ("c", 4)]
        .into_iter()
        .map(|(n, l)| Object::item(n, false, l, 0, false))
}
fn names(rows: Vec<Object>) -> Vec<String> {
    rows.iter().map(ToString::to_string).collect()
}
mod pipeline_foreach_forms;
mod pipeline_format_cmdlets;
mod pipeline_redirect;
mod pipeline_select_expand;
mod pipeline_where_block;
mod script_block_parse;
