//! Small owned-tree operations used by controlled DOM hosts.

use alloc::{string::String, vec, vec::Vec};

use crate::{Document, Node, NodeId};

impl Document {
    /// Allocate a detached HTML element with a stable node ID.
    pub fn create_element(&mut self, name: &str) -> NodeId {
        self.alloc_node(Node::Element {
            tag_name: name.to_ascii_lowercase(),
            attributes: Default::default(),
            children: Default::default(),
        })
    }

    /// Allocate a detached text node with a stable node ID.
    pub fn create_text_node(&mut self, text: &str) -> NodeId {
        self.alloc_node(Node::Text {
            content: String::from(text),
        })
    }

    fn can_have_children(&self, node: NodeId) -> bool {
        matches!(
            self.get(node),
            Some(Node::Document { .. } | Node::Element { .. })
        )
    }

    fn would_create_cycle(&self, parent: NodeId, child: NodeId) -> bool {
        let mut current = Some(parent);
        while let Some(node) = current {
            if node == child {
                return true;
            }
            current = self.parent(node);
        }
        false
    }

    /// Insert or move a node before `reference`, or append when it is `None`.
    pub fn insert_before(
        &mut self,
        parent: NodeId,
        child: NodeId,
        reference: Option<NodeId>,
    ) -> Option<()> {
        if child == self.root()
            || !self.can_have_children(parent)
            || self.get(child).is_none()
            || self.would_create_cycle(parent, child)
        {
            return None;
        }
        if let Some(reference) = reference {
            if reference == child || !self.children(parent).contains(&reference) {
                return None;
            }
        }
        self.detach_node(child)?;
        let children = match self.get_mut(parent)? {
            Node::Document { children } | Node::Element { children, .. } => children,
            _ => return None,
        };
        let index = reference
            .and_then(|reference| children.iter().position(|id| *id == reference))
            .unwrap_or(children.len());
        children.insert(index, child);
        self.set_parent(child, parent);
        Some(())
    }

