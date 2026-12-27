use super::*;
use std::any::Any;

/// Read-only indexed own properties backed by host data. Providers must not
/// retain unrooted JS handles or invoke script while looking up an index.
pub trait IndexedProperties: Any {
    fn indexed_len(&self) -> JsResult<usize>;
    fn contains(&self, index: u32) -> JsResult<bool>;
    fn get(&self, js: &mut Context, index: u32) -> JsResult<Option<Value>>;
}

impl Context {
    /// Validate a listener/task callback without invoking user code.
    pub fn is_callable(&self, value: &Value) -> bool {
        self.callable(value).is_ok()
    }

    /// Run one bounded host turn. Nested evaluations share this turn's fuel.
    /// The closure must not retain unrooted JavaScript values across calls.
    pub fn host_turn<T>(&mut self, turn: impl FnOnce(&mut Context) -> JsResult<T>) -> JsResult<T> {
        self.check()?;
        if self.running >= self.limits.call_depth {
            return Err(Error::new(ErrorKind::Limit, "host turn reentry limit"));
        }
        if self.running == 0 {
            self.fuel = self.limits.fuel;
        }
        self.running += 1;
        self.frames.push(Frame::default());
        let result = turn(self);
        let result = self.checkpoint(result);
        self.frames.pop();
        self.running -= 1;
        result
    }

    pub fn create_object(&mut self, prototype: Option<Handle>) -> JsResult<Handle> {
        self.alloc(ObjectKind::Ordinary, prototype)
    }
    pub fn create_indexed_object(
        &mut self,
        prototype: Handle,
        properties: Rc<dyn IndexedProperties>,
    ) -> JsResult<Handle> {
        self.alloc(ObjectKind::Indexed(properties), Some(prototype))
    }
    pub fn indexed_data<T: IndexedProperties>(&self, value: &Value) -> JsResult<Rc<T>> {
        if let Value::Object(handle) = value {
            if let ObjectKind::Indexed(provider) = &self.object(*handle)?.kind {
                let data: Rc<dyn Any> = provider.clone();
                if let Ok(data) = data.downcast::<T>() {
                    return Ok(data);
                }
            }
        }
        Err(Error::new(
            ErrorKind::Type,
            "invalid indexed object receiver",
        ))
    }
    pub fn to_number(&mut self, value: Value) -> JsResult<f64> {
        self.number(value)
    }
    pub fn create_array(&mut self) -> JsResult<Handle> {
        self.alloc(ObjectKind::Array(0), Some(self.array_proto))
    }
    /// Installs a non-configurable, enumerable host data property.
    pub fn define_data(
        &mut self,
        h: Handle,
        name: &str,
        value: Value,
        writable: bool,
    ) -> JsResult<()> {
        self.define_property(
            h,
            name,
            PropertyDescriptor {
                value: Some(value),
                writable: Some(writable),
                enumerable: Some(true),
                configurable: Some(false),
                ..PropertyDescriptor::default()
            },
        )
    }
    /// Native callbacks are created with `native_function` and receive the receiver.
    pub fn define_accessor(
        &mut self,
        h: Handle,
        name: &str,
        get: Option<Value>,
        set: Option<Value>,
    ) -> JsResult<()> {
        self.define_property(
            h,
            name,
            PropertyDescriptor {
                get: Some(get.unwrap_or(Value::Undefined)),
                set: Some(set.unwrap_or(Value::Undefined)),
                enumerable: Some(true),
                configurable: Some(false),
                ..PropertyDescriptor::default()
            },
        )
    }
    pub fn define_property(
        &mut self,
        h: Handle,
        name: &str,
        descriptor: PropertyDescriptor,
    ) -> JsResult<()> {
        self.frames.push(Frame::default());
        self.keep(Value::Object(h));
        for v in descriptor
            .value
            .iter()
            .chain(descriptor.get.iter())
            .chain(descriptor.set.iter())
        {
            self.keep_ref(v);
        }
        let result = self.define_descriptor(h, name.encode_utf16().collect(), descriptor);
        self.frames.pop();
        result
    }
    pub fn set_global(&mut self, name: &str, value: Value) -> JsResult<()> {
        self.check()?;
        self.validate(&value)?;
        if self.envs[0].bindings.contains_key(name) || self.global_vars.contains(name) {
            return Err(Error::new(ErrorKind::Type, "global binding already exists"));
        }
        self.capacity()?;
        self.entries += 1;
        self.envs[0].bindings.insert(
            name.into(),
            Binding {
                value: Some(value),
                constant: true,
            },
        );
        self.capacity()?;
        self.entries += 1;
        self.objects[self.global.1].insert_property(
            name.encode_utf16().collect(),
            Property::GlobalBinding(name.into()),
        );
        Ok(())
    }
    pub fn native_function<F>(&mut self, f: F) -> JsResult<Value>
    where
        F: Fn(&mut Context, Value, &[Value]) -> JsResult<Value> + 'static,
    {
        Ok(Value::Object(self.alloc(
            ObjectKind::Native(Rc::new(f), Vec::new(), false),
            Some(self.function_proto),
        )?))
    }
    /// Declare every JS value captured by an opaque Rust callback. These edges
    /// are traced only while the native function is reachable.
    pub fn native_function_with_roots<F>(&mut self, captures: Vec<Value>, f: F) -> JsResult<Value>
    where
        F: Fn(&mut Context, Value, &[Value]) -> JsResult<Value> + 'static,
    {
        for value in &captures {
            self.validate(value)?;
        }
        Ok(Value::Object(self.alloc(
            ObjectKind::Native(Rc::new(f), captures, false),
            Some(self.function_proto),
        )?))
    }
    pub fn register_native<F>(&mut self, name: &str, f: F) -> JsResult<()>
    where
        F: Fn(&mut Context, Value, &[Value]) -> JsResult<Value> + 'static,
    {
        let v = self.native_function(f)?;
        self.set_global(name, v)
    }
}
