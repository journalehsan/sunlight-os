#![cfg(feature = "js-dom-fixture")]

use rappid_rabbit::{
    account_fixture::{FixtureWindow, Measure},
    dom_fixture::FixtureKey,
};

fn click(app: &mut FixtureWindow, node: usize) {
    app.session.click(&mut app.render, node, &Measure).unwrap();
}

fn key(app: &mut FixtureWindow, key: FixtureKey) {
    app.session.key(&mut app.render, key, &Measure).unwrap();
}

fn type_text(app: &mut FixtureWindow, text: &str) {
    for character in text.chars() {
        key(app, FixtureKey::Text(character));
    }
}

fn evaluate(app: &mut FixtureWindow, source: &str) {
    app.session
        .evaluate(&mut app.render, source, &Measure)
        .unwrap();
}

#[test]
fn duplicate_titles_keep_independent_controls_and_counts() {
    let mut app = FixtureWindow::tasks().unwrap();
    let input = app.render.dom.get_element_by_id("task-title").unwrap();
    let add = app.render.dom.query_selector("button").unwrap().unwrap();
    let list = app.render.dom.get_element_by_id("tasks").unwrap();
    let count = app.render.dom.get_element_by_id("remaining").unwrap();
    let check_count = |app: &FixtureWindow, expected| {
        assert_eq!(
            app.render.dom.element_text_content(count).as_deref(),
            Some(expected)
        );
    };
    evaluate(
        &mut app,
        "if (window.fetch !== undefined) throw 'fetch exposed';",
    );

    click(&mut app, input);
    key(&mut app, FixtureKey::Space);
    key(&mut app, FixtureKey::Enter);
    assert!(app.render.dom.children(list).is_empty());
    check_count(&app, "0 remaining");

    type_text(&mut app, "dup");
    key(&mut app, FixtureKey::Enter);
    type_text(&mut app, "dup");
    click(&mut app, add);
    check_count(&app, "2 remaining");
    let [first, second] = *app.render.dom.children(list) else {
        panic!("expected both duplicate rows");
    };
    let delete_first = app.render.dom.children(first)[2];
    let toggle_second = app.render.dom.children(second)[0];
    click(&mut app, toggle_second);
    evaluate(
        &mut app,
        r#"
        if (document.getElementById('task-1').checked ||
            !document.getElementById('task-2').checked) throw 'wrong checkbox';
    "#,
    );
    check_count(&app, "1 remaining");
    click(&mut app, delete_first);
    assert_eq!(app.render.dom.children(list), &[second]);
    evaluate(
        &mut app,
        "if (!document.getElementById('task-2').checked) throw 'lost completion';",
    );
    check_count(&app, "0 remaining");

    click(&mut app, input);
    type_text(&mut app, "<b>x</b>");
    click(&mut app, add);
    check_count(&app, "1 remaining");
    let new_row = app.render.dom.children(list)[1];
    let [toggle_new, label, delete_new] = *app.render.dom.children(new_row) else {
        panic!("expected controls for the new task");
    };
    assert_eq!(
        app.render.dom.element_text_content(label).as_deref(),
        Some("<b>x</b>")
    );
    assert_eq!(app.render.dom.query_selector("b").unwrap(), None);
    click(&mut app, toggle_new);
    check_count(&app, "0 remaining");
    click(&mut app, toggle_new);
    check_count(&app, "1 remaining");
    click(&mut app, delete_new);
    check_count(&app, "0 remaining");
    assert_eq!(app.render.dom.children(list), &[second]);

    click(&mut app, input);
    type_text(&mut app, "next");
    key(&mut app, FixtureKey::Enter);
    let pending = app.render.dom.children(list)[1];
    let delete_completed = app.render.dom.children(second)[2];
    click(&mut app, delete_completed);
    assert_eq!(app.render.dom.children(list), &[pending]);
    check_count(&app, "1 remaining");
}
