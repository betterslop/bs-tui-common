//! Filter query syntax shared by the betterslop TUIs. The spec is `QUERY.md`.
//!
//! - [`parse`] turns the input into a [`Node`] tree. A tool with its own match
//!   engine can lower this tree itself.
//! - [`Filter`] compiles the tree with the `regex` crate and matches [`Record`]s.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::ops::Range;

use regex::{Regex, RegexBuilder};

/// Stop collecting highlight ranges for one text after this many.
const MAX_HIGHLIGHTS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A bare word: a regex if valid, else literal text.
    Word,
    /// `"…"` or `'…'`.
    Literal,
    /// `/…/`.
    Regex,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// The text without quotes or slashes, escapes resolved.
    pub text: String,
    pub kind: Kind,
    /// Smart case: true unless the text has an uppercase letter (or smart case is off).
    pub ignore_case: bool,
}

impl Pattern {
    /// Regex source for the pattern, without the case flag.
    pub fn regex(&self) -> String {
        match self.kind {
            Kind::Regex => self.text.clone(),
            Kind::Word if is_regex(&self.text) => self.text.clone(),
            _ => regex_syntax::escape(&self.text),
        }
    }

    fn compile(&self) -> Result<Regex, String> {
        RegexBuilder::new(&self.regex())
            .case_insensitive(self.ignore_case)
            .build()
            .map_err(|e| first_line(&e.to_string()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// Matches everything: empty input, `()`, a field with no value.
    All,
    And(Vec<Node>),
    Or(Vec<Node>),
    Not(Box<Node>),
    Text(Pattern),
    Field {
        name: String,
        value: Pattern,
    },
}

/// Parse `input`. `fields` lists the field names the tool supports.
/// The only error is an invalid `/regex/`.
pub fn parse(input: &str, fields: &[&str], smart_case: bool) -> Result<Node, String> {
    let tokens = Lexer {
        s: input.chars().collect(),
        i: 0,
        depth: 0,
        fields,
        smart_case,
    }
    .run()?;
    let mut p = Parser { t: tokens, i: 0 };
    let mut parts = Vec::new();
    loop {
        parts.extend(p.or());
        // A stray `)` closes nothing: drop it and go on.
        if p.peek() == Some(&Tok::RParen) {
            p.i += 1;
        } else if p.i >= p.t.len() {
            break;
        } else {
            // A stray operator at the top level (leading `OR`).
            p.i += 1;
        }
    }
    Ok(and(parts))
}

fn is_regex(s: &str) -> bool {
    regex_syntax::Parser::new().parse(s).is_ok()
}

/// An uppercase letter that is not part of a `\X` escape.
fn has_upper(s: &str, escapes: bool) -> bool {
    let mut esc = false;
    for c in s.chars() {
        if esc {
            esc = false;
        } else if escapes && c == '\\' {
            esc = true;
        } else if c.is_uppercase() {
            return true;
        }
    }
    false
}

fn and(mut xs: Vec<Node>) -> Node {
    xs.retain(|x| *x != Node::All);
    match xs.len() {
        0 => Node::All,
        1 => xs.pop().unwrap_or(Node::All),
        _ => Node::And(xs),
    }
}

fn or(mut xs: Vec<Node>) -> Node {
    if xs.contains(&Node::All) {
        return Node::All;
    }
    match xs.len() {
        0 => Node::All,
        1 => xs.pop().unwrap_or(Node::All),
        _ => Node::Or(xs),
    }
}

#[derive(Debug, PartialEq)]
enum Tok {
    LParen,
    RParen,
    And,
    Or,
    Pipe,
    Not,
    Atom(Node),
}

struct Lexer<'a> {
    s: Vec<char>,
    i: usize,
    /// Open groups: a `)` ends a word only inside a group.
    depth: usize,
    fields: &'a [&'a str],
    smart_case: bool,
}

impl Lexer<'_> {
    fn run(mut self) -> Result<Vec<Tok>, String> {
        let mut out = Vec::new();
        while let Some(t) = self.next()? {
            out.push(t);
        }
        Ok(out)
    }

    /// `j` ends a term: the end, a space, or a `)` that closes a group.
    fn boundary(&self, j: usize) -> bool {
        j >= self.s.len() || self.s[j].is_whitespace() || (self.s[j] == ')' && self.depth > 0)
    }

