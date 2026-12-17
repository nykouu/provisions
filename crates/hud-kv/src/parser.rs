//! Finds where everything is. Follows the tokenising rules of the game's own
//! KeyValues reader, but never gives up: anything odd becomes a [`Problem`]
//! and reading carries on.

use std::ops::Range;

/// Something unusual in a file. The file can still be read, edited and saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// What is wrong.
    pub kind: ProblemKind,
    /// Line number, counting from 1.
    pub line: usize,
}

/// The kinds of [`Problem`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProblemKind {
    /// A quoted string has no closing quote.
    UnclosedQuote,
    /// A `{` has no matching `}`.
    UnclosedBlock,
    /// A `}` with no `{` before it.
    ExtraClosingBrace,
    /// A `{` with no name in front of it.
    UnnamedBlock,
    /// A key with nothing after it.
    MissingValue,
    /// A setting outside any block, which the game does not expect.
    ValueOutsideBlock,
}

/// A line at the top of a file that pulls in another file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Directive {
    /// Which of the two directives it is.
    pub kind: DirectiveKind,
    /// The other file's path, as written.
    pub path: String,
    /// Line number, counting from 1.
    pub line: usize,
}

/// The two directives the game understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectiveKind {
    /// `#base`: fills in whatever this file leaves out.
    Base,
    /// `#include`: adds the other file's blocks after this one's.
    Include,
}

#[derive(Clone, Debug)]
pub(crate) struct Token {
    /// The whole token, quotes included.
    pub span: Range<usize>,
    /// The text inside any quotes.
    pub text: Range<usize>,
}

impl Token {
    pub fn quoted(&self) -> bool {
        self.span != self.text
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Body {
    Value(Token),
    Block {
        open: usize,
        close: Option<usize>,
        children: Vec<usize>,
    },
    Missing,
}

#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub key: Token,
    pub body: Body,
    /// A platform condition such as `[$WIN32]`, brackets included.
    pub condition: Option<Range<usize>>,
    pub parent: Option<usize>,
}

impl Node {
    /// Where the node's own text ends.
    pub fn end(&self, source_len: usize) -> usize {
        let body = match &self.body {
            Body::Value(token) => token.span.end,
            Body::Block { close, .. } => close.map_or(source_len, |at| at + 1),
            Body::Missing => self.key.span.end,
        };
        body.max(self.condition.as_ref().map_or(0, |c| c.end))
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Tree {
    /// In file order, parents before children.
    pub nodes: Vec<Node>,
    pub roots: Vec<usize>,
    pub directives: Vec<Directive>,
    pub problems: Vec<Problem>,
}

enum Lexeme {
    Text(Token),
    Condition(Range<usize>),
    Open(usize),
    Close(usize),
}

struct Lexer<'a> {
    source: &'a [u8],
    at: usize,
    unclosed_quotes: Vec<usize>,
}

fn is_space(byte: u8) -> bool {
    // The C `isspace` set. 0x0B is a vertical tab.
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C)
}

impl Lexer<'_> {
    fn skip_blank(&mut self) {
        while let Some(&byte) = self.source.get(self.at) {
            if is_space(byte) {
                self.at += 1;
            } else if self.source[self.at..].starts_with(b"//") {
                while self.source.get(self.at).is_some_and(|&b| b != b'\n') {
                    self.at += 1;
                }
            } else {
                break;
            }
        }
    }

    fn next(&mut self) -> Option<Lexeme> {
        self.skip_blank();
        let start = self.at;
        match *self.source.get(start)? {
            b'{' => {
                self.at += 1;
                Some(Lexeme::Open(start))
            }
            b'}' => {
                self.at += 1;
                Some(Lexeme::Close(start))
            }
            b'"' => {
                // HUD files have no escape sequences: a backslash is just a
                // backslash, and the next quote always ends the string.
                let inner = start + 1;
                let length = self.source[inner..].iter().position(|&b| b == b'"');
                let text = inner..inner + length.unwrap_or(self.source.len() - inner);
                if length.is_none() {
                    self.unclosed_quotes.push(start);
                }
                self.at = (text.end + 1).min(self.source.len());
                Some(Lexeme::Text(Token {
                    span: start..self.at,
                    text,
                }))
            }
            _ => {
                // A `//` in the middle of a bare word is part of the word.
                let mut bracket_open = false;
                let mut condition = false;
                while let Some(&byte) = self.source.get(self.at) {
                    match byte {
                        b'"' | b'{' | b'}' => break,
                        b'[' => bracket_open = true,
                        b']' if bracket_open => condition = true,
                        _ if is_space(byte) => break,
                        _ => {}
                    }
                    self.at += 1;
                }
                let span = start..self.at;
                Some(if condition {
                    Lexeme::Condition(span)
                } else {
                    Lexeme::Text(Token {
                        span: span.clone(),
                        text: span,
                    })
                })
            }
        }
    }

