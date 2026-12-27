use golden_fish::{Document, Node, NodeId};
use rappid_rabbit::{
    css::{self, MatchedDeclaration, Property, PropertyValue, Stylesheet},
    layout::{Edges, Rect},
    render::{DocumentRenderState, LayoutGeometry},
};
use serde_json::{json, Value};
use sunlight_ui::widgets::RenderObjectKind;

use crate::model::{Assertion, Axis, BoxKind, Check, Outcome, Problem, Relation, Resource, View};

pub fn walk(
    document: &Document,
    roots: impl IntoIterator<Item = NodeId>,
) -> impl Iterator<Item = NodeId> + '_ {
    let mut stack: Vec<_> = roots.into_iter().collect();
    stack.reverse();
    std::iter::from_fn(move || {
        let node = stack.pop()?;
        stack.extend(document.children(node).iter().rev().copied());
        Some(node)
    })
}

pub fn select(document: &Document, text: &str) -> Result<Vec<NodeId>, Problem> {
    let selector = css::parse_selector(text).ok_or_else(|| {
        Problem::unsupported(format!("invalid or unsupported CSS selector {text:?}"))
    })?;
    Ok(walk(document, [document.root()])
        .filter(|&node| {
            document.get(node).is_some_and(Node::is_element)
                && css::selector_matches(document, node, &selector)
        })
        .collect())
}

pub fn select_one(document: &Document, selector: &str) -> Result<NodeId, Problem> {
    let nodes = select(document, selector)?;
    match nodes.as_slice() {
        [node] => Ok(*node),
        _ => Err(Problem::fail(format!(
            "selector {selector:?} needs exactly one element; matched {}",
            nodes.len()
        ))),
    }
}

pub fn output(
    state: &DocumentRenderState,
    view: &View,
    selector: Option<&str>,
    authored_sheets: &std::collections::BTreeMap<String, String>,
) -> Result<Value, Problem> {
    let selected = selector
        .map(|selector| select(&state.dom, selector))
        .transpose()?;
    if selected.as_ref().is_some_and(Vec::is_empty) {
        return Err(Problem::fail("inspection selector matched no elements"));
    }
    let dom = &state.dom;
    let ids: Vec<_> = selected.clone().unwrap_or_else(|| vec![dom.root()]);
    Ok(match view {
        View::All => json!({
            "dom": output(state, &View::Dom, selector, authored_sheets)?,
            "style": output(state, &View::Style, selector, authored_sheets)?,
            "layout": output(state, &View::Layout, selector, authored_sheets)?,
        }),
        View::Inspect => json!({
            "root": dom.root(), "title": dom.find_first_element("title")
                .and_then(|id| dom.element_text_content(id)),
            "dom_revision": state.dom_revision, "scene_generation": state.scene_generation,
            "render_diagnostics": state.diagnostics.summary(),
            "selectors": "Rabbit CSS single-selector grammar"
        }),
        View::Dom => {
            let mut seen = std::collections::BTreeSet::new();
            let nodes = walk(dom, ids.iter().copied())
                .filter(|node| seen.insert(*node))
                .map(|node| dom_node(dom, node))
                .collect::<Vec<_>>();
            json!({"root": dom.root(), "selected_roots": ids, "revision": state.dom_revision, "nodes": nodes})
        }
        View::Style => {
            let nodes: Vec<_> = selected.unwrap_or_else(|| walk(dom, [dom.root()]).collect());
            let elements = nodes.into_iter().filter_map(|id| {
                let style = state.styles.style_for(id)?;
                let mut computed = Vec::new();
                let mut unresolved = Vec::new();
                for property in &style.properties {
                    let entry = json!({
                        "property": property.property.name(), "value": property.value.display(),
                        "winner": property.matched.as_ref().map(matched),
                    });
                    if is_raw(&property.value) {
                        unresolved.push(entry);
                    } else {
                        computed.push(entry);
                    }
                }
                Some(json!({
                    "node": id, "tag": dom.tag_name(id), "authored_inline": dom.get_attribute(id, "style"),
                    "computed": computed, "retained_raw": unresolved,
                    "matched_parsed_declarations": style.matched_declarations.iter().map(matched).collect::<Vec<_>>(),
                    "custom_properties": style.custom_properties.iter().map(|(name, value, winner)| {
                        json!({"name": name, "retained_tokens": value.display(), "winner": winner.as_ref().map(matched)})
                    }).collect::<Vec<_>>(),
                }))
            }).collect::<Vec<_>>();
            let embedded = walk(dom, [dom.root()])
                .filter(|&id| dom.tag_name(id) == Some("style"))
                .map(|id| json!({"node": id, "text": dom.element_text_content(id)}))
                .collect::<Vec<_>>();
            json!({
                "elements": elements,
                "authored_stylesheets": {"embedded": embedded, "external": authored_sheets},
                "parsed_stylesheets": state.styles.diagnostic_stylesheets().iter().map(sheet_json).collect::<Vec<_>>(),
                "coverage_notes": style_notes(),
            })
        }
        View::Layout => {
            let filter = |id| selected.as_ref().is_none_or(|nodes| nodes.contains(&id));
            let scene = &state.current_scene;
            let boxes = state
                .layout_geometry
                .iter()
                .filter(|b| filter(b.node_id))
                .map(geometry_json)
                .collect::<Vec<_>>();
            let objects = scene.objects.iter().filter(|o| filter(o.owner_node_id.0 as usize))
                .map(|object| {
                    let bounds = |r: sunlight_ui::Rect| json!({
                        "x": r.x, "y": r.y, "width": r.w, "height": r.h
                    });
                    json!({
                        "id": object.id.0.to_string(), "node": object.owner_node_id.0,
                        "kind": scene_kind(&object.kind), "bounds": bounds(object.bounds),
                        "clip_bounds": object.clip_bounds.map(bounds),
                        "paint_order": {
                            "context": object.paint_order.stacking_context, "z_index": object.paint_order.z_index,
                            "phase": object.paint_order.phase, "document_order": object.paint_order.document_order
                        }
                    })
                }).collect::<Vec<_>>();
            json!({
                "coordinates": "document-relative CSS px, top-left origin, x right and y down",
                "content_size": {"width": scene.content_size.w, "height": scene.content_size.h},
                "max_scroll_y": scene.max_scroll_y(state.viewport.h),
                "boxes": boxes, "scene_objects": objects,
            })
        }
        View::Render => Value::Null,
    })
}