    fn pattern(&self, text: String, kind: Kind) -> Pattern {
        let ignore_case = !self.smart_case || !has_upper(&text, kind != Kind::Literal);
        Pattern {
            text,
            kind,
            ignore_case,
        }
    }

    fn next(&mut self) -> Result<Option<Tok>, String> {
        while self.i < self.s.len() && self.s[self.i].is_whitespace() {
            self.i += 1;
        }
        let Some(&c) = self.s.get(self.i) else { return Ok(None) };
        let after = self.s.get(self.i + 1).copied();
        match c {
            '(' => {
                self.i += 1;
                self.depth += 1;
                return Ok(Some(Tok::LParen));
            }
            ')' => {
                self.i += 1;
                self.depth = self.depth.saturating_sub(1);
                return Ok(Some(Tok::RParen));
            }
            // `-x`, `!x`, or a trailing `-` while typing. `--x` and `- x` are words.
            '-' | '!' if after.is_none_or(|a| !a.is_whitespace() && a != c && a != ')') => {
                self.i += 1;
                return Ok(Some(Tok::Not));
            }
            _ => {}
        }
        if let Some(name) = self.field_name() {
            self.i += name.chars().count() + 1;
            if self.boundary(self.i) {
                return Ok(Some(Tok::Atom(Node::All)));
            }
            let value = self.atom()?;
            return Ok(Some(Tok::Atom(Node::Field { name, value })));
        }
        let start = self.i;
        let p = self.atom()?;
        if p.kind == Kind::Word {
            let word: String = self.s[start..self.i].iter().collect();
            match word.as_str() {
                "AND" => return Ok(Some(Tok::And)),
                "OR" => return Ok(Some(Tok::Or)),
                "NOT" => return Ok(Some(Tok::Not)),
                "|" => return Ok(Some(Tok::Pipe)),
                _ => {}
            }
        }
        Ok(Some(Tok::Atom(Node::Text(p))))
    }

    /// A declared field name followed by `:` at the cursor.
    fn field_name(&self) -> Option<String> {
        self.fields.iter().find_map(|name| {
            let n = name.chars().count();
            let matches = self.s.len() > self.i + n
                && self.s[self.i..self.i + n].iter().copied().eq(name.chars())
                && self.s[self.i + n] == ':';
            matches.then(|| name.to_string())
        })
    }

    /// A quoted literal, a `/regex/` or a word, starting at the cursor.
    fn atom(&mut self) -> Result<Pattern, String> {
        let n = self.s.len();
        match self.s[self.i] {
            '"' => {
                let mut text = String::new();
                let mut j = self.i + 1;
                while j < n && self.s[j] != '"' {
                    if self.s[j] == '\\' && j + 1 < n && matches!(self.s[j + 1], '"' | '\\') {
                        j += 1;
                    }
                    text.push(self.s[j]);
                    j += 1;
                }
                // An open quote closes at the end of the input.
                self.i = (j + 1).min(n);
                Ok(self.pattern(text, Kind::Literal))
            }
            '\'' => {
                let close = (self.i + 1..n).find(|&j| self.s[j] == '\'' && self.boundary(j + 1));
                let end = close.unwrap_or_else(|| self.word_end(self.i + 1));
                let text = self.s[self.i + 1..end].iter().collect();
                self.i = close.map_or(end, |j| j + 1);
                Ok(self.pattern(text, Kind::Literal))
            }
            '/' => {
                let mut j = self.i + 1;
                let close = loop {
                    if j >= n {
                        break None;
                    }
                    if self.s[j] == '\\' {
                        j += 2;
                    } else if self.s[j] == '/' && self.boundary(j + 1) {
                        break Some(j);
                    } else {
                        j += 1;
                    }
                };
                let Some(close) = close else { return Ok(self.word()) };
                let raw: String = self.s[self.i + 1..close].iter().collect();
                let text = raw.replace("\\/", "/");
                if let Err(e) = regex_syntax::Parser::new().parse(&text) {
                    return Err(format!("/{raw}/: {}", first_line(&e.to_string())));
                }
                self.i = close + 1;
                Ok(self.pattern(text, Kind::Regex))
            }
            _ => Ok(self.word()),
        }
    }