    /// Takes the next lexeme only if it is a condition.
    fn condition(&mut self) -> Option<Range<usize>> {
        let before = (self.at, self.unclosed_quotes.len());
        if let Some(Lexeme::Condition(span)) = self.next() {
            return Some(span);
        }
        self.at = before.0;
        self.unclosed_quotes.truncate(before.1);
        None
    }
}

pub(crate) fn parse(source: &[u8]) -> Tree {
    let mut tree = Tree::default();
    let mut found: Vec<(usize, ProblemKind)> = Vec::new();
    let mut directives: Vec<(usize, DirectiveKind, String)> = Vec::new();
    let mut lexer = Lexer {
        source,
        at: if source.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        },
        unclosed_quotes: Vec::new(),
    };
    // The blocks we are inside, outermost first.
    let mut stack: Vec<usize> = Vec::new();

    while let Some(lexeme) = lexer.next() {
        let key = match lexeme {
            Lexeme::Text(token) => token,
            Lexeme::Close(at) => {
                match stack.pop() {
                    Some(block) => {
                        if let Body::Block { close, .. } = &mut tree.nodes[block].body {
                            *close = Some(at);
                        }
                    }
                    None => found.push((at, ProblemKind::ExtraClosingBrace)),
                }
                continue;
            }
            Lexeme::Open(at) => {
                found.push((at, ProblemKind::UnnamedBlock));
                // An empty name keeps the braces balanced.
                let key = Token {
                    span: at..at,
                    text: at..at,
                };
                let body = Body::Block {
                    open: at,
                    close: None,
                    children: Vec::new(),
                };
                let id = add(&mut tree, &stack, key, body, None);
                stack.push(id);
                continue;
            }
            // A stray condition belongs to nothing, so it has no effect.
            Lexeme::Condition(_) => continue,
        };

        if stack.is_empty() {
            let name = &source[key.text.clone()];
            let kind = if name.eq_ignore_ascii_case(b"#base") {
                Some(DirectiveKind::Base)
            } else if name.eq_ignore_ascii_case(b"#include") {
                Some(DirectiveKind::Include)
            } else {
                None
            };
            if let Some(kind) = kind {
                let before = lexer.at;
                if let Some(Lexeme::Text(path)) = lexer.next() {
                    let path = String::from_utf8_lossy(&source[path.text]).into_owned();
                    directives.push((key.span.start, kind, path));
                } else {
                    lexer.at = before;
                    found.push((key.span.start, ProblemKind::MissingValue));
                }
                continue;
            }
        }

        let mut condition = lexer.condition();
        let before = lexer.at;
        match lexer.next() {
            Some(Lexeme::Text(value)) => {
                if stack.is_empty() {
                    found.push((key.span.start, ProblemKind::ValueOutsideBlock));
                }
                if let Some(after) = lexer.condition() {
                    condition = Some(after);
                }
                add(&mut tree, &stack, key, Body::Value(value), condition);
            }
            Some(Lexeme::Open(open)) => {
                let body = Body::Block {
                    open,
                    close: None,
                    children: Vec::new(),
                };
                let id = add(&mut tree, &stack, key, body, condition);
                stack.push(id);
            }
            _ => {
                lexer.at = before;
                found.push((key.span.start, ProblemKind::MissingValue));
                add(&mut tree, &stack, key, Body::Missing, condition);
            }
        }
    }

    for block in stack {
        found.push((tree.nodes[block].key.span.start, ProblemKind::UnclosedBlock));
    }
    for at in lexer.unclosed_quotes {
        found.push((at, ProblemKind::UnclosedQuote));
    }

    found.sort_by_key(|&(at, _)| at);
    let mut lines = LineCounter::new(source);
    tree.problems = found
        .into_iter()
        .map(|(at, kind)| Problem {
            kind,
            line: lines.line_of(at),
        })
        .collect();
    let mut lines = LineCounter::new(source);
    tree.directives = directives
        .into_iter()
        .map(|(at, kind, path)| Directive {
            kind,
            path,
            line: lines.line_of(at),
        })
        .collect();
    tree
}

fn add(
    tree: &mut Tree,
    stack: &[usize],
    key: Token,
    body: Body,
    condition: Option<Range<usize>>,
) -> usize {
    let id = tree.nodes.len();
    let parent = stack.last().copied();
    tree.nodes.push(Node {
        key,
        body,
        condition,
        parent,
    });
    match parent {
        Some(parent) => {
            if let Body::Block { children, .. } = &mut tree.nodes[parent].body {
                children.push(id);
            }
        }
        None => tree.roots.push(id),
    }
    id
}

/// Counts lines for offsets given in increasing order.
struct LineCounter<'a> {
    source: &'a [u8],
    at: usize,
    line: usize,
}

impl<'a> LineCounter<'a> {
    fn new(source: &'a [u8]) -> Self {
        Self {
            source,
            at: 0,
            line: 1,
        }
    }

    fn line_of(&mut self, offset: usize) -> usize {
        self.line += count_newlines(&self.source[self.at..offset]);
        self.at = offset;
        self.line
    }
}

pub(crate) fn count_newlines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| b == b'\n').count()
}
