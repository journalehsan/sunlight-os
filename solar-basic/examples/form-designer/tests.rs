use super::*;

#[test]
fn bundled_files_round_trip_and_run() {
    let directory = tempfile::tempdir().unwrap();
    let copy = directory.path().join("form.xml");
    let original = Form::open(&sample_path()).unwrap();
    original.save(&copy).unwrap();
    for name in ["form.xml", "handlers.bas", "bindings.txt"] {
        assert_eq!(
            std::fs::read(copy.with_file_name(name)).unwrap(),
            std::fs::read(sample_path().with_file_name(name)).unwrap()
        );
    }
    let mut designer = Designer::open(copy).unwrap();
    designer.action(Action::Preview).unwrap();
    designer
        .press(designer.layout.form.origin().offset(24, 24))
        .unwrap();
    assert_eq!(designer.preview.unwrap().controls[1].text, "42");
    assert_eq!(designer.form.controls[1].text, "Ready");
}

#[test]
fn edited_project_reopens_with_working_bindings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("form.xml");
    let mut designer = Designer::open(sample_path()).unwrap();
    let origin = designer.layout.form.origin();
    designer.press(origin.offset(20, 20)).unwrap();
    designer.motion(origin.offset(168, 88));
    designer.press(origin.offset(272, 112)).unwrap();
    designer.motion(origin.offset(304, 128));
    let form = &mut designer.form;
    form.rename(0, "btnCalculate").unwrap();
    form.rename(1, "output").unwrap();
    form.set_text(0, "A & B < \"42\"");
    let extra = form.add(Kind::Button).unwrap();
    form.set_click(extra, "Reset").unwrap();
    form.save(&path).unwrap();
    let mut reopened = Form::open(&path).unwrap();
    assert_eq!(reopened.controls[0].bounds, Rect::new(160, 80, 144, 48));
    assert_eq!(reopened.controls[0].text, form.controls[0].text);
    assert_eq!(reopened.controls[0].id, "btnCalculate");
    let handlers = parse_handlers(&reopened.basic).unwrap();
    for (index, expected) in [(0, "42"), (extra, "0")] {
        handlers
            .get(reopened.controls[index].click.as_ref().unwrap())
            .unwrap()
            .run(&mut reopened)
            .unwrap();
        assert_eq!(reopened.controls[1].text, expected);
    }
}

#[test]
fn first_button_has_a_runnable_stub() {
    let mut form = Form::default();
    let index = form.add(Kind::Button).unwrap();
    let [xml, bindings, basic] = form.sources();
    let mut loaded = Form::parse(xml, bindings, basic).unwrap();
    parse_handlers(&loaded.basic)
        .unwrap()
        .get(loaded.controls[index].click.as_ref().unwrap())
        .unwrap()
        .run(&mut loaded)
        .unwrap();
    assert_eq!(loaded.controls[1].text, "0");
}

#[test]
fn invalid_property_blocks_save_without_losing_the_edit() {
    let mut designer = Designer::open(sample_path()).unwrap();
    designer.focus(Field::W);
    designer.update(Event::Key('0'));
    assert!(designer.action(Action::Save).is_err());
    assert_eq!(designer.edit.unwrap().input.value(), "0");
    assert_eq!(designer.form.controls[0].bounds.w, 112);
}
