use std::cell::Cell;

use sunlight_js::{IndexedProperties, PropertyDescriptor};

use super::*;

const MAX_RETAINED_COLLECTION_BYTES: usize = 512 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Interface {
    NodeList,
    HtmlCollection,
}

enum Members {
    Snapshot(Vec<NodeId>),
    ChildNodes(NodeId),
    Children(NodeId),
    Tag(NodeId, String),
    Classes(NodeId, String),
}

impl Members {
    fn retained_bytes(&self) -> usize {
        match self {
            Self::Snapshot(nodes) => nodes.capacity() * std::mem::size_of::<NodeId>(),
            Self::Tag(_, name) | Self::Classes(_, name) => name.capacity(),
            _ => 0,
        }
    }
}

struct Collection {
    host: Rc<RefCell<DomHost>>,
    members: Members,
    retained: Rc<Cell<usize>>,
}

impl Drop for Collection {
    fn drop(&mut self) {
        self.retained
            .set(self.retained.get() - self.members.retained_bytes());
    }
}

impl Collection {
    fn interface(&self) -> Interface {
        match self.members {
            Members::Snapshot(_) | Members::ChildNodes(_) => Interface::NodeList,
            _ => Interface::HtmlCollection,
        }
    }

    fn visit(&self, mut visit: impl FnMut(&Document, NodeId) -> bool) -> JsResult<()> {
        let mut host = self.host.borrow_mut();
        match &self.members {
            Members::Snapshot(nodes) => {
                for &node in nodes {
                    if !visit(&host.dom, node) {
                        break;
                    }
                }
            }
            Members::ChildNodes(root) | Members::Children(root) => {
                let elements_only = matches!(self.members, Members::Children(_));
                let count = host.dom.children(*root).len();
                host.charge_work(count)?;
                for &node in host.dom.children(*root) {
                    if (!elements_only || host.dom.get(node).is_some_and(Node::is_element))
                        && !visit(&host.dom, node)
                    {
                        break;
                    }
                }
            }
            Members::Tag(root, _) | Members::Classes(root, _) => {
                host.charge()?;
                let mut stack: Vec<_> = host.dom.children(*root).iter().rev().copied().collect();
                while let Some(node) = stack.pop() {
                    let matched = match &self.members {
                        Members::Tag(_, tag) => host
                            .dom
                            .tag_name(node)
                            .is_some_and(|name| tag == "*" || name.eq_ignore_ascii_case(tag)),
                        Members::Classes(_, filter) => {
                            if let Some(classes) = host.dom.get_attribute(node, "class") {
                                let work = classes.len().max(1).saturating_mul(filter.len());
                                host.charge_work(work)?;
                                let classes = host.dom.get_attribute(node, "class").unwrap();
                                !filter.is_empty()
                                    && html_tokens(filter).all(|token| {
                                        html_tokens(classes).any(|class| class == token)
                                    })
                            } else {
                                false
                            }
                        }
                        _ => unreachable!(),
                    };
                    if matched && !visit(&host.dom, node) {
                        break;
                    }
                    stack.extend(host.dom.children(node).iter().rev().copied());
                }
            }
        }
        Ok(())
    }

    fn at(&self, index: usize) -> JsResult<Option<NodeId>> {
        match &self.members {
            Members::Snapshot(nodes) => return Ok(nodes.get(index).copied()),
            Members::ChildNodes(root) => {
                return Ok(self.host.borrow().dom.children(*root).get(index).copied());
            }
            _ => {}
        }
        let mut cursor = 0;
        let mut result = None;
        self.visit(|_, node| {
            if cursor == index {
                result = Some(node);
                return false;
            }
            cursor += 1;
            true
        })?;
        Ok(result)
    }

    fn len(&self) -> JsResult<usize> {
        match &self.members {
            Members::Snapshot(nodes) => return Ok(nodes.len()),
            Members::ChildNodes(root) => return Ok(self.host.borrow().dom.children(*root).len()),
            _ => {}
        }
        let mut length = 0;
        self.visit(|_, _| {
            length += 1;
            true
        })?;
        Ok(length)
    }
}

fn html_tokens(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(['\t', '\n', '\x0c', '\r', ' '])
        .filter(|token| !token.is_empty())
}

impl IndexedProperties for Collection {
    fn indexed_len(&self) -> JsResult<usize> {
        Collection::len(self)
    }

    fn contains(&self, index: u32) -> JsResult<bool> {
        Ok(self.at(index as usize)?.is_some())
    }

