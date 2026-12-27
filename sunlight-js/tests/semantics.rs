use std::{cell::RefCell, rc::Rc};
use sunlight_js::{Context, Error, ErrorKind, Limits, Value};
fn eval(s: &str) -> Value {
    Context::default().eval(s, "test.js").unwrap()
}
fn number(s: &str, n: f64) {
    assert_eq!(eval(s), Value::Number(n), "{s}");
}
fn yes(s: &str) {
    assert_eq!(eval(s), Value::Boolean(true), "{s}");
}
fn error(s: &str, k: ErrorKind) {
    assert_eq!(
        Context::default().eval(s, "bad.js").unwrap_err().kind,
        k,
        "{s}"
    );
}
#[test]
fn string_trim() {
    yes(r#"' \t\uFEFFtask\u00a0\n'.trim() === 'task';"#);
    yes(r#"' \u3000'.trim() === '';"#);
    yes(r#"' \uD800 '.trim() === '\uD800';"#);
}
#[test]
fn precedence() {
    number("2 + 3 * 4;", 14.0);
    number("(2 + 3) * 4;", 20.0);
    yes("2 + 2 === 4 && 3 < 4;");
    number("false ? 1 : true ? 2 : 3;", 2.0);
    number("let a; let b; a = b = 9; a + b;", 18.0);
}
#[test]
fn diagnostics() {
    let e = Context::default()
        .eval("let x = 1;\nlet y = ;", "location.js")
        .unwrap_err();
    assert_eq!(
        (&*e.source, e.line, e.column, e.offset),
        ("location.js", 2, 9, 19)
    );
    error("const x;", ErrorKind::Syntax);
    error("let x; let x;", ErrorKind::Syntax);
    error("break;", ErrorKind::Syntax);
    error("return 1;", ErrorKind::Syntax);
    error("for (;;) { function f() { break; } }", ErrorKind::Syntax);
    error("function f(x,x) {}", ErrorKind::Syntax);
    error("function f(x) { let x; }", ErrorKind::Syntax);
}
#[test]
fn lexical_scope() {
    number("let x = 1; { let x = 2; x = 3; } x;", 1.0);
    error("let x = x;", ErrorKind::Reference);
    error("let x = 1; { x; let x = 2; }", ErrorKind::Reference);
    error("{ x = 2; let x; }", ErrorKind::Reference);
    error("const x = 1; x = 2;", ErrorKind::Type);
    number("const o = {x: 1}; o.x = 2; o.x;", 2.0);
    number("{ let undefined = 3; undefined; }", 3.0); // separate inner lexical scope checked below
}
#[test]
fn object_property_shorthand() {
    number("let x=7; const obj={x}; x=9; obj.x;", 7.0);
    error("({missing});", ErrorKind::Reference);
    error("({'x'});", ErrorKind::Syntax);
    error("({true});", ErrorKind::Syntax);
    error("({__proto__});", ErrorKind::Syntax);
    yes("({true:1, 'x':2}).true === 1;");
}
#[test]
fn functions() {
    number(
        "f(5); function f(n) { if (n < 2) { return 1; } return n * f(n - 1); }",
        120.0,
    );
    number(
        "const f = function self(n) { return n < 2 ? 1 : n * self(n-1); }; f(5);",
        120.0,
    );
    number("function make() { let n = 0; return () => { n = n + 1; return n; }; } const c = make(); c(); c();",2.0);
    number(
        "function f() { let x=1; { function g() { return x; } return g(); } } f();",
        1.0,
    );
    yes("function f() {} f() === undefined;");
}
#[test]
fn loops() {
    number(
        "let s=0; for (let i=0; i<6; i=i+1) { if(i===2) {continue;} if(i===5) {break;} s=s+i; } s;",
        8.0,
    );
    number("let x=0; while(x<3) { x=x+1; } x;", 3.0);
    number(
        "const fs=[]; for(let i=0;i<3;i=i+1) { fs[i]=()=>i; } fs[0]()*100+fs[1]()*10+fs[2]();",
        12.0,
    );
    number(
        "let init; function seed(f){init=f;return 0;} for(let i=seed(()=>i);i<1;i=i+1) {} init();",
        0.0,
    );
}
#[test]
fn values_and_short_circuit() {
    yes("null !== undefined && NaN !== NaN && 0 === -0;");
    number(
        "let n=0; false && (n=1); true || (n=2); 3 ?? (n=3); n;",
        0.0,
    );
    number("0 || 7;", 7.0);
    number("0 ?? 7;", 0.0);
    number("null ?? 7;", 7.0);
    assert_eq!(eval("'a'+2;"), Value::string("a2"));
    number("null + true + +'2';", 3.0);
    yes("'20' < '3';");
    yes("1/0 === Infinity;");
}
#[test]
fn this_rules() {
    yes("function f(){return this;} f() === undefined;");
    number("const o={x:7,m(){return this.x;}}; (o.m)();", 7.0);
    yes("const o={m(){return this;}}; const f=o.m; f()===undefined;");
    number(
        "const o={x:9,m(){return ()=>this.x;}};const f=o.m();f();",
        9.0,
    );
    yes("const o={f:()=>this};o.f()===globalThis;");
}
#[test]
fn evaluation_order() {
    number("let n=0;const a={};function base(){n=n*10+1;return a;}function key(){n=n*10+2;return 'x';}function rhs(){n=n*10+3;return 8;}base()[key()]=rhs();n;",123.0);
    number(
        "let n=0;function arg(x){n=n*10+x;return x;}function f(a,b){return n;}f(arg(1),arg(2));",
        12.0,
    );
    number("let o={x:1};let old=o;o.x=(o={x:2});old.x.x;", 2.0);
}
#[test]
fn array_map_callback_and_holes() {
    yes(r#"
        const source = Array(4);
        source[1] = 7;
        source[2] = undefined;
        const receiver = {offset: 10};
        let visits = '';
        const result = source.map(function(value, index, array) {
            if (this !== receiver || array !== source || value !== source[index]) throw 'callback';
            visits = visits + index;
            return value === undefined ? index : value + this.offset + index;
        }, receiver);
        visits === '12' && result !== source && result.length === 4 &&
            !result.hasOwnProperty('0') && result[1] === 18 && result[2] === 2 &&
            !result.hasOwnProperty('3') && source[1] === 7;
    "#);
    error("[].map(null)", ErrorKind::Type);
}
#[test]
fn objects_arrays_strings() {
    yes("const a={};const b={};a===a && a!==b;");
    yes("const a={x:undefined};a.x===undefined && a.missing===undefined;");
    number("const a=[1,2];a[4]=9;a.length;", 5.0);
    yes("const a=[1,2,3];a.length=1;a[2]===undefined;");
    error("const a=[];a.length=1.5;", ErrorKind::Range);
    number("'😀'.length;", 2.0);
    yes("'😀'[0] === '\\uD83D' && '😀'[1] === '\\uDE00';");
    yes("const o={};o['\\uD800']=3;o['\\uD800']===3;");
    error("null.x;", ErrorKind::Type);
    error("'a'.x=2;", ErrorKind::Type);
}
#[test]
fn host_and_prototypes() {
    let mut c = Context::default();
    let proto = c.create_object(Some(c.object_prototype())).unwrap();
    c.define_data(proto, "x", Value::Number(7.0), true).unwrap();
    let o = c.create_object(Some(proto)).unwrap();
    c.set_global("host", Value::Object(o)).unwrap();
    assert_eq!(c.eval("host.x;", "host.js").unwrap(), Value::Number(7.0));
    c.eval("host.x=9;", "host.js").unwrap();
    assert_eq!(
        c.get_property(Value::Object(proto), "x").unwrap(),
        Value::Number(7.0)
    );
    c.define_data(o, "empty", Value::Undefined, true).unwrap();
    assert!(c.has_own(o, "empty").unwrap());
    assert!(!c.has_own(o, "missing").unwrap());
    let state = Rc::new(RefCell::new(Value::Number(1.0)));
    let read = state.clone();
    let write = state.clone();
    let get = c
        .native_function(move |_, _, _| Ok(read.borrow().clone()))
        .unwrap();
    let set = c
        .native_function(move |_, _, args| {
            *write.borrow_mut() = args[0].clone();
            Ok(Value::Undefined)
        })
        .unwrap();
    c.define_accessor(o, "state", Some(get), Some(set)).unwrap();
    assert_eq!(
        c.eval("host.state=42;host.state;", "host.js").unwrap(),
        Value::Number(42.0)
    );
    c.register_native("fail", |_, _, _| {
        Err(Error::new(ErrorKind::Type, "native failure"))
    })
    .unwrap();
    let e = c.eval("fail();", "native.js").unwrap_err();
    assert_eq!(e.kind, ErrorKind::Type);
    assert_eq!(e.source, "native.js");
    c.register_native("nested", |c, _, _| c.eval("host.state;", "nested.js"))
        .unwrap();
    assert_eq!(
        c.eval("nested();", "outer.js").unwrap(),
        Value::Number(42.0)
    );
    let foreign = Context::default().create_object(None).unwrap();
    assert!(c.set_global("foreign", Value::Object(foreign)).is_err());
}
#[test]
fn exceptions_and_limits() {
    let e = Context::default()
        .eval("function f(){throw 7;}f();", "throw.js")
        .unwrap_err();
    assert_eq!(e.thrown, Some(Value::Number(7.0)));
    for s in [
        "while(true) {}",
        "for(;;) {}",
        "function f(){return f();} f();",
    ] {
        error(s, ErrorKind::Limit);
    }
    let mut c = Context::new(Limits {
        arena_entries: 20,
        ..Limits::default()
    });
    assert_eq!(
        c.eval("while(true) {let o={};}", "arena.js")
            .unwrap_err()
            .kind,
        ErrorKind::Limit
    );
    assert!(Context::default()
        .eval(
            &format!("{}0{}", "(".repeat(200), ")".repeat(200)),
            "deep.js"
        )
        .is_err());
}
#[test]
fn teardown() {
    struct Probe(Rc<RefCell<usize>>);
    impl Drop for Probe {
        fn drop(&mut self) {
            *self.0.borrow_mut() += 1;
        }
    }
    let drops = Rc::new(RefCell::new(0));
    for _ in 0..200 {
        let mut c = Context::default();
        let p = Probe(drops.clone());
        c.register_native("probe", move |_, _, _| {
            let _ = &p;
            Ok(Value::Undefined)
        })
        .unwrap();
        c.eval(
            "let o={};o.self=o;function f(){return o;}o.f=f;",
            "cycle.js",
        )
        .unwrap();
        c.close().unwrap();
        assert!(c.eval("1;", "closed.js").is_err());
        assert_eq!(c.arena_usage(), (0, 0));
    }
    assert_eq!(*drops.borrow(), 200);
}
#[test]
fn unsupported_is_rejected_before_side_effects() {
    for s in [
        "with({}) {}",
        "010;",
        "'\\1';",
        "class X {}",
        "import 'file';",
        "export {};",
        "let {x}=o;",
        "[...a];",
        "a?.b;",
        "`template`;",
        "async function f(){}",
        "function* f(){}",
        "try {} catch(e) {}",
        "new.target;",
        "let = ;",
        "1++;",
        "let x=1; x+=1;",
        "if(true) function f(){}",
        "true ?? false || true;",
    ] {
        let mut c = Context::default();
        let seen = Rc::new(RefCell::new(false));
        let flag = seen.clone();
        c.register_native("mark", move |_, _, _| {
            *flag.borrow_mut() = true;
            Ok(Value::Undefined)
        })
        .unwrap();
        assert!(
            c.eval(&format!("mark(); {s}"), "unsupported.js").is_err(),
            "{s}"
        );
        assert!(!*seen.borrow(), "{s}");
    }
}

#[test]
fn enumeration_and_constructor_subset() {
    yes("const p={hidden:1,c:1};const o=Object.create(p);o.b=1;o[10]=0;o[2]=0;o.a=1;Object.defineProperty(o,'hidden',{value:0});let s='';for(var k in o)s=s+k+',';s==='2,10,b,a,c,'");
    yes("const f=[];for(const k in {a:1,b:2})f.push(()=>k);f[0]()+f[1]()==='ab'");
    error("let k={}; for(let k in k){}", ErrorKind::Reference);
    error("for(let k in {}){var k;}", ErrorKind::Syntax);
    yes("function F(x){this.x=x;}const f=new F(4);f.x===4 && Object.getPrototypeOf(f)===F.prototype");
    yes("const o={F:function(){return {x:9};}};new o.F().x===9 && new Array(2).length===2");
    error("new (()=>0)()", ErrorKind::Type);
    error("new ({m(){}}).m()", ErrorKind::Type);
    yes("const o={valueOf(){return 7;}};o=='7' && o!=null && 0==false && null==undefined");
}

#[test]
fn variable_declarations_hoist_to_the_enclosing_call() {
    yes("(function(){ const before = targetElement; var targetElement = 'event'; return before === undefined && targetElement === 'event'; })()");
    yes("(function(x){ var x, x; if(false) var never = 1; { var value = x; } return x === 7 && value === 7 && never === undefined; })(7)");
    yes("(function(){ var f; return f() === 4; function f(){ return 4; } })()");
    yes("(function(f){ function f(){ return 4; } return f() === 4; })(0)");
    yes("(function(){ const fs=[]; for(var i=0;i<3;i=i+1){fs.push(()=>i);} return fs[0]() === 3 && fs[2]() === 3; })()");
    yes("(function(){ let value=3; function inner(){var value=4;return value;} return inner()===4 && value===3; })()");
}

#[test]
fn variable_declaration_conflicts_are_early_errors() {
    let mut context = Context::default();
    for (source, column) in [
        ("let x; if(false){var x;}", 22),
        ("{var x; const x=1;}", 6),
        ("for(let i=0;false;) {var i;}", 26),
        ("{function x(){} var x;}", 21),
    ] {
        let error = context.check_syntax(source, "var-conflict.js").unwrap_err();
        assert_eq!(error.kind, ErrorKind::Syntax);
        assert_eq!((error.line, error.column), (1, column), "{source}");
    }
    let error = context
        .eval(
            "globalThis.touched=true; {var y; let y;}",
            "before-effects.js",
        )
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Syntax);
    assert_eq!(
        context.eval("globalThis.touched", "probe").unwrap(),
        Value::Undefined
    );
}

#[test]
fn non_escape_characters_and_hex_escape_diagnostics() {
    yes(r#"'\é\😀\q' === 'é😀q'"#);
    let c = Context::default();
    for (source, offset) in [(r#"'é\8'"#, 4), (r#"'é\u+123'"#, 5), (r#"'\xé'"#, 3)] {
        let error = c.check_syntax(source, "escape.js").unwrap_err();
        assert_eq!((error.kind, error.offset), (ErrorKind::Syntax, offset));
    }
}

#[test]
fn global_var_uses_the_document_local_global_object() {
    let mut context = Context::default();
    context.set_gc_threshold(0);
    context
        .eval("var x=2; var x; {var y=3;}", "first.js")
        .unwrap();
    assert_eq!(
        context
            .eval("globalThis.x=7; var x; x+y", "second.js")
            .unwrap(),
        Value::Number(10.0)
    );
    assert_eq!(
        context.eval("let x", "collision.js").unwrap_err().kind,
        ErrorKind::Syntax
    );
    assert_eq!(
        context
            .eval("var undefined=1", "protected.js")
            .unwrap_err()
            .kind,
        ErrorKind::Type
    );
    assert_eq!(
        context
            .eval("let untouched=3; var untouched", "collision.js")
            .unwrap_err()
            .kind,
        ErrorKind::Syntax
    );
    context.eval("let prior=3", "lexical.js").unwrap();
    let collision = context
        .eval("var other=3; var prior", "collision.js")
        .unwrap_err();
    assert_eq!((collision.kind, collision.column), (ErrorKind::Syntax, 18));
    assert_eq!(
        context.eval("other", "probe").unwrap_err().kind,
        ErrorKind::Reference
    );
    assert_eq!(
        context.eval("const d=Object.getOwnPropertyDescriptor(globalThis,'x'); d.writable && d.enumerable && !d.configurable", "descriptor").unwrap(),
        Value::Boolean(true)
    );
    assert_eq!(
        Context::default()
            .eval("x", "isolated.js")
            .unwrap_err()
            .kind,
        ErrorKind::Reference
    );
    assert_eq!(
        context
            .eval("function y(){return x;} var y; y()", "third.js")
            .unwrap(),
        Value::Number(7.0)
    );
}

#[test]
fn callback_roots_and_reentry_guards() {
    let mut c = Context::default();
    c.register_native("bounce", |c, _, args| {
        assert!(c.close().is_err());
        c.eval("const garbage = [{}, {}, {}];", "inside.js")?;
        c.get_property(args[0].clone(), "value")
    })
    .unwrap();
    assert_eq!(
        c.eval("bounce({value: 23});", "roots.js").unwrap(),
        Value::Number(23.0)
    );
    c.register_native("again", |c, _, _| c.eval("again();", "reentry.js"))
        .unwrap();
    assert_eq!(
        c.eval("again();", "outer.js").unwrap_err().kind,
        ErrorKind::Limit
    );
    assert_eq!(
        c.eval("6*7;", "after-error.js").unwrap(),
        Value::Number(42.0)
    );
}

#[test]
fn property_descriptors_and_order() {
    let mut c = Context::default();
    let proto = c.create_object(Some(c.object_prototype())).unwrap();
    c.define_data(proto, "locked", Value::Number(3.0), false)
        .unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let out = seen.clone();
    let setter = c
        .native_function(move |_, receiver, args| {
            out.borrow_mut().push((receiver, args[0].clone()));
            Ok(Value::Undefined)
        })
        .unwrap();
    c.define_accessor(proto, "field", None, Some(setter))
        .unwrap();
    let child = c.create_object(Some(proto)).unwrap();
    c.set_global("child", Value::Object(child)).unwrap();
    c.eval("child.field=8;", "setter.js").unwrap();
    assert_eq!(seen.borrow()[0], (Value::Object(child), Value::Number(8.0)));
    assert_eq!(
        c.eval("child.locked=4;", "readonly.js").unwrap_err().kind,
        ErrorKind::Type
    );
    assert!(c.define_data(proto, "locked", Value::Null, true).is_err());
    c.register_native("rhs", |_, _, _| {
        Err(Error::new(ErrorKind::Exception, "RHS evaluated"))
    })
    .unwrap();
    assert_eq!(
        c.eval("missing=rhs();", "order.js").unwrap_err().kind,
        ErrorKind::Exception
    );
}

#[test]
fn numeric_strings_and_source_limits() {
    for source in ["1e21", "1e-7", "1e-6", "-1/0", "1e30"] {
        assert!(!eval(source).display().contains("inf"));
    }
    let mut c = Context::new(Limits {
        source_bytes: 3,
        ..Limits::default()
    });
    assert_eq!(
        c.eval("1234", "large.js").unwrap_err().kind,
        ErrorKind::Limit
    );
    let mut c = Context::new(Limits {
        string_units: 4,
        ..Limits::default()
    });
    assert_eq!(
        c.eval("'abc'+'def';", "large-string.js").unwrap_err().kind,
        ErrorKind::Limit
    );
    let deep = (0..150).map(|_| "1+").collect::<String>() + "1";
    assert_eq!(
        Context::default().eval(&deep, "chain.js").unwrap_err().kind,
        ErrorKind::Limit
    );
    assert_eq!(
        eval("function f(){return\r9;} f()===undefined;"),
        Value::Boolean(true)
    );
    assert_eq!(
        eval("function f(){return\u{2028}9;} f()===undefined;"),
        Value::Boolean(true)
    );
}

#[test]
fn deferred_property_key_conversion() {
    assert_eq!(eval("let s='';const key={toString(){s=s+'k';return 'x';}};const o={};function rhs(){s=s+'r';return 1;}o[key]=rhs();s"),Value::string("rk"));
    let mut c = Context::default();
    c.register_native("rhs", |_, _, _| {
        Err(Error::new(ErrorKind::Exception, "RHS evaluated"))
    })
    .unwrap();
    assert_eq!(
        c.eval("null.x=rhs();", "null-write.js").unwrap_err().kind,
        ErrorKind::Exception
    );
}
