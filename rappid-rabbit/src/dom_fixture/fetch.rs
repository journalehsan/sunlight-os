use super::*;
use serde_json::Value as Json;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use sunlight_fetch::{backend::perform_request_filtered, FetchError};
use sunlight_http::ParsedUrl;

pub(super) struct Pending {
    promise: HostRoot,
    receiver: Receiver<Result<(u16, Vec<u8>), FetchError>>,
}

impl FixtureSession {
    pub(crate) fn trusted_release(render: &DocumentRenderState, port: u16) -> JsResult<Self> {
        let mut session = Self::new(render)?;
        let pending = session.pending_fetch.clone();
        session.js.register_native("fetch", move |js, _, args| {
            let promise = js.pending_promise()?;
            let mut slot = pending.borrow_mut();
            if args != [Value::string("/api/releases")] || slot.is_some() {
                js.settle_promise(&promise, Err(Value::string("Request not allowed")))?;
                return Ok(promise);
            }
            let root = js.register_root(promise.clone())?;
            let (sender, receiver) = mpsc::channel();
            let worker = std::thread::Builder::new()
                .name("release-fetch".into())
                .spawn(move || {
                    let url =
                        ParsedUrl::parse(&format!("http://127.0.0.1:{port}/api/releases")).unwrap();
                    let request = crate::build_get_request(&url);
                    let mut policy = |target: &ParsedUrl| {
                        if target.uses_tls() == url.uses_tls()
                            && target.host == url.host
                            && target.port == url.port
                            && target.path == url.path
                        {
                            Ok(())
                        } else {
                            Err(FetchError::BlockedByPolicy)
                        }
                    };
                    let result =
                        perform_request_filtered(url.clone(), request, 64 * 1024, &mut policy)
                            .map(|result| (result.response.status_code, result.body));
                    let _ = sender.send(result);
                });
            if worker.is_err() {
                js.settle_promise(&promise, Err(Value::string("Worker unavailable")))?;
            } else {
                *slot = Some(Pending {
                    promise: root,
                    receiver,
                });
            }
            Ok(promise)
        })?;
        Ok(session)
    }

    pub fn poll_fetch(
        &mut self,
        render: &mut DocumentRenderState,
        measure: &dyn TextMeasurer,
    ) -> JsResult<bool> {
        self.begin(render)?;
        let (promise, result) = {
            let mut slot = self.pending_fetch.borrow_mut();
            let Some(pending) = slot.as_ref() else {
                return Ok(false);
            };
            let result = match pending.receiver.try_recv() {
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => None,
                Ok(reply) => reply.ok(),
            };
            (slot.take().unwrap().promise, result)
        };
        let done = self.js.host_turn(|js| {
            let outcome = match result {
                Some((status, body)) => Ok(response(js, status, body)?),
                None => Err(Value::string("Network request failed")),
            };
            js.settle_promise(&promise.value(), outcome)
        });
        self.flush(render, measure);
        done.map(|_| true)
    }
}

fn response(js: &mut Context, status: u16, body: Vec<u8>) -> JsResult<Value> {
    let object = js.create_object(Some(js.object_prototype()))?;
    js.define_data(
        object,
        "ok",
        Value::Boolean((200..300).contains(&status)),
        false,
    )?;
    js.define_data(object, "status", Value::Number(status.into()), false)?;
    let bytes = RefCell::new(Some(body));
    let json = js.native_function(move |js, this, _| {
        if this != Value::Object(object) {
            return Err(type_error("Invalid Response receiver"));
        }
        let promise = js.pending_promise()?;
        let parsed = match bytes.borrow_mut().take() {
            None => Err(Value::string("Body already consumed")),
            Some(data) => match serde_json::from_slice(&data) {
                Ok(value) => Ok(convert(js, value)?),
                Err(_) => Err(Value::string("Invalid JSON")),
            },
        };
        js.settle_promise(&promise, parsed)?;
        Ok(promise)
    })?;
    js.define_data(object, "json", json, false)?;
    Ok(Value::Object(object))
}

fn convert(js: &mut Context, value: Json) -> JsResult<Value> {
    Ok(match value {
        Json::Null => Value::Null,
        Json::Bool(flag) => Value::Boolean(flag),
        Json::Number(number) => Value::Number(
            number
                .as_f64()
                .ok_or_else(|| type_error("Invalid number"))?,
        ),
        Json::String(text) => Value::string(&text),
        Json::Array(items) => {
            let array = js.create_array()?;
            for (index, item) in items.into_iter().enumerate() {
                let element = convert(js, item)?;
                js.define_data(array, &index.to_string(), element, true)?;
            }
            Value::Object(array)
        }
        Json::Object(fields) => {
            let object = js.create_object(Some(js.object_prototype()))?;
            for (name, item) in fields {
                let field = convert(js, item)?;
                js.define_data(object, &name, field, true)?;
            }
            Value::Object(object)
        }
    })
}
