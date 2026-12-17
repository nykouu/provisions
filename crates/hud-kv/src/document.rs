use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

use crate::encoding::{self, Encoding};
use crate::parser::{self, Body, Directive, Node, Problem, Token, Tree};

/// A block or setting inside a [`Document`].
///
/// Changing a value keeps every id valid. Adding or removing something gives
/// out new ids, so look things up again afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(usize);

impl NodeId {
    /// What this id becomes once something has been added, given the new id.
    #[must_use]
    pub fn after_adding(self, added: Self) -> Self {
        if self.0 >= added.0 {
            Self(self.0 + 1)
        } else {
            self
        }
    }
}

/// Why an edit was refused. The document is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditError {
    /// The text contains a `"`, which the format has no way to store.
    ContainsQuote,
    /// A setting was expected, but this is a block or has no value.
    NotAValue,
    /// A block was expected, but this is a setting.
    NotABlock,
    /// The block has no closing brace, so there's nowhere safe to add to it.
    Unclosed,
    /// A setting's name can't be empty.
    EmptyKey,
    /// The file is damaged in a way that this edit would make worse.
    WouldDamageFile,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ContainsQuote => "HUD files can't store a double quote",
            Self::NotAValue => "this isn't a setting",
            Self::NotABlock => "this isn't a block",
            Self::Unclosed => "this block is missing its closing brace",
            Self::EmptyKey => "a setting needs a name",
            Self::WouldDamageFile => "the file is damaged near here, so it wasn't changed",
        })
    }
}

impl std::error::Error for EditError {}

/// One HUD file, held exactly as it was read.
#[derive(Clone, Debug)]
pub struct Document {
    source: Vec<u8>,
    encoding: Encoding,
    tree: Tree,
}

impl Document {
    /// Reads a file. This never fails: see [`Document::problems`] for anything
    /// that looked wrong.
    pub fn parse(bytes: impl Into<Vec<u8>>) -> Self {
        let (source, encoding) = encoding::decode(bytes.into());
        let tree = parser::parse(&source);
        Self {
            source,
            encoding,
            tree,
        }
    }

    /// The file as it should be saved. With no edits, these are the same bytes
    /// that were read.
    pub fn to_bytes(&self) -> Vec<u8> {
        encoding::encode(&self.source, self.encoding)
    }

    /// Anything unusual about the file, in file order.
    pub fn problems(&self) -> &[Problem] {
        &self.tree.problems
    }

    /// The `#base` and `#include` lines, in file order.
    pub fn directives(&self) -> &[Directive] {
        &self.tree.directives
    }

    /// The outermost blocks. Most files have one.
    pub fn roots(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.tree.roots.iter().map(|&id| NodeId(id))
    }

    /// Every block and setting, in file order.
    pub fn nodes(&self) -> impl Iterator<Item = NodeId> {
        (0..self.tree.nodes.len()).map(NodeId)
    }