    fn word_end(&self, from: usize) -> usize {
        let mut j = from;
        while !self.boundary(j) {
            j += if self.s[j] == '\\' { 2 } else { 1 };
        }
        j.min(self.s.len())
    }

    fn word(&mut self) -> Pattern {
        let end = self.word_end(self.i);
        let text = self.s[self.i..end].iter().collect();
        self.i = end;
        self.pattern(text, Kind::Word)
    }
}

/// The regex-syntax error text spans lines (pattern, caret, message). Keep the message.
/// The message of a regex error: its `error: …` line without the `error:`
/// word, because tools print `error: <message>` themselves (STYLE).
fn first_line(e: &str) -> String {
    let line = e
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with("error:"))
        .unwrap_or(e)
        .trim();
    line.strip_prefix("error:").unwrap_or(line).trim().to_string()
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }

    /// `and (OR and)*`. Stops at `)` or the end.
    fn or(&mut self) -> Option<Node> {
        let mut xs: Vec<Node> = self.and().into_iter().collect();
        while self.peek() == Some(&Tok::Or) {
            self.i += 1;
            xs.extend(self.and());
        }
        (!xs.is_empty()).then(|| or(xs))
    }

    /// `pipe ((AND)? pipe)*`. Stops at `OR`, `)` or the end.
    fn and(&mut self) -> Option<Node> {
        let mut xs = Vec::new();
        loop {
            match self.peek() {
                None | Some(Tok::Or | Tok::RParen) => break,
                // A leading or doubled `AND` or `|`: drop it.
                Some(Tok::And | Tok::Pipe) => self.i += 1,
                _ => xs.extend(self.pipe()),
            }
        }
        (!xs.is_empty()).then(|| and(xs))
    }

    /// `unary (| unary)*`
    fn pipe(&mut self) -> Option<Node> {
        let first = self.unary();
        let mut xs: Vec<Node> = first.into_iter().collect();
        while self.peek() == Some(&Tok::Pipe) {
            self.i += 1;
            xs.extend(self.unary());
        }
        (!xs.is_empty()).then(|| or(xs))
    }

    fn unary(&mut self) -> Option<Node> {
        match self.peek()? {
            Tok::Not => {
                self.i += 1;
                // A trailing `NOT` or `-` has nothing to negate: drop it.
                self.unary().map(|x| match x {
                    Node::All => Node::All,
                    x => Node::Not(Box::new(x)),
                })
            }
            Tok::LParen => {
                self.i += 1;
                let inner = self.or().unwrap_or(Node::All);
                if self.peek() == Some(&Tok::RParen) {
                    self.i += 1;
                }
                Some(inner)
            }
            Tok::Atom(_) => {
                let Some(Tok::Atom(node)) = self.t.get_mut(self.i).map(|t| std::mem::replace(t, Tok::And)) else {
                    return None;
                };
                self.i += 1;
                Some(node)
            }
            Tok::And | Tok::Or | Tok::Pipe | Tok::RParen => None,
        }
    }
}

/// A row that a [`Filter`] can match (spec: `QUERY.md`, "What a term matches").
pub trait Record {
    /// The text that text terms match: the row exactly as the tool draws it.
    fn text(&self) -> Cow<'_, str>;
    /// The cells of a row drawn in columns. A text term matches when it
    /// matches one cell, and `^` `$` anchor to the cell. The default is one
    /// cell, [`text`](Self::text).
    fn cells(&self) -> Vec<Cow<'_, str>> {
        vec![self.text()]
    }
    /// Does field `name` match? Unknown fields do not match.
    fn field(&self, name: &str, value: &FieldValue) -> bool {
        let _ = (name, value);
        false
    }
}

