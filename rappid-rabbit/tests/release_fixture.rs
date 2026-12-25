#![cfg(feature = "js-dom-fixture")]
use rappid_rabbit::{
    account_fixture::{document, FixtureWindow, Measure},
    dom_fixture::FixtureSession,
};
use std::{
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};
fn exercise(reply: Option<&str>, script: &str, expected: &str) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    if let Some(reply) = reply {
        let reply = reply.to_owned();
        std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut data = [0; 2048];
            let count = stream.read(&mut data).unwrap();
            assert!(data[..count].starts_with(b"GET /api/releases HTTP/"));
            std::thread::sleep(Duration::from_millis(100));
            stream.write_all(reply.as_bytes()).unwrap();
        });
    } else {
        drop(server);
    }
    let FixtureWindow {
        mut render,
        mut session,
        ..
    } = FixtureWindow::releases(port).unwrap();
    session.stress_gc();
    session.evaluate(&mut render, script, &Measure).unwrap();
    session.collect().unwrap();
    let start = Instant::now();
    while !session.poll_fetch(&mut render, &Measure).unwrap() {
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "no completion on {port}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    session
        .evaluate(
            &mut render,
            &format!("if(result!=='{expected}') throw result;"),
            &Measure,
        )
        .unwrap();
}
#[test]
fn delayed_response_json() {
    exercise(Some("HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\n[\"one\"]"),"let result='loading'; fetch('/api/releases').then(function(r){if(!r.ok) throw 'http';return r.json();}).then(function(items){result=items[0];}); if(result!=='loading') throw 'early';","one");
}
#[test]
fn missing_resolves() {
    exercise(Some("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"),"let result=''; fetch('/api/releases').then(function(r){if(r.ok===false) result='status'+r.status;});","status404");
}
#[test]
fn refused_rejects() {
    exercise(
        None,
        "let result=''; fetch('/api/releases').catch(function(){result='offline';});",
        "offline",
    );
}

#[test]
fn localhost_does_not_install_fetch() {
    let mut render = document(1);
    render.final_url = "http://127.0.0.1:8765/".into();
    let mut session = FixtureSession::new(&render).unwrap();
    session
        .evaluate(
            &mut render,
            "if(globalThis.fetch!==undefined) throw 'ambient access';",
            &Measure,
        )
        .unwrap();
}

#[test]
fn rejects_other_ports_and_options_before_transport() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut app = FixtureWindow::releases(8765).unwrap();
    let script=format!("let denied=0;function blocked(){{denied=denied+1;}} fetch('http://{}/api/releases').catch(blocked);fetch('/api/releases',{{method:'POST'}}).catch(blocked);",listener.local_addr().unwrap());
    app.session
        .evaluate(&mut app.render, &script, &Measure)
        .unwrap();
    app.session
        .evaluate(&mut app.render, "if(denied!==2)throw 'policy';", &Measure)
        .unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn redirect_never_reaches_second_origin() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let response = format!(
        "HTTP/1.1 302 Found\r\nLocation: http://{}/api/releases\r\nContent-Length: 0\r\n\r\n",
        listener.local_addr().unwrap()
    );
    exercise(
        Some(&response),
        "let result='';fetch('/api/releases').catch(function(){result='blocked';});",
        "blocked",
    );
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn malformed_json_rejects() {
    exercise(Some("HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n["),"let result='';fetch('/api/releases').then(function(r){return r.json();}).catch(function(){result='invalid';});","invalid");
}