    /// The name, without quotes.
    pub fn key(&self, id: NodeId) -> Cow<'_, str> {
        self.text(self.node(id).key.text.clone())
    }

    /// The value without quotes, or `None` for a block.
    pub fn value(&self, id: NodeId) -> Option<Cow<'_, str>> {
        self.value_token(id).map(|t| self.text(t.text.clone()))
    }

    /// Whether this is a block rather than a setting.
    pub fn is_block(&self, id: NodeId) -> bool {
        matches!(self.node(id).body, Body::Block { .. })
    }

    /// The platform condition, such as `[$WIN32]`, if there is one.
    pub fn condition(&self, id: NodeId) -> Option<Cow<'_, str>> {
        self.node(id).condition.clone().map(|c| self.text(c))
    }

    /// The block this sits in, or `None` for the outermost ones.
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).parent.map(NodeId)
    }

    /// What's inside a block, in file order. Empty for a setting.
    pub fn children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let children = match &self.node(id).body {
            Body::Block { children, .. } => children.as_slice(),
            _ => &[],
        };
        children.iter().map(|&id| NodeId(id))
    }

    /// The first child with this name. Like the game, ignores upper and lower
    /// case. It doesn't judge conditions, so check
    /// [`condition`](Self::condition) when a name appears more than once.
    pub fn child(&self, id: NodeId, key: &str) -> Option<NodeId> {
        self.children(id).find(|&c| self.has_key(c, key))
    }

    /// Follows names down from the outermost blocks.
    pub fn find(&self, path: &[&str]) -> Option<NodeId> {
        let (first, rest) = path.split_first()?;
        let root = self.roots().find(|&r| self.has_key(r, first))?;
        rest.iter().try_fold(root, |id, key| self.child(id, key))
    }

    /// The line this starts on, counting from 1.
    pub fn line(&self, id: NodeId) -> usize {
        1 + parser::count_newlines(&self.source[..self.node(id).key.span.start])
    }

    /// Changes a setting's value and nothing else in the file.
    pub fn set_value(&mut self, id: NodeId, value: &str) -> Result<(), EditError> {
        if value.contains('"') {
            return Err(EditError::ContainsQuote);
        }
        let token = self.value_token(id).ok_or(EditError::NotAValue)?.clone();
        let text = if token.quoted() || !is_bare_word(value) {
            quote(value)
        } else {
            value.to_owned()
        };
        let expected = self.tree.nodes.len();
        self.splice(token.span, &text, expected)
    }

    /// Adds a setting at the end of a block, laid out like its neighbours.
    pub fn add_value(
        &mut self,
        block: NodeId,
        key: &str,
        value: &str,
    ) -> Result<NodeId, EditError> {
        self.add(block, key, New::Value(value))
    }

    /// The first outermost block. A file that only builds on others may not
    /// have one, and then an empty one is added at the end.
    pub fn first_root_or_add(&mut self, key: &str) -> Result<NodeId, EditError> {
        if let Some(root) = self.roots().next() {
            return Ok(root);
        }
        if key.is_empty() {
            return Err(EditError::EmptyKey);
        }
        if key.contains('"') {
            return Err(EditError::ContainsQuote);
        }
        let end = self.source.len();
        let newline = self.newline();
        let gap = if end == 0 || self.source.ends_with(b"\n") {
            ""
        } else {
            newline
        };
        let text = format!(
            "{gap}{newline}{}{newline}{{{newline}}}{newline}",
            quote(key)
        );
        let index = self.tree.nodes.len();
        self.splice(end..end, &text, index + 1)?;
        Ok(NodeId(index))
    }

    /// Adds an empty block at the end of a block.
    pub fn add_block(&mut self, block: NodeId, key: &str) -> Result<NodeId, EditError> {
        self.add(block, key, New::Blocks(&[]))
    }

    /// Adds a block with blocks of settings inside it, all at once. That's much
    /// faster than one by one in a long file.
    pub fn add_blocks(
        &mut self,
        block: NodeId,
        key: &str,
        inside: &[(String, Vec<(String, String)>)],
    ) -> Result<NodeId, EditError> {
        self.add(block, key, New::Blocks(inside))
    }

    fn add(&mut self, block: NodeId, key: &str, new: New) -> Result<NodeId, EditError> {
        let mut keys = vec![key];
        let mut values = Vec::new();
        match new {
            New::Value(value) => values.push(value),
            New::Blocks(blocks) => {
                for (key, inside) in blocks {
                    keys.push(key);
                    keys.extend(inside.iter().map(|(key, _)| key.as_str()));
                    values.extend(inside.iter().map(|(_, value)| value.as_str()));
                }
            }
        }
        if keys.iter().any(|key| key.is_empty()) {
            return Err(EditError::EmptyKey);
        }
        if keys.iter().chain(&values).any(|text| text.contains('"')) {
            return Err(EditError::ContainsQuote);
        }
        let added = keys.len();
        let Body::Block {
            open,
            close,
            children,
        } = &self.node(block).body
        else {
            return Err(EditError::NotABlock);
        };
        let (open, close) = (*open, close.ok_or(EditError::Unclosed)?);
        let newline = self.newline();

        // Copy a neighbour that has a line to itself, preferring the last.
        let model = children.iter().rev().find_map(|&child| {
            let node = &self.tree.nodes[child];
            let Body::Value(old) = &node.body else {
                return None;
            };
            let indent = self.indent_before(node.key.span.start)?;
            let gap = node.key.span.end..old.span.start;
            let plain_gap = self.source[gap.clone()]
                .iter()
                .all(|b| matches!(b, b' ' | b'\t'));
            Some((
                self.text(indent).into_owned(),
                plain_gap.then(|| self.text(gap).into_owned()),
            ))
        });
        let closing_indent = self.indent_before(close);
        let (indent, gap) = model.unwrap_or_else(|| {
            let outer = closing_indent
                .clone()
                .or_else(|| self.indent_before(self.node(block).key.span.start))
                .map_or(String::new(), |range| self.text(range).into_owned());
            (outer + "\t", None)
        });
        let gap = gap.filter(|g| !g.is_empty()).unwrap_or("\t\t".to_owned());
        let key = quote(key);
        let entry = match new {
            New::Value(value) => format!("{indent}{key}{gap}{}", quote(value)),
            New::Blocks(blocks) => {
                let mut entry = format!("{indent}{key}{newline}{indent}{{{newline}");
                for (key, inside) in blocks {
                    let key = quote(key);
                    entry += &format!("{indent}\t{key}{newline}{indent}\t{{{newline}");
                    for (key, value) in inside {
                        let (key, value) = (quote(key), quote(value));
                        entry += &format!("{indent}\t\t{key}\t\t{value}{newline}");
                    }
                    entry += &format!("{indent}\t}}{newline}");
                }
                entry + &format!("{indent}}}")
            }
        };

        let expected = self.tree.nodes.len() + added;
        let index = self.subtree_end(block.0);
        match closing_indent {
            // The brace is on its own line: slip a new line in above it.
            Some(range) => {
                let at = range.start;
                self.splice(at..at, &format!("{entry}{newline}"), expected)?;
            }
            // Everything is on one line, such as `"Block" { }`.
            None => {
                let mut at = close;
                while at > open + 1 && matches!(self.source[at - 1], b' ' | b'\t') {
                    at -= 1;
                }
                let outer = self
                    .line_indent(self.node(block).key.span.start)
                    .into_owned();
                let text = format!("{newline}{entry}{newline}{outer}");
                self.splice(at..close, &text, expected)?;
            }
        }
        Ok(NodeId(index))
    }

    /// Removes a block or setting. If it had its line to itself, the line goes
    /// too, along with any comment at the end of it.
    pub fn remove(&mut self, id: NodeId) -> Result<(), EditError> {
        let node = self.node(id);
        if matches!(node.body, Body::Block { close: None, .. }) {
            return Err(EditError::Unclosed);
        }
        let mut span = node.key.span.start..node.end(self.source.len());
        if let Some(indent) = self.indent_before(span.start) {
            let line_end = self.source[span.end..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(self.source.len(), |n| span.end + n + 1);
            let rest = self.text(span.end..line_end);
            let rest = rest.trim();
            if rest.is_empty() || rest.starts_with("//") {
                span = indent.start..line_end;
            }
        }
        let gone = self.subtree_end(id.0) - id.0;
        self.splice(span, "", self.tree.nodes.len() - gone)
    }

    fn node(&self, id: NodeId) -> &Node {
        &self.tree.nodes[id.0]
    }

    fn value_token(&self, id: NodeId) -> Option<&Token> {
        match &self.node(id).body {
            Body::Value(token) => Some(token),
            _ => None,
        }
    }

    fn text(&self, range: Range<usize>) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.source[range])
    }

    fn has_key(&self, id: NodeId, key: &str) -> bool {
        self.source[self.node(id).key.text.clone()].eq_ignore_ascii_case(key.as_bytes())
    }

    /// The first id after this node and everything inside it.
    fn subtree_end(&self, id: usize) -> usize {
        let mut last = id;
        while let Body::Block { children, .. } = &self.tree.nodes[last].body {
            match children.last() {
                Some(&child) => last = child,
                None => break,
            }
        }
        last + 1
    }

    /// The indentation before `at`, if nothing else comes first on the line.
    fn indent_before(&self, at: usize) -> Option<Range<usize>> {
        let start = self.line_start(at);
        self.source[start..at]
            .iter()
            .all(|b| matches!(b, b' ' | b'\t'))
            .then_some(start..at)
    }

    /// The indentation of the line holding `at`.
    fn line_indent(&self, at: usize) -> Cow<'_, str> {
        let start = self.line_start(at);
        let length = self.source[start..at]
            .iter()
            .take_while(|b| matches!(b, b' ' | b'\t'))
            .count();
        self.text(start..start + length)
    }

    fn line_start(&self, at: usize) -> usize {
        self.source[..at]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |n| n + 1)
    }

    fn newline(&self) -> &'static str {
        match self.source.iter().position(|&b| b == b'\n') {
            Some(at) if at > 0 && self.source[at - 1] == b'\r' => "\r\n",
            Some(_) => "\n",
            None => "\r\n",
        }
    }

    /// Replaces some bytes and reads the result again. If the file wouldn't
    /// then hold `expected` nodes, nothing is changed.
    fn splice(
        &mut self,
        range: Range<usize>,
        text: &str,
        expected: usize,
    ) -> Result<(), EditError> {
        let mut source = Vec::with_capacity(self.source.len() + text.len());
        source.extend_from_slice(&self.source[..range.start]);
        source.extend_from_slice(text.as_bytes());
        source.extend_from_slice(&self.source[range.end..]);
        let tree = parser::parse(&source);
        if tree.nodes.len() != expected || tree.problems.len() > self.tree.problems.len() {
            return Err(EditError::WouldDamageFile);
        }
        self.source = source;
        self.tree = tree;
        Ok(())
    }
}

/// What to add under a name.
#[derive(Clone, Copy)]
enum New<'a> {
    Value(&'a str),
    Blocks(&'a [(String, Vec<(String, String)>)]),
}

fn quote(text: &str) -> String {
    format!("\"{text}\"")
}

/// Whether text means the same with no quotes around it.
fn is_bare_word(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with("//")
        && !text.contains(|c: char| c.is_ascii_whitespace() || c == '\x0B' || "{}[]\"".contains(c))
}