impl Record for str {
    fn text(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}

/// The value of a `name:value` term, compiled.
#[derive(Clone, Debug)]
pub struct FieldValue {
    pub pattern: Pattern,
    re: Regex,
}

impl FieldValue {
    pub fn is_match(&self, s: &str) -> bool {
        self.re.is_match(s)
    }
}

#[derive(Clone, Debug)]
enum Compiled {
    All,
    And(Vec<Compiled>),
    Or(Vec<Compiled>),
    Not(Box<Compiled>),
    Text(usize),
    Field(String, FieldValue),
}

/// A parsed and compiled query.
#[derive(Clone, Debug)]
pub struct Filter {
    root: Compiled,
    texts: Vec<Regex>,
    /// Text terms that are not under a NOT. They are highlighted.
    positive: Vec<usize>,
    /// Field terms that are not under a NOT, by field name. They are
    /// highlighted in the field's drawn data.
    positive_fields: Vec<(String, Regex)>,
}

impl Filter {
    /// `Ok(None)` when the input matches everything (empty, only spaces, `()`).
    pub fn new(input: &str, fields: &[&str], smart_case: bool) -> Result<Option<Filter>, String> {
        let node = parse(input, fields, smart_case)?;
        if node == Node::All {
            return Ok(None);
        }
        let mut f = Filter {
            root: Compiled::All,
            texts: Vec::new(),
            positive: Vec::new(),
            positive_fields: Vec::new(),
        };
        f.root = f.compile(&node, false)?;
        Ok(Some(f))
    }

    fn compile(&mut self, node: &Node, negated: bool) -> Result<Compiled, String> {
        Ok(match node {
            Node::All => Compiled::All,
            Node::And(xs) => Compiled::And(xs.iter().map(|x| self.compile(x, negated)).collect::<Result<_, _>>()?),
            Node::Or(xs) => Compiled::Or(xs.iter().map(|x| self.compile(x, negated)).collect::<Result<_, _>>()?),
            Node::Not(x) => Compiled::Not(Box::new(self.compile(x, !negated)?)),
            Node::Text(p) => {
                self.texts.push(p.compile()?);
                let i = self.texts.len() - 1;
                if !negated {
                    self.positive.push(i);
                }
                Compiled::Text(i)
            }
            Node::Field { name, value } => {
                let re = value.compile()?;
                if !negated {
                    self.positive_fields.push((name.clone(), re.clone()));
                }
                Compiled::Field(
                    name.clone(),
                    FieldValue {
                        pattern: value.clone(),
                        re,
                    },
                )
            }
        })
    }

    pub fn is_match<R: Record + ?Sized>(&self, r: &R) -> bool {
        let cells = OnceCell::new();
        self.eval(&self.root, r, &cells)
    }

    fn eval<'r, R: Record + ?Sized>(&self, c: &Compiled, r: &'r R, cells: &OnceCell<Vec<Cow<'r, str>>>) -> bool {
        match c {
            Compiled::All => true,
            Compiled::And(xs) => xs.iter().all(|x| self.eval(x, r, cells)),
            Compiled::Or(xs) => xs.iter().any(|x| self.eval(x, r, cells)),
            Compiled::Not(x) => !self.eval(x, r, cells),
            Compiled::Text(i) => cells
                .get_or_init(|| r.cells())
                .iter()
                .any(|c| self.texts[*i].is_match(c)),
            Compiled::Field(name, value) => r.field(name, value),
        }
    }

    /// Byte ranges of positive text matches in `text`, sorted and merged.
    /// Call it with the same text (or the same cell) that the filter matched.
    pub fn highlights(&self, text: &str) -> Vec<Range<usize>> {
        merge_ranges(self.positive.iter().map(|&i| &self.texts[i]), text)
    }

    /// Byte ranges of positive `name:value` matches in `text`, the drawn data
    /// of field `name`.
    pub fn field_highlights(&self, name: &str, text: &str) -> Vec<Range<usize>> {
        merge_ranges(
            self.positive_fields.iter().filter(|(n, _)| n == name).map(|(_, re)| re),
            text,
        )
    }
}