fn dom_node(document: &Document, node: NodeId) -> Value {
    let kind = match document.get(node) {
        Some(Node::Document { .. }) => "document",
        Some(Node::Element { .. }) => "element",
        Some(Node::Text { .. }) => "text",
        Some(Node::Comment { .. }) => "comment",
        None => unreachable!("DOM traversal yielded a missing node"),
    };
    json!({
        "id": node, "type": kind, "parent": document.parent(node),
        "children": document.children(node), "tag": document.tag_name(node),
        "attributes": document.attributes(node).map(|attributes| {
            attributes.iter().map(|a| json!({"name": a.name(), "value": a.value()})).collect::<Vec<_>>()
        }),
        "text": document.get(node).and_then(|n| n.text_content().or_else(|| n.comment_content())),
    })
}

fn style_notes() -> Value {
    json!({
        "grid_track_layout": "unsupported",
        "web_fonts": "unsupported",
        "resolved_values": "Rabbit cascade values; relative dimensions can remain relative until layout",
        "raw_values": "retained grammar tokens; use layout or paint assertions for actual behavior",
        "parsed_declarations": "shorthands may already be expanded and external URLs rebased",
        "unsupported_properties": "unknown property names are discarded by the parser and yield UNSUPPORTED in style assertions",
    })
}

