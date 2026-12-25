use super::*;

type Outcome = Result<Value, Value>;
#[derive(Clone, Default)]
pub(super) struct Promise {
    outcome: Option<Outcome>,
    reactions: Vec<Reaction>,
}
#[derive(Clone)]
struct Reaction {
    child: Value,
    fulfilled: Value,
    rejected: Value,
}
pub(super) struct Job(Reaction, Outcome);

impl Reaction {
    fn trace(&self, visit: &mut impl FnMut(&Value)) {
        visit(&self.child);
        visit(&self.fulfilled);
        visit(&self.rejected);
    }
}
impl Promise {
    pub(super) fn trace(&self, mut visit: impl FnMut(&Value)) {
        if let Some(Ok(value) | Err(value)) = &self.outcome {
            visit(value);
        }
        for reaction in &self.reactions {
            reaction.trace(&mut visit);
        }
    }
}
impl Job {
    pub(super) fn trace(&self, mut visit: impl FnMut(&Value)) {
        self.0.trace(&mut visit);
        let (Ok(value) | Err(value)) = &self.1;
        visit(value);
    }
}
impl Context {
    pub(super) fn install_promises(&mut self) -> JsResult<()> {
        let namespace = self.create_object(Some(self.object_proto))?;
        for (name, reject) in [("resolve", false), ("reject", true)] {
            let method = self.native_function(move |js, _, args| {
                let value = args.first().cloned().unwrap_or(Value::Undefined);
                if !reject && js.is_promise(&value) {
                    return Ok(value);
                }
                let promise = js.pending_promise()?;
                js.settle_promise(&promise, if reject { Err(value) } else { Ok(value) })?;
                Ok(promise)
            })?;
            self.define_data(namespace, name, method, false)?;
        }
        self.set_global("Promise", Value::Object(namespace))
    }

    fn is_promise(&self, value: &Value) -> bool {
        matches!(value,Value::Object(handle) if matches!(self.object(*handle).map(|obj| &obj.kind),Ok(ObjectKind::Promise(_))))
    }
    fn promise_state(&mut self, value: &Value) -> JsResult<&mut Promise> {
        self.validate(value)?;
        if let Value::Object(handle) = value {
            if let ObjectKind::Promise(state) = &mut self.objects[handle.1].kind {
                return Ok(state);
            }
        }
        Err(Error::new(ErrorKind::Type, "expected Promise receiver"))
    }
    pub fn pending_promise(&mut self) -> JsResult<Value> {
        let handle = self.alloc(ObjectKind::Promise(Box::default()), Some(self.object_proto))?;
        for (name, catch) in [("then", false), ("catch", true)] {
            let method = self.native_function(move |js, receiver, args| {
                let child = js.pending_promise()?;
                let arg = |index: usize| args.get(index).cloned().unwrap_or(Value::Undefined);
                js.subscribe(
                    &receiver,
                    Reaction {
                        child: child.clone(),
                        fulfilled: if catch { Value::Undefined } else { arg(0) },
                        rejected: arg(if catch { 0 } else { 1 }),
                    },
                )?;
                Ok(child)
            })?;
            self.define_data(handle, name, method, false)?;
        }
        Ok(Value::Object(handle))
    }

    fn subscribe(&mut self, promise: &Value, reaction: Reaction) -> JsResult<()> {
        let state = self.promise_state(promise)?;
        if let Some(outcome) = state.outcome.clone() {
            self.jobs.push_back(Job(reaction, outcome));
        } else {
            state.reactions.push(reaction);
        }
        Ok(())
    }

    pub fn settle_promise(&mut self, promise: &Value, outcome: Outcome) -> JsResult<()> {
        let (Ok(value) | Err(value)) = &outcome;
        self.validate(value)?;
        let state = self.promise_state(promise)?;
        if state.outcome.is_some() {
            return Ok(());
        }
        state.outcome = Some(outcome.clone());
        let reactions = std::mem::take(&mut state.reactions);
        self.jobs.extend(
            reactions
                .into_iter()
                .map(|reaction| Job(reaction, outcome.clone())),
        );
        Ok(())
    }

    fn run_job(&mut self, Job(reaction, outcome): Job) -> JsResult<()> {
        let (handler, argument) = match &outcome {
            Ok(value) => (reaction.fulfilled, value),
            Err(value) => (reaction.rejected, value),
        };
        let child = reaction.child;
        if !self.is_callable(&handler) {
            return self.settle_promise(&child, outcome);
        }
        let result = match self.call(handler, Value::Undefined, std::slice::from_ref(argument)) {
            Ok(value) if value == child => Err(Value::string("Promise cycle")),
            Ok(value) if self.is_promise(&value) => {
                return self.subscribe(
                    &value,
                    Reaction {
                        child,
                        fulfilled: Value::Undefined,
                        rejected: Value::Undefined,
                    },
                )
            }
            Ok(value) => Ok(value),
            Err(error) if error.kind == ErrorKind::Limit => return Err(error),
            Err(error) => Err(error
                .thrown
                .unwrap_or_else(|| Value::string(&error.message))),
        };
        self.settle_promise(&child, result)
    }

    pub(super) fn checkpoint<T>(&mut self, result: JsResult<T>) -> JsResult<T> {
        if self.running != 1 {
            return result;
        }
        while !self.jobs.is_empty() {
            let next = self.charge().and_then(|_| {
                let job = self.jobs.pop_front().unwrap();
                self.frames.push(Frame::default());
                job.trace(|value| self.keep_ref(value));
                let done = self.run_job(job);
                self.frames.pop();
                done
            });
            if let Err(error) = next {
                self.jobs.clear();
                return Err(error);
            }
        }
        result
    }
}
