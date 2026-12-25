use super::*;

fn bind<'a>(bindings: &str, handlers: &'a Handlers) -> Result<Demo<'a>, String> {
    Demo::bind(Form::load(FORM).unwrap(), bindings, handlers)
}

fn paint(demo: &mut Demo<'_>) {
    let mut pixels = vec![0; (WIDTH * HEIGHT) as usize];
    let mut canvas = Canvas::new(&mut pixels, WIDTH, WIDTH, HEIGHT);
    demo.view(&mut canvas, &Theme::sunlight_dark());
}

fn button_click(demo: &Demo<'_>) -> Event {
    assert!(demo.button_bounds.w > 0 && demo.button_bounds.h > 0);
    Event::click(demo.button_bounds.x + 1, demo.button_bounds.y + 1)
}

#[test]
fn click_runs_explicit_binding_and_updates_label_by_id() {
    let handlers = solar_basic::parse_handlers(BASIC).unwrap();
    let mut demo = bind(BINDINGS, &handlers).unwrap();
    paint(&mut demo);
    assert!(!demo.update(Event::click(0, 0)));
    assert_eq!(demo.form.label.text, "Ready");
    assert!(demo.update(button_click(&demo)));
    assert_eq!(demo.form.label.id, "result");
    assert_eq!(demo.form.label.text, "42");

    let mut unbound = bind("", &handlers).unwrap();
    paint(&mut unbound);
    assert!(!unbound.update(button_click(&unbound)));
    assert_eq!(unbound.form.label.text, "Ready");
}

#[test]
fn binding_errors_name_the_missing_button_or_handler() {
    let handlers = solar_basic::parse_handlers(BASIC).unwrap();
    assert_eq!(
        bind("missing Click ShowResult", &handlers).err().unwrap(),
        "Click source 'missing' is not a button in form.xml; available button: 'compute'."
    );
    assert_eq!(
        bind("compute Click MissingHandler", &handlers)
            .err()
            .unwrap(),
        "Click on 'compute' references missing handler 'MissingHandler' in handlers.bas."
    );
}

#[test]
fn handler_errors_point_at_the_missing_label_or_arithmetic_operator() {
    for (source, expected) in [
        (
            "SUB ShowResult\n    SETLABEL missing, 2 + 3\nEND SUB",
            "handlers.bas:2:14: runtime error: SETLABEL target 'missing' is not a label in form.xml; available label: 'result'.",
        ),
        (
            "SUB ShowResult\n    SETLABEL result, 9 / 0\nEND SUB",
            "handlers.bas:2:24: runtime error: Division by zero error.",
        ),
    ] {
        let handlers = solar_basic::parse_handlers(source).unwrap();
        let mut demo = bind(BINDINGS, &handlers).unwrap();
        paint(&mut demo);
        let error = demo.dispatch(button_click(&demo)).unwrap_err();
        assert_eq!(basic_error(source, &error), expected);
        assert_eq!(demo.form.label.text, "Ready");
    }
}