fn sheet_json(sheet: &Stylesheet) -> Value {
    json!({
        "source": sheet.source.label(),
        "rules": sheet.rules.iter().map(|rule| json!({
            "selectors": rule.selectors.iter().map(|selector| &selector.text).collect::<Vec<_>>(),
            "media": rule.media,
            "location": rule.location.map(|p| [p.line, p.column]),
            "declarations": rule.declarations.iter().map(|d| json!({
                "property": d.property.name(), "tokens": d.raw_value, "parsed_value": d.value.display(),
                "retained_raw": is_raw(&d.value), "important": d.important,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn matched(declaration: &MatchedDeclaration) -> Value {
    json!({
        "property": declaration.property.name(), "parsed_value": declaration.value.display(),
        "retained_raw": is_raw(&declaration.value), "selector": declaration.selector,
        "original_selector": declaration.original_selector, "source": declaration.source,
        "specificity": [
            declaration.specificity.ids, declaration.specificity.classes, declaration.specificity.tags
        ],
        "inherited": declaration.inherited, "important": declaration.important,
        "source_order": declaration.source_order, "location": declaration.location.map(|p| [p.line, p.column])
    })
}

fn is_raw(value: &PropertyValue) -> bool {
    matches!(
        value,
        PropertyValue::Raw(_) | PropertyValue::BackgroundShorthand(_)
    )
}

fn rect_json(rect: Rect) -> Value {
    json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height})
}

fn edges_json(edges: Edges<f32>) -> Value {
    json!({"top": edges.top, "right": edges.right, "bottom": edges.bottom, "left": edges.left})
}

fn geometry_json(geometry: &LayoutGeometry) -> Value {
    let detail = &geometry.detail;
    json!({
        "id": detail.id.0, "node": geometry.node_id, "parent": detail.parent.map(|id| id.0),
        "children": detail.children.iter().map(|id| id.0).collect::<Vec<_>>(),
        "kind": detail.kind, "layout_display": format!("{:?}", detail.display),
        "content": rect_json(geometry.content_box), "padding": rect_json(geometry.padding_box),
        "border": rect_json(geometry.border_box), "margin": rect_json(geometry.margin_box),
        "used_margin": edges_json(detail.used_margin), "used_padding": edges_json(detail.used_padding),
        "text_fragments": detail.fragments.iter().map(|(text, bounds)| {
            json!({"text": text, "bounds": rect_json(*bounds)})
        }).collect::<Vec<_>>()
    })
}

pub fn scene_kind(kind: &RenderObjectKind) -> &'static str {
    match kind {
        RenderObjectKind::Box => "box",
        RenderObjectKind::Text { .. } => "text",
        RenderObjectKind::Rectangle { .. } => "rectangle",
        RenderObjectKind::RoundedRectangle { .. } => "rounded_rectangle",
        RenderObjectKind::Gradient { .. } => "gradient",
        RenderObjectKind::Border { .. } => "border",
        RenderObjectKind::BorderSides { .. } => "border_sides",
        RenderObjectKind::BoxShadow { .. } => "box_shadow",
        RenderObjectKind::Line { .. } => "line",
        RenderObjectKind::Link { .. } => "link",
        RenderObjectKind::Image { .. } => "image",
        RenderObjectKind::ImagePlaceholder { .. } => "image_placeholder",
        RenderObjectKind::Control { .. } => "control",
    }
}

fn geometry<'a>(
    state: &'a DocumentRenderState,
    selector: &str,
) -> Result<&'a LayoutGeometry, Problem> {
    let id = select_one(&state.dom, selector)?;
    let mut boxes = state.layout_geometry.iter().filter(|b| b.node_id == id);
    let Some(geometry) = boxes.next() else {
        return Err(Problem::fail(format!(
            "element {selector:?} has no layout box"
        )));
    };
    if boxes.next().is_some() {
        return Err(Problem::unsupported(format!(
            "element {selector:?} has multiple layout boxes"
        )));
    }
    Ok(geometry)
}

fn border(state: &DocumentRenderState, selector: &str) -> Result<Rect, Problem> {
    Ok(geometry(state, selector)?.border_box)
}

pub fn assertion_request(assertion: &Assertion) -> Value {
    serde_json::to_value(assertion).expect("serializable assertion")
}

pub fn assertion_expected(assertion: &Assertion) -> Value {
    match assertion {
        Assertion::Parent { parent, .. } => json!(parent),
        Assertion::Contains { .. } | Assertion::Position { .. } => json!(true),
        _ => assertion_request(assertion)["expected"].clone(),
    }
}

pub fn assertion(
    state: &DocumentRenderState,
    assertion: &Assertion,
    resources: &[Resource],
    reviewed: &mut Vec<usize>,
) -> Check {
    let request = assertion_request(assertion);
    let expected = assertion_expected(assertion);
    let (outcome, observed, detail) = match observe(state, assertion, resources, reviewed) {
        Ok((observed, passed)) => {
            let outcome = if passed { Outcome::Pass } else { Outcome::Fail };
            (outcome, observed, None)
        }
        Err(Problem(outcome, detail)) => (outcome, Value::Null, Some(detail)),
    };
    Check {
        phase: "assertion",
        request,
        expected,
        observed,
        outcome,
        detail,
    }
}

fn observe(
    state: &DocumentRenderState,
    assertion: &Assertion,
    resources: &[Resource],
    reviewed: &mut Vec<usize>,
) -> Result<(Value, bool), Problem> {
    let dom = &state.dom;
    let actual = match assertion {
        Assertion::Exists { selector, .. } => json!(!select(dom, selector)?.is_empty()),
        Assertion::Count { selector, .. } => json!(select(dom, selector)?.len()),
        Assertion::Attribute { selector, name, .. } => {
            json!(dom.get_attribute(select_one(dom, selector)?, name))
        }
        Assertion::Text { selector, .. } => {
            json!(dom.element_text_content(select_one(dom, selector)?))
        }
        Assertion::Parent { selector, parent } => {
            let actual_parent = dom.parent(select_one(dom, selector)?);
            return Ok((
                json!({"parent_node": actual_parent}),
                actual_parent == Some(select_one(dom, parent)?),
            ));
        }
        Assertion::Children { selector, expected } => {
            let children: Vec<_> = dom
                .children(select_one(dom, selector)?)
                .iter()
                .copied()
                .filter(|&node| dom.get(node).is_some_and(Node::is_element))
                .collect();
            let expected: Vec<_> = expected
                .iter()
                .map(|text| select_one(dom, text))
                .collect::<Result<_, _>>()?;
            return Ok((
                json!({"element_child_nodes": children}),
                children == expected,
            ));
        }
        Assertion::SelectorValid { selector, .. } => json!(css::parse_selector(selector).is_some()),
        Assertion::Style {
            selector, property, ..
        } => {
            let property = Property::parse(property);
            if matches!(property, Property::Unknown(_) | Property::Custom(_)) {
                return Err(Problem::unsupported(format!(
                    "no computed property {}",
                    property.name()
                )));
            }
            let value = state
                .styles
                .style_for(select_one(dom, selector)?)
                .and_then(|style| style.value(&property))
                .ok_or_else(|| {
                    Problem::unsupported(format!("no resolved value for {}", property.name()))
                })?;
            if is_raw(value) {
                return Err(Problem::unsupported(format!(
                    "{} retains raw tokens {:?}",
                    property.name(),
                    value.display()
                )));
            }
            json!(value.display())
        }
        Assertion::Geometry {
            selector,
            rect,
            field,
            expected,
            tolerance,
        } => {
            if *tolerance < 0.0 || !tolerance.is_finite() || !expected.is_finite() {
                return Err(Problem::fail(
                    "geometry requires finite numbers and nonnegative tolerance",
                ));
            }
            let geometry = geometry(state, selector)?;
            let rect = match rect {
                BoxKind::Border => geometry.border_box,
                BoxKind::Content => geometry.content_box,
                BoxKind::Padding => geometry.padding_box,
                BoxKind::Margin => geometry.margin_box,
            };
            let actual = match field {
                Axis::X => rect.x,
                Axis::Y => rect.y,
                Axis::Width => rect.width,
                Axis::Height => rect.height,
            };
            return Ok((json!(actual), (actual - expected).abs() <= *tolerance));
        }
        Assertion::Contains { outer, inner } => {
            let a = border(state, outer)?;
            let b = border(state, inner)?;
            json!(a.x <= b.x && a.y <= b.y && a.right() >= b.right() && a.bottom() >= b.bottom())
        }
        Assertion::Position {
            selector,
            relative_to,
            relation,
        } => {
            let a = border(state, selector)?;
            let b = border(state, relative_to)?;
            json!(match relation {
                Relation::LeftOf => a.right() <= b.x,
                Relation::RightOf => a.x >= b.right(),
                Relation::Above => a.bottom() <= b.y,
                Relation::Below => a.y >= b.bottom(),
            })
        }
        Assertion::Resource { url, expected } => {
            let matches: Vec<_> = resources
                .iter()
                .enumerate()
                .filter(|(_, resource)| resource.url == *url)
                .collect();
            let passed = !matches.is_empty()
                && matches
                    .iter()
                    .all(|(_, resource)| resource.status == *expected);
            if passed {
                reviewed.extend(matches.iter().map(|(index, _)| *index));
            }
            let statuses: Vec<_> = matches
                .iter()
                .map(|(_, resource)| resource.status)
                .collect();
            return Ok((json!(statuses), passed));
        }
        Assertion::SceneCount { kind, .. } => {
            if ![
                "box",
                "text",
                "rectangle",
                "rounded_rectangle",
                "gradient",
                "border",
                "border_sides",
                "box_shadow",
                "line",
                "link",
                "image",
                "image_placeholder",
                "control",
            ]
            .contains(&kind.as_str())
            {
                return Err(Problem::unsupported(format!(
                    "unknown scene object kind {kind:?}"
                )));
            }
            json!(state
                .current_scene
                .objects
                .iter()
                .filter(|object| scene_kind(&object.kind) == kind)
                .count())
        }
    };
    let expected = assertion_expected(assertion);
    let passed = actual == expected;
    Ok((actual, passed))
}
