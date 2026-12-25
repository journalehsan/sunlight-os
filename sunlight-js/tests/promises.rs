use sunlight_js::{Context, Value};
fn check(script: &str, expected: &str) {
    let mut js = Context::default();
    js.set_gc_threshold(0);
    js.eval(script, "promise").unwrap();
    assert_eq!(js.eval("trace", "check").unwrap(), Value::string(expected));
}
#[test]
fn reactions_wait_for_turn_and_run_fifo() {
    check("let trace=''; Promise.resolve('A').then(function(x){trace=trace+x;}).then(function(){trace=trace+'C';}); Promise.resolve('B').then(function(x){trace=trace+x;}); trace=trace+'S';","SABC");
}
#[test]
fn returned_promise_is_adopted() {
    check("let trace=''; Promise.resolve(1).then(function(x){return Promise.resolve(x+1);}).then(function(x){trace='value'+x;});","value2");
}
#[test]
fn rejection_and_throw_propagate() {
    check("let trace=''; Promise.reject('x').then(function(){trace='wrong';}).catch(function(reason){throw reason+'!';}).catch(function(reason){trace=reason;});","x!");
}