    fn get(&self, js: &mut Context, index: u32) -> JsResult<Option<Value>> {
        self.at(index as usize)?
            .map(|node| wrapper(js, &self.host, node))
            .transpose()
    }
}

#[derive(Default)]
pub(super) struct Collections {
    node_list: Option<Handle>,
    html_collection: Option<Handle>,
    child_lists: BTreeMap<(NodeId, bool), HostRoot>,
    retained: Rc<Cell<usize>>,
}
impl Collections {
    #[cfg(any(test, feature = "engine-diagnostics"))]
    pub(super) fn retained_bytes(&self) -> usize {
        self.retained.get()
    }

    #[cfg(feature = "engine-diagnostics")]
    pub(super) fn child_collection_count(&self) -> usize {
        self.child_lists.len()
    }
}

fn create(js: &mut Context, host: &Rc<RefCell<DomHost>>, members: Members) -> JsResult<Value> {
    let (retained, node_list, html_collection) = {
        let host = host.borrow();
        let state = &host.collections;
        (
            state.retained.clone(),
            state.node_list.unwrap(),
            state.html_collection.unwrap(),
        )
    };
    let total = retained.get() + members.retained_bytes();
    if total > MAX_RETAINED_COLLECTION_BYTES {
        return Err(limit("retained DOM collection data limit"));
    }
    retained.set(total);
    let list = Rc::new(Collection {
        host: host.clone(),
        members,
        retained,
    });
    let proto = match list.interface() {
        Interface::NodeList => node_list,
        Interface::HtmlCollection => html_collection,
    };
    Ok(Value::Object(js.create_indexed_object(proto, list)?))
}

pub(super) fn snapshot(
    js: &mut Context,
    host: &Rc<RefCell<DomHost>>,
    nodes: Vec<NodeId>,
) -> JsResult<Value> {
    create(js, host, Members::Snapshot(nodes))
}

pub(super) fn children(
    js: &mut Context,
    host: &Rc<RefCell<DomHost>>,
    node: NodeId,
    elements_only: bool,
) -> JsResult<Value> {
    let key = (node, elements_only);
    if let Some(root) = host.borrow().collections.child_lists.get(&key) {
        return Ok(root.value());
    }
    let members = if elements_only {
        Members::Children(node)
    } else {
        Members::ChildNodes(node)
    };
    let value = create(js, host, members)?;
    host.borrow_mut()
        .collections
        .child_lists
        .insert(key, js.register_root(value.clone())?);
    Ok(value)
}

fn receiver(js: &Context, value: &Value, interface: Interface) -> JsResult<Rc<Collection>> {
    let list = js.indexed_data::<Collection>(value)?;
    if list.interface() != interface {
        return Err(type_error("wrong collection interface"));
    }
    Ok(list)
}

