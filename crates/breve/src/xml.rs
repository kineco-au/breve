//! A small element tree, serialised with `quick-xml`.

use quick_xml::Writer;
use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};

#[derive(Clone)]
pub(crate) struct El {
    name: &'static str,
    attrs: Vec<(&'static str, String)>,
    children: Vec<Node>,
}

#[derive(Clone)]
enum Node {
    El(El),
    Text(String),
}

impl El {
    pub fn new(name: &'static str) -> El {
        El {
            name,
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn attr(mut self, key: &'static str, value: impl ToString) -> El {
        self.attrs.push((key, value.to_string()));
        self
    }

    pub fn attr_opt(self, key: &'static str, value: Option<impl ToString>) -> El {
        match value {
            Some(v) => self.attr(key, v),
            None => self,
        }
    }

    pub fn set(&mut self, key: &'static str, value: impl ToString) {
        self.attrs.push((key, value.to_string()));
    }

    pub fn child(mut self, el: El) -> El {
        self.children.push(Node::El(el));
        self
    }

    pub fn is(&self, name: &str) -> bool {
        self.name == name
    }

    /// Puts `el` before the first child named `name`, or last.
    pub fn insert_before(&mut self, name: &str, el: El) {
        let at = self
            .children
            .iter()
            .position(|c| matches!(c, Node::El(e) if e.name == name))
            .unwrap_or(self.children.len());
        self.children.insert(at, Node::El(el));
    }

    pub fn push(&mut self, el: El) {
        self.children.push(Node::El(el));
    }

    pub fn push_opt(&mut self, el: Option<El>) {
        if let Some(el) = el {
            self.push(el);
        }
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.children
            .iter()
            .position(|c| matches!(c, Node::El(e) if e.name == name))
    }

    /// Replaces the first child named `name` with `el`.
    pub fn replace_child(&mut self, name: &str, el: El) {
        if let Some(at) = self.position(name) {
            self.children[at] = Node::El(el);
        }
    }

    /// Puts `els` after the first child named `name`, or last.
    pub fn insert_after(&mut self, name: &str, els: Vec<El>) {
        let at = self.position(name).map_or(self.children.len(), |i| i + 1);
        for (k, el) in els.into_iter().enumerate() {
            self.children.insert(at + k, Node::El(el));
        }
    }

    /// Puts `el` before the first child named any of `names`, or last.
    pub fn insert_before_any(&mut self, names: &[&str], el: El) {
        let at = names
            .iter()
            .filter_map(|n| self.position(n))
            .min()
            .unwrap_or(self.children.len());
        self.children.insert(at, Node::El(el));
    }

    /// Puts `els` first in the child named `name`, made before the first of
    /// `later` (or last) if missing.
    pub fn prepend_to(&mut self, name: &'static str, later: &[&str], els: Vec<El>) {
        let at = match self.position(name) {
            Some(at) => at,
            None => {
                self.insert_before_any(later, El::new(name));
                self.position(name).expect("just inserted")
            }
        };
        if let Node::El(parent) = &mut self.children[at] {
            for (k, el) in els.into_iter().enumerate() {
                parent.children.insert(k, Node::El(el));
            }
        }
    }

    /// Appends `suffix` to every `xml:id` in the tree, for a copy that must
    /// not repeat the original's IDs.
    pub fn suffix_ids(&mut self, suffix: &str) {
        for (key, value) in &mut self.attrs {
            if *key == "xml:id" {
                value.push_str(suffix);
            }
        }
        for child in &mut self.children {
            if let Node::El(el) = child {
                el.suffix_ids(suffix);
            }
        }
    }

    pub fn text(mut self, text: &str) -> El {
        self.children.push(Node::Text(text.to_owned()));
        self
    }
}

/// The document, with its XML declaration, indented by two spaces.
pub(crate) fn document(root: &El) -> String {
    document_with_doctype(root, None)
}

/// The document, with a `<!DOCTYPE …>` after the declaration when given.
pub(crate) fn document_with_doctype(root: &El, doctype: Option<&str>) -> String {
    let mut w = Writer::new_with_indent(Vec::new(), b' ', 2);
    w.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .expect("writing to memory");
    if let Some(d) = doctype {
        w.write_event(Event::DocType(BytesText::from_escaped(d)))
            .expect("writing to memory");
    }
    write(&mut w, root);
    let mut out = String::from_utf8(w.into_inner()).expect("XML is written as UTF-8");
    out.push('\n');
    out
}

fn write(w: &mut Writer<Vec<u8>>, el: &El) {
    let mut start = BytesStart::new(el.name);
    for (k, v) in &el.attrs {
        start.push_attribute((*k, v.as_str()));
    }
    let event = |w: &mut Writer<Vec<u8>>, e: Event| w.write_event(e).expect("writing to memory");
    if el.children.is_empty() {
        event(w, Event::Empty(start));
        return;
    }
    event(w, Event::Start(start));
    for child in &el.children {
        match child {
            Node::El(c) => write(w, c),
            Node::Text(t) => event(w, Event::Text(BytesText::new(t))),
        }
    }
    event(w, Event::End(BytesEnd::new(el.name)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_indents() {
        let doc = El::new("a")
            .attr("x", "1 < 2 & \"q\"")
            .child(El::new("b").text("say <hi> & bye"))
            .child(El::new("c"));
        assert_eq!(
            document(&doc),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<a x=\"1 &lt; 2 &amp; &quot;q&quot;\">\n  <b>say &lt;hi&gt; &amp; bye</b>\n  <c/>\n</a>\n"
        );
    }
}