fn merge_ranges<'a>(res: impl Iterator<Item = &'a Regex>, text: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for re in res {
        for m in re.find_iter(text) {
            if found.len() >= MAX_HIGHLIGHTS {
                break;
            }
            if !m.range().is_empty() {
                found.push(m.range());
            }
        }
    }
    found.sort_unstable_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(found.len());
    for r in found {
        match merged.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => merged.push(r),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Cells(Vec<&'static str>, &'static str);

    impl Record for Cells {
        fn text(&self) -> Cow<'_, str> {
            Cow::Owned(self.0.join("\t"))
        }
        fn cells(&self) -> Vec<Cow<'_, str>> {
            self.0.iter().map(|c| Cow::Borrowed(*c)).collect()
        }
        fn field(&self, name: &str, value: &FieldValue) -> bool {
            name == "branch" && value.is_match(self.1)
        }
    }

    #[test]
    fn cells_anchor_per_cell_and_fields_highlight() {
        let row = Cells(vec!["deploy", ".github/workflows/deploy.yml"], "main");
        let f = |q: &str| Filter::new(q, &["branch"], true).unwrap().unwrap();
        assert!(f("^deploy$").is_match(&row));
        assert!(f("^\\.github").is_match(&row));
        assert!(f("^deploy$ yml$").is_match(&row));
        assert!(!f("^github").is_match(&row));
        assert_eq!(f("^deploy$").highlights("deploy"), vec![(0..6)]);
        let b = f("branch:mai");
        assert!(b.is_match(&row));
        assert_eq!(b.field_highlights("branch", "main"), vec![(0..3)]);
        assert!(f("-branch:main x").field_highlights("branch", "main").is_empty());
    }

    /// A conformance row: text plus `name=value` fields.
    struct Row<'a> {
        text: &'a str,
        fields: Vec<(&'a str, &'a str)>,
    }

    impl Record for Row<'_> {
        fn text(&self) -> Cow<'_, str> {
            Cow::Borrowed(self.text)
        }
        fn field(&self, name: &str, value: &FieldValue) -> bool {
            self.fields.iter().any(|(n, v)| *n == name && value.is_match(v))
        }
    }

    const FIELDS: &[&str] = &["level", "path"];

    #[test]
    fn conformance() {
        let table = include_str!("../testdata/query.tsv");
        let mut failed = Vec::new();
        let mut rows = 0;
        for (n, line) in table.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            rows += 1;
            let cols: Vec<&str> = line.split('\t').collect();
            let (want, query, text) = (cols[0], cols[1], cols.get(2).copied().unwrap_or(""));
            let fields = cols
                .get(3)
                .map(|f| f.split(',').filter_map(|kv| kv.split_once('=')).collect())
                .unwrap_or_default();
            let got = match Filter::new(query, FIELDS, true) {
                Err(_) => "error",
                Ok(None) => "match",
                Ok(Some(f)) if f.is_match(&Row { text, fields }) => "match",
                Ok(Some(_)) => "nomatch",
            };
            if got != want {
                failed.push(format!("line {}: {query:?} on {text:?}: want {want}, got {got}", n + 1));
            }
        }
        assert!(rows > 100, "only {rows} rows");
        assert!(
            failed.is_empty(),
            "{} of {rows} rows failed:\n{}",
            failed.len(),
            failed.join("\n")
        );
    }

    fn text(s: &str, kind: Kind) -> Node {
        Node::Text(Pattern {
            text: s.into(),
            kind,
            ignore_case: true,
        })
    }

    #[test]
    fn tree() {
        let w = |s| text(s, Kind::Word);
        assert_eq!(
            parse("a b | c", &[], true),
            Ok(Node::And(vec![w("a"), Node::Or(vec![w("b"), w("c")])]))
        );
        assert_eq!(
            parse("a b OR c", &[], true),
            Ok(Node::Or(vec![Node::And(vec![w("a"), w("b")]), w("c")]))
        );
        assert_eq!(parse("-a", &[], true), Ok(Node::Not(Box::new(w("a")))));
        assert_eq!(parse("--a", &[], true), Ok(w("--a")));
        assert_eq!(parse("'foo bar'", &[], true), Ok(text("foo bar", Kind::Literal)));
        assert_eq!(parse("/a b/", &[], true), Ok(text("a b", Kind::Regex)));
        assert_eq!(parse("/usr/bin", &[], true), Ok(w("/usr/bin")));
        assert_eq!(parse("path:", &["path"], true), Ok(Node::All));
        assert!(parse("/a(/", &[], true).is_err());
    }

    #[test]
    fn highlights() {
        let f = Filter::new("foo | oba | bar -baz", &[], true).unwrap().unwrap();
        assert_eq!(f.highlights("foobar foo baz"), vec![0..6, 7..10]);
    }
}