pub(super) fn install(
    js: &mut Context,
    host: &Rc<RefCell<DomHost>>,
    element: Handle,
    document: Handle,
) -> JsResult<()> {
    for (name, interface) in [
        ("NodeList", Interface::NodeList),
        ("HTMLCollection", Interface::HtmlCollection),
    ] {
        let proto = js.create_object(Some(js.object_prototype()))?;
        let Value::Object(constructor) = js.native_function(|_, _, _| {
            Err(type_error(
                "DOM collection interfaces are not constructible",
            ))
        })?
        else {
            unreachable!()
        };
        js.define_property(
            constructor,
            "prototype",
            PropertyDescriptor {
                value: Some(Value::Object(proto)),
                ..PropertyDescriptor::default()
            },
        )?;
        method(js, proto, "constructor", Value::Object(constructor))?;
        js.set_global(name, Value::Object(constructor))?;
        let length = js.native_function(move |js, value, _| {
            Ok(Value::Number(receiver(js, &value, interface)?.len()? as f64))
        })?;
        js.define_property(
            proto,
            "length",
            PropertyDescriptor {
                get: Some(length),
                enumerable: Some(true),
                configurable: Some(true),
                ..PropertyDescriptor::default()
            },
        )?;
        let item = js.native_function(move |js, value, args| {
            let list = receiver(js, &value, interface)?;
            let index = args
                .first()
                .ok_or_else(|| type_error("item requires an index"))?;
            let number = js.to_number(index.clone())?;
            let index = number.trunc().rem_euclid(4294967296.0) as u32;
            Ok(list.get(js, index)?.unwrap_or(Value::Null))
        })?;
        method(js, proto, "item", item)?;
        match interface {
            Interface::NodeList => {
                host.borrow_mut().collections.node_list = Some(proto);
                let for_each = js.eval("Array.prototype.forEach", "<NodeList>")?;
                let builtin = js.native_function_with_roots(
                    vec![for_each.clone()],
                    move |js, value, args| {
                        receiver(js, &value, Interface::NodeList)?;
                        js.call(for_each.clone(), value, args)
                    },
                )?;
                method(js, proto, "forEach", builtin)?;
                for name in ["keys", "values", "entries"] {
                    let iterator =
                        js.native_function(move |js, value, _| iterator(js, value, name))?;
                    method(js, proto, name, iterator)?;
                }
            }
            Interface::HtmlCollection => {
                host.borrow_mut().collections.html_collection = Some(proto);
                let named_item = js.native_function(|js, value, args| {
                    let list = receiver(js, &value, Interface::HtmlCollection)?;
                    let name = string_argument(args.first(), &mut list.host.borrow_mut())?;
                    if name.is_empty() {
                        return Ok(Value::Null);
                    }
                    let mut found = None;
                    list.visit(|dom, node| {
                        if dom.get_attribute(node, "id") == Some(name.as_str())
                            || dom.get_attribute(node, "name") == Some(name.as_str())
                        {
                            found = Some(node);
                        }
                        found.is_none()
                    })?;
                    found.map_or(Ok(Value::Null), |node| wrapper(js, &list.host, node))
                })?;
                method(js, proto, "namedItem", named_item)?;
            }
        }
    }
    for target in [element, document] {
        for (name, elements_only) in [("childNodes", false), ("children", true)] {
            let host = host.clone();
            let get = js.native_function(move |js, value, _| {
                let node = host.borrow().receiver(&value)?;
                children(js, &host, node, elements_only)
            })?;
            js.define_accessor(target, name, Some(get), None)?;
        }
        for (name, by_class) in [
            ("getElementsByTagName", false),
            ("getElementsByClassName", true),
        ] {
            let host = host.clone();
            let lookup = js.native_function(move |js, value, args| {
                let (node, name) = {
                    let mut host = host.borrow_mut();
                    (
                        host.receiver(&value)?,
                        string_argument(args.first(), &mut host)?,
                    )
                };
                let members = if by_class {
                    Members::Classes(node, html_tokens(&name).collect::<Vec<_>>().join(" "))
                } else {
                    Members::Tag(node, name)
                };
                create(js, &host, members)
            })?;
            js.define_data(target, name, lookup, false)?;
        }
    }
    Ok(())
}

fn method(js: &mut Context, proto: Handle, name: &str, value: Value) -> JsResult<()> {
    js.define_property(
        proto,
        name,
        PropertyDescriptor {
            value: Some(value),
            writable: Some(true),
            enumerable: Some(name != "constructor" && name != "next"),
            configurable: Some(true),
            ..PropertyDescriptor::default()
        },
    )
}

fn iterator(js: &mut Context, value: Value, kind: &'static str) -> JsResult<Value> {
    let list = receiver(js, &value, Interface::NodeList)?;
    let iterator = js.create_object(Some(js.object_prototype()))?;
    let cursor = Cell::new(Some(0u32));
    let next =
        js.native_function_with_roots(vec![Value::Object(iterator)], move |js, receiver, _| {
            if receiver != Value::Object(iterator) {
                return Err(type_error("invalid NodeList iterator receiver"));
            }
            let index = cursor.get();
            let node = match index {
                Some(index) => list.get(js, index)?,
                None => None,
            };
            let done = node.is_none();
            let value = match (index, node, kind) {
                (Some(index), Some(_), "keys") => Value::Number(index as f64),
                (Some(index), Some(node), "entries") => {
                    let pair = js.create_array()?;
                    js.set_property(Value::Object(pair), "0", Value::Number(index as f64))?;
                    js.set_property(Value::Object(pair), "1", node)?;
                    Value::Object(pair)
                }
                (_, Some(node), _) => node,
                _ => Value::Undefined,
            };
            cursor.set(if done {
                None
            } else {
                index.and_then(|index| index.checked_add(1))
            });
            let result = js.create_object(Some(js.object_prototype()))?;
            js.set_property(Value::Object(result), "value", value)?;
            js.set_property(Value::Object(result), "done", Value::Boolean(done))?;
            Ok(Value::Object(result))
        })?;
    method(js, iterator, "next", next)?;
    Ok(Value::Object(iterator))
}