    /// Append any non-document node, moving it from its previous parent.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) -> Option<()> {
        self.insert_before(parent, child, None)
    }

    /// Remove a specific child while retaining its subtree and identity.
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> Option<()> {
        if !self.can_have_children(parent) || !self.children(parent).contains(&child) {
            return None;
        }
        let children = match self.get_mut(parent)? {
            Node::Document { children } | Node::Element { children, .. } => children,
            _ => return None,
        };
        children.retain(|id| *id != child);
        self.detach_root(child);
        Some(())
    }

    /// Replace one child with another, retaining the removed subtree.
    pub fn replace_child(
        &mut self,
        parent: NodeId,
        new_child: NodeId,
        old_child: NodeId,
    ) -> Option<()> {
        if !self.can_have_children(parent)
            || !self.children(parent).contains(&old_child)
            || new_child == self.root()
            || self.get(new_child).is_none()
            || self.would_create_cycle(parent, new_child)
        {
            return None;
        }
        let index = self
            .children(parent)
            .iter()
            .position(|id| *id == old_child)?;
        self.detach_node(new_child)?;
        let children = match self.get_mut(parent)? {
            Node::Document { children } | Node::Element { children, .. } => children,
            _ => return None,
        };
        children[index] = new_child;
        self.detach_root(old_child);
        self.set_parent(new_child, parent);
        Some(())
    }

    fn detach_node(&mut self, node: NodeId) -> Option<()> {
        if let Some(parent) = self.parent(node) {
            let children = match self.get_mut(parent)? {
                Node::Document { children } | Node::Element { children, .. } => children,
                _ => return None,
            };
            children.retain(|id| *id != node);
            self.detach_root(node);
        }
        Some(())
    }

    /// Clone a node into this document. Deep clones copy the subtree and never
    /// reuse the original node identities.
    pub fn clone_node(&mut self, node: NodeId, deep: bool) -> Option<NodeId> {
        let cloned = match self.get(node)?.clone() {
            Node::Document { .. } => return None,
            Node::Element {
                tag_name,
                attributes,
                children,
            } => {
                let id = self.alloc_node(Node::Element {
                    tag_name,
                    attributes,
                    children: Vec::new(),
                });
                if deep {
                    for child in children {
                        let cloned_child = self.clone_node(child, true)?;
                        self.set_parent(cloned_child, id);
                        self.append_child_unchecked(id, cloned_child);
                    }
                }
                id
            }
            Node::Text { content } => self.alloc_node(Node::Text { content }),
            Node::Comment { content } => self.alloc_node(Node::Comment { content }),
        };
        Some(cloned)
    }

    /// Append or move an element, rejecting cycles before making any changes.
    pub fn append_element(&mut self, parent: NodeId, child: NodeId) -> Option<()> {
        if !self.get(child).is_some_and(Node::is_element) {
            return None;
        }
        self.append_child(parent, child)
    }

    /// Remove an element from its parent while retaining the subtree.
    pub fn detach_element(&mut self, node: NodeId) -> Option<bool> {
        if !self.get(node).is_some_and(Node::is_element) {
            return None;
        }
        let Some(parent) = self.parent(node) else {
            return Some(false);
        };
        match self.get_mut(parent)? {
            Node::Document { children } | Node::Element { children, .. } => {
                children.retain(|&child| child != node);
            }
            _ => return None,
        }
        self.detach_root(node);
        Some(true)
    }

    /// Return all matching elements in document order within a scope.
    pub fn query_selector_all(
        &self,
        scope: NodeId,
        selector: &str,
    ) -> Result<Vec<NodeId>, &'static str> {
        if self.get(scope).is_none() || selector.trim().is_empty() {
            return Err("unsupported selector");
        }
        let selectors: Vec<&str> = selector.split(',').map(str::trim).collect();
        if selectors.iter().any(|s| s.is_empty()) {
            return Err("unsupported selector");
        }
        let mut out = Vec::new();
        let mut stack = vec![scope];
        while let Some(node) = stack.pop() {
            if self.get(node).is_some_and(Node::is_element)
                && selectors
                    .iter()
                    .any(|selector| self.matches_simple_selector(node, selector))
            {
                out.push(node);
            }
            stack.extend(self.children(node).iter().rev().copied());
        }
        Ok(out)
    }

    fn matches_simple_selector(&self, node: NodeId, selector: &str) -> bool {
        let mut rest = selector;
        let mut tag = None;
        if let Some(first) = rest.chars().next() {
            if first.is_ascii_alphabetic() || first == '*' {
                let end = rest.find(['#', '.']).unwrap_or(rest.len());
                tag = Some(&rest[..end]);
                rest = &rest[end..];
            }
        }
        if let Some(tag) = tag {
            if tag != "*"
                && !self
                    .tag_name(node)
                    .is_some_and(|value| value.eq_ignore_ascii_case(tag))
            {
                return false;
            }
        }
        while !rest.is_empty() {
            let prefix = &rest[..1];
            let end = rest[1..].find(['#', '.']).map_or(rest.len(), |i| i + 1);
            let value = &rest[1..end];
            if value.is_empty() || (prefix != "#" && prefix != ".") {
                return false;
            }
            let attr = self.get_attribute(node, if prefix == "#" { "id" } else { "class" });
            if prefix == "#" {
                if attr != Some(value) {
                    return false;
                }
            } else if !attr
                .is_some_and(|classes| classes.split_ascii_whitespace().any(|class| class == value))
            {
                return false;
            }
            rest = &rest[end..];
        }
        tag.is_some() || selector.starts_with('#') || selector.starts_with('.')
    }

    /// Case-insensitive HTML attribute lookup.
    pub fn get_attribute(&self, node: NodeId, name: &str) -> Option<&str> {
        self.attributes(node)?
            .iter()
            .find(|a| a.name().eq_ignore_ascii_case(name))
            .map(crate::Attribute::value)
    }

    /// Set or remove an attribute, collapsing duplicate HTML names.
    pub fn set_attribute(&mut self, node: NodeId, name: &str, value: Option<&str>) -> Option<bool> {
        let Node::Element { attributes, .. } = self.get_mut(node)? else {
            return None;
        };
        let old = attributes
            .iter()
            .find(|a| a.name().eq_ignore_ascii_case(name))
            .map(crate::Attribute::value);
        if old == value {
            return Some(false);
        }
        attributes.retain(|a| !a.name().eq_ignore_ascii_case(name));
        if let Some(value) = value {
            attributes.push(crate::Attribute::new(name.to_ascii_lowercase(), value));
        }
        Some(true)
    }

    /// Small selector grammar: #id, .class, or a single ASCII tag name.
    /// Unsupported syntax is rejected rather than interpreted as a partial match.
    ///
    /// # Errors
    /// Returns an error for syntax outside the single-selector grammar.
    pub fn query_selector(&self, selector: &str) -> Result<Option<NodeId>, &'static str> {
        let (prefix, name) = if selector.starts_with('#') || selector.starts_with('.') {
            (&selector[..1], &selector[1..])
        } else {
            ("", selector)
        };
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("unsupported selector");
        }
        let mut stack = vec![self.root()];
        while let Some(node) = stack.pop() {
            let matches = match prefix {
                "#" => self.get_attribute(node, "id") == Some(name),
                "." => self
                    .get_attribute(node, "class")
                    .is_some_and(|v| v.split_ascii_whitespace().any(|c| c == name)),
                _ => self
                    .tag_name(node)
                    .is_some_and(|tag| tag.eq_ignore_ascii_case(name)),
            };
            if matches {
                return Ok(Some(node));
            }
            stack.extend(self.children(node).iter().rev().copied());
        }
        Ok(None)
    }

    /// First connected element with an exact, case-sensitive ID, in tree order.
    pub fn get_element_by_id(&self, id: &str) -> Option<NodeId> {
        if id.is_empty() {
            return None;
        }
        let mut stack = vec![self.root()];
        while let Some(node) = stack.pop() {
            if self.attributes(node).is_some_and(|attrs| {
                attrs
                    .iter()
                    .any(|a| a.name().eq_ignore_ascii_case("id") && a.value() == id)
            }) {
                return Some(node);
            }
            stack.extend(self.children(node).iter().rev().copied());
        }
        None
    }

    /// Concatenated descendant text, excluding comments. Only accepts elements.
    pub fn element_text_content(&self, element: NodeId) -> Option<String> {
        if !self.get(element).is_some_and(Node::is_element) {
            return None;
        }
        let mut text = String::new();
        let mut stack = vec![element];
        while let Some(node) = stack.pop() {
            if let Some(Node::Text { content }) = self.get(node) {
                text.push_str(content);
            }
            stack.extend(self.children(node).iter().rev().copied());
        }
        Some(text)
    }

    /// Replace element children with plain text (never parsed as HTML).
    ///
    /// Returns `None` for a non-element and `Some(false)` for an unchanged leaf.
    /// Removed subtrees remain allocated with stable IDs, but their roots lose
    /// their parents. A sole text child is reused to bound repeated updates.
    pub fn set_element_text_content(&mut self, element: NodeId, text: &str) -> Option<bool> {
        if !self.get(element).is_some_and(Node::is_element) {
            return None;
        }
        let children = self.children(element);
        if children.is_empty() && text.is_empty() {
            return Some(false);
        }
        if children.len() == 1 && !text.is_empty() {
            let child = children[0];
            if let Some(Node::Text { content }) = self.get_mut(child) {
                if content == text {
                    return Some(false);
                }
                *content = String::from(text);
                return Some(true);
            }
        }
        let old = match self.get_mut(element)? {
            Node::Element { children, .. } => core::mem::take(children),
            _ => return None,
        };
        for child in old {
            self.detach_root(child);
        }
        if !text.is_empty() {
            let child = self.alloc_node(Node::Text {
                content: String::from(text),
            });
            self.set_parent(child, element);
            self.append_child_unchecked(element, child);
        }
        Some(true)
    }

    /// Replace a text node's contents while retaining its identity.
    pub fn set_text_node_content(&mut self, node: NodeId, text: &str) -> Option<bool> {
        let Node::Text { content } = self.get_mut(node)? else {
            return None;
        };
        if content == text {
            return Some(false);
        }
        content.clear();
        content.push_str(text);
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use crate::parse_html;

    #[test]
    fn replacement_detaches_subtrees_preserves_ids_and_excludes_comments() {
        let mut doc =
            parse_html("<div id='a'>Old<!--skip--><b id='b'>nested</b></div><p id='a'>second</p>")
                .unwrap();
        let a = doc.get_element_by_id("a").unwrap();
        let b = doc.get_element_by_id("b").unwrap();
        assert_eq!(doc.element_text_content(a).as_deref(), Some("Oldnested"));
        assert_eq!(doc.set_element_text_content(a, "<b>New</b>"), Some(true));
        assert_eq!(doc.parent(b), None);
        assert_eq!(doc.get_element_by_id("b"), None);
        assert_eq!(doc.element_text_content(b).as_deref(), Some("nested"));
        let child = doc.children(a)[0];
        assert_eq!(doc.parent(child), Some(a));
        assert_eq!(doc.text_content(child), Some("<b>New</b>"));
        let count = doc.node_count();
        assert_eq!(doc.set_element_text_content(a, "Again"), Some(true));
        assert_eq!(doc.node_count(), count);
        assert_eq!(doc.set_element_text_content(a, "Again"), Some(false));
        assert_eq!(doc.set_element_text_content(a, ""), Some(true));
        assert_eq!(doc.parent(child), None);
        assert!(doc.children(a).is_empty());
        assert_eq!(doc.set_element_text_content(doc.root(), "bad"), None);
        assert_eq!(doc.get_element_by_id("A"), None);
        assert_eq!(doc.get_element_by_id(""), None);
    }

    #[test]
    fn general_mutations_preserve_identity_and_sibling_order() {
        let mut doc =
            parse_html("<div id='parent'><span id='a'>A</span><span id='b'>B</span></div>")
                .unwrap();
        let parent = doc.get_element_by_id("parent").unwrap();
        let a = doc.get_element_by_id("a").unwrap();
        let b = doc.get_element_by_id("b").unwrap();
        let text = doc.create_text_node("!");
        doc.insert_before(parent, text, Some(b)).unwrap();
        assert_eq!(doc.children(parent), &[a, text, b]);
        doc.remove_child(parent, a).unwrap();
        assert_eq!(doc.parent(a), None);
        assert_eq!(doc.children(parent), &[text, b]);
        let clone = doc.clone_node(b, true).unwrap();
        assert_ne!(clone, b);
        doc.append_child(parent, clone).unwrap();
        assert_eq!(doc.children(parent), &[text, b, clone]);
        assert!(doc.insert_before(parent, parent, None).is_none());
    }

    #[test]
    fn scoped_queries_reflect_attribute_changes() {
        let mut doc = parse_html(
            "<section><div class='item' id='one'></div><span class='item'></span></section>",
        )
        .unwrap();
        let section = doc.find_first_element("section").unwrap();
        assert_eq!(doc.query_selector_all(section, ".item").unwrap().len(), 2);
        let one = doc.get_element_by_id("one").unwrap();
        doc.set_attribute(one, "class", Some("other")).unwrap();
        assert_eq!(doc.query_selector_all(section, ".item").unwrap().len(), 1);
        assert_eq!(
            doc.query_selector_all(section, "div#one").unwrap(),
            vec![one]
        );
    }
}

#[cfg(test)]
mod attribute_selector_tests {
    use crate::parse_html;
    #[test]
    fn selectors_are_generic_and_attributes_are_live() {
        let mut dom = parse_html(
            "<section id='first'><input id='field' class='one two'></section><input id='later'>",
        )
        .unwrap();
        let field = dom.get_element_by_id("field").unwrap();
        assert_eq!(dom.query_selector("input"), Ok(Some(field)));
        assert_eq!(dom.query_selector(".two"), Ok(Some(field)));
        assert_eq!(
            dom.query_selector("#later"),
            Ok(dom.get_element_by_id("later"))
        );
        assert_eq!(dom.set_attribute(field, "CLASS", Some("three")), Some(true));
        assert_eq!(dom.get_attribute(field, "class"), Some("three"));
        assert_eq!(dom.query_selector(".two"), Ok(None));
        assert_eq!(dom.set_attribute(field, "class", None), Some(true));
        assert!(dom.query_selector("section input").is_err());
    }
}
