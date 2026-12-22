//! JSON for the settings file (`config.rs`) and GitHub's answers (`update.rs`): a small reader
//! that keeps where everything is, so a mistake is reported with its line and one setting can
//! be changed without touching the rest of a file people edit by hand ([`set`]).
//!
//! It reads more than strict JSON, as VS Code's settings do: `//` and `/* */` comments, and a
//! comma after the last item. A missing comma is reported and read past; anything worse stops
//! there, keeping what came before it. What Satchel writes itself is strict JSON.

/// A value and where it is in the text (bytes `at..end`).
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub at: usize,
    pub end: usize,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<Node>),
    /// In the order written, each name once (the last of a repeated one).
    Table(Vec<Field>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    /// Where the name starts.
    pub at: usize,
    pub value: Node,
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        self.as_table()?.iter().find(|f| f.name == key).map(|f| &f.value)
    }
    pub fn is_null(&self) -> bool {
        self.kind == Kind::Null
    }
    pub fn as_bool(&self) -> Option<bool> {
        if let Kind::Bool(b) = self.kind { Some(b) } else { None }
    }
    pub fn as_str(&self) -> Option<&str> {
        if let Kind::Str(s) = &self.kind { Some(s) } else { None }
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self.kind {
            Kind::Num(n) if n >= 0.0 && n.is_finite() => Some(n as u64),
            _ => None,
        }
    }
    pub fn as_list(&self) -> Option<&[Node]> {
        if let Kind::List(v) = &self.kind { Some(v) } else { None }
    }
    /// A list whose every item is a string.
    pub fn as_strs(&self) -> Option<Vec<&str>> {
        self.as_list()?.iter().map(Node::as_str).collect()
    }
    pub fn as_table(&self) -> Option<&[Field]> {
        if let Kind::Table(v) = &self.kind { Some(v) } else { None }
    }

    /// The value as strict JSON on one line.
    pub fn write(&self) -> String {
        match &self.kind {
            Kind::Null => "null".into(),
            Kind::Bool(b) => b.to_string(),
            Kind::Num(n) if n.is_finite() => n.to_string(),
            Kind::Num(_) => "null".into(),
            Kind::Str(s) => quote(s),
            Kind::List(v) => format!("[{}]", v.iter().map(Node::write).collect::<Vec<_>>().join(", ")),
            Kind::Table(v) if v.is_empty() => "{}".into(),
            Kind::Table(v) => {
                format!("{{ {} }}", v.iter().map(|f| format!("{}: {}", quote(&f.name), f.value.write())).collect::<Vec<_>>().join(", "))
            }
        }
    }
}

/// `s` as a JSON string, quotes included.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Something wrong, and the byte it's at.
pub type Problem = (usize, String);

/// Reads `text`, with everything wrong in it. `None` when there's no value at all.
pub fn read(text: &str) -> (Option<Node>, Vec<Problem>) {
    let start = if text.starts_with('\u{feff}') { 3 } else { 0 };
    let mut p = Reader { text, i: start, problems: Vec::new(), stopped: false };
    let root = p.value(0);
    if !p.stopped {
        p.space();
        if p.i < text.len() {
            p.stop("there's something after the end");
        }
    }
    (root, p.problems)
}

/// Reads `text`, refusing anything [`read`] reports.
pub fn parse(text: &str) -> Result<Node, String> {
    match read(text) {
        (Some(root), problems) if problems.is_empty() => Ok(root),
        (_, problems) => Err(problems.into_iter().next().map_or_else(|| "empty".into(), |(_, e)| e)),
    }
}

/// `text` with setting `name` of section `section` set to `value` (JSON), everything else in it
/// as it was: comments, order, spacing and what Satchel doesn't know. A missing section or
/// setting is added at the end of where it goes. An error says what's wrong with the text;
/// nothing is guessed about a file that doesn't read.
pub fn set(text: &str, section: &str, name: &str, value: &str) -> Result<String, Problem> {
    let (root, problems) = read(text);
    if let Some(p) = problems.into_iter().next() {
        return Err(p);
    }
    let root = root.ok_or((0, "it's empty".to_string()))?;
    if root.as_table().is_none() {
        return Err((root.at, "it should be { … }".into()));
    }
    match root.get(section) {
        None => Ok(add(text, &root, section, &format!("{{\n    {}: {value}\n  }}", quote(name)), "  ")),
        Some(t) if t.as_table().is_none() => Err((t.at, format!("\"{section}\" should be {{ … }}"))),
        Some(t) => Ok(match t.get(name) {
            Some(old) => format!("{}{value}{}", &text[..old.at], &text[old.end..]),
            None => add(text, t, name, value, "    "),
        }),
    }
}

/// `text` with `name` added at the end of `table`, indented as its last item is (`indent` when it
/// has none on a line of its own).
fn add(text: &str, table: &Node, name: &str, value: &str, indent: &str) -> String {
    let field = format!("{}: {value}", quote(name));
    match table.as_table().and_then(<[Field]>::last) {
        Some(last) => {
            let line = text[..last.at].rfind('\n').map_or(0, |i| i + 1);
            let before = &text[line..last.at];
            // On a line of its own: the new one goes on the next, as far in. Else beside it.
            let gap = if line > 0 && before.trim().is_empty() { format!("\n{before}") } else { " ".into() };
            format!("{},{gap}{field}{}", &text[..last.value.end], &text[last.value.end..])
        }
        None => {
            let outer = &indent[2..];
            // Just inside the {, before any comment there is in it.
            let rest = &text[table.at + 1..];
            let close = if rest.trim_start().starts_with('}') { rest.trim_start() } else { rest };
            format!("{}\n{indent}{field}\n{outer}{close}", &text[..=table.at])
        }
    }
}

struct Reader<'a> {
    text: &'a str,
    i: usize,
    problems: Vec<Problem>,
    /// Something it can't read past: every level ends with what it has.
    stopped: bool,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.i).copied()
    }

    fn stop(&mut self, why: &str) {
        if !self.stopped {
            self.problems.push((self.i.min(self.text.len()), why.to_string()));
            self.stopped = true;
        }
    }

    /// Past spaces and comments.
    fn space(&mut self) {
        let b = self.text.as_bytes();
        loop {
            while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | b'\n')) {
                self.i += 1;
            }
            match b.get(self.i..self.i + 2) {
                Some(b"//") => self.i = self.text[self.i..].find('\n').map_or(b.len(), |n| self.i + n),
                Some(b"/*") => match self.text[self.i + 2..].find("*/") {
                    Some(n) => self.i += n + 4,
                    None => return self.stop("a comment that never ends"),
                },
                _ => return,
            }
        }
    }

    fn value(&mut self, depth: usize) -> Option<Node> {
        self.space();
        if self.stopped {
            return None;
        }
        if depth > 64 {
            self.stop("nested too deeply");
            return None;
        }
        let at = self.i;
        let kind = match self.peek() {
            None => {
                self.stop("it ends too early");
                return None;
            }
            Some(b'"') => Kind::Str(self.string()?),
            Some(b'{') => self.table(depth),
            Some(b'[') => self.list(depth),
            Some(b'-' | b'0'..=b'9') => {
                while matches!(self.peek(), Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
                    self.i += 1;
                }
                match self.text[at..self.i].parse() {
                    Ok(n) => Kind::Num(n),
                    Err(_) => {
                        self.i = at;
                        self.stop("not a number");
                        return None;
                    }
                }
            }
            Some(_) => {
                let word: &str = &self.text[at..];
                let word = &word[..word.find(|c: char| !c.is_alphanumeric()).unwrap_or(word.len())];
                let kind = match word {
                    "true" => Kind::Bool(true),
                    "false" => Kind::Bool(false),
                    "null" => Kind::Null,
                    _ => {
                        self.stop("expected a value (text goes in \"quotes\")");
                        return None;
                    }
                };
                self.i += word.len();
                kind
            }
        };
        Some(Node { at, end: self.i, kind })
    }

    /// After an item: true when another may follow, false at `close` (taken) or a stop. A missing
    /// comma is reported once and read past.
    fn more(&mut self, close: u8) -> bool {
        let after = self.i;
        self.space();
        let comma = !self.stopped && self.peek() == Some(b',');
        if comma {
            self.i += 1;
            self.space();
        }
        match self.peek() {
            _ if self.stopped => false,
            Some(c) if c == close => {
                self.i += 1;
                false
            }
            None => {
                self.stop(&format!("missing {}", close as char));
                false
            }
            Some(_) if comma => true,
            Some(b'"' | b'{' | b'[' | b'-' | b'0'..=b'9' | b'a'..=b'z') => {
                self.problems.push((after, "missing , after this".into()));
                true
            }
            Some(_) => {
                self.stop(&format!("expected , or {}", close as char));
                false
            }
        }
    }

    /// Inside a `{` or `[`: false when it's empty (its end taken).
    fn open(&mut self, close: u8) -> bool {
        self.i += 1;
        self.space();
        if !self.stopped && self.peek() == Some(close) {
            self.i += 1;
            return false;
        }
        !self.stopped
    }

    fn list(&mut self, depth: usize) -> Kind {
        let mut out = Vec::new();
        let mut on = self.open(b']');
        while on {
            let Some(v) = self.value(depth + 1) else { break };
            out.push(v);
            on = !self.stopped && self.more(b']');
        }
        Kind::List(out)
    }

    fn table(&mut self, depth: usize) -> Kind {
        let mut out: Vec<Field> = Vec::new();
        let mut on = self.open(b'}');
        while on {
            let at = self.i;
            if self.peek() != Some(b'"') {
                self.stop("expected a name in \"quotes\"");
                break;
            }
            let Some(name) = self.string() else { break };
            self.space();
            if self.peek() != Some(b':') {
                self.stop(&format!("expected : after \"{name}\""));
                break;
            }
            self.i += 1;
            let Some(value) = self.value(depth + 1) else { break };
            out.push(Field { name, at, value });
            on = !self.stopped && self.more(b'}');
        }
        // Later wins, as everywhere in the settings, and stays where it was written.
        let mut seen = std::collections::HashSet::new();
        let last: Vec<bool> = out.iter().rev().map(|f| seen.insert(f.name.clone())).collect();
        let mut keep = last.into_iter().rev();
        out.retain(|_| keep.next() == Some(true));
        Kind::Table(out)
    }

    /// The string starting here. `None` (and stopped) when it never ends or has a bad escape.
    fn string(&mut self) -> Option<String> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.i..];
            let Some(n) = rest.find(['"', '\\', '\n']) else {
                self.stop("text that never ends (missing \")");
                return None;
            };
            out.push_str(&rest[..n]);
            self.i += n;
            match self.peek() {
                Some(b'"') => {
                    self.i += 1;
                    return Some(out);
                }
                Some(b'\n') => {
                    self.stop("text that never ends (missing \")");
                    return None;
                }
                _ => match self.escape() {
                    Some(c) => out.push(c),
                    None => {
                        self.stop("a \\ that means nothing (write \\\\ for one)");
                        return None;
                    }
                },
            }
        }
    }

    /// The character the escape here stands for (half of a surrogate pair alone is "�").
    fn escape(&mut self) -> Option<char> {
        let c = *self.text.as_bytes().get(self.i + 1)?;
        let out = match c {
            b'"' | b'\\' | b'/' => c as char,
            b'b' => '\x08',
            b'f' => '\x0c',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let hex = |at: usize| u32::from_str_radix(self.text.get(at..at + 4)?, 16).ok();
                let hi = hex(self.i + 2)?;
                let low = (self.text.get(self.i + 6..self.i + 8) == Some("\\u")).then(|| hex(self.i + 8)).flatten();
                let pair = low.filter(|lo| (0xD800..0xDC00).contains(&hi) && (0xDC00..0xE000).contains(lo));
                self.i += if pair.is_some() { 12 } else { 6 };
                let code = pair.map_or(hi, |lo| 0x10000 + ((hi - 0xD800) << 10 | (lo - 0xDC00)));
                return Some(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            _ => return None,
        };
        self.i += 2;
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_comments_and_trailing_commas() {
        let text = "\u{feff}// hello\n{ \"a\": [1, -2.5e1, \"x\\n\\u00e9\\ud83d\\ude00\\\\\",], /* b */ \"b\": { \"c\": null, }, }\n";
        let n = parse(text).unwrap();
        let a = n.get("a").unwrap().as_list().unwrap();
        assert_eq!((a[0].as_u64(), a[1].kind.clone(), a[2].as_str()), (Some(1), Kind::Num(-25.0), Some("x\né😀\\")));
        assert!(n.get("b").unwrap().get("c").unwrap().is_null());
        assert_eq!(parse(&n.write()).unwrap().write(), n.write(), "what it writes, it reads");
        assert_eq!(&text[a[0].at..a[0].end], "1");
        // The last of a repeated name.
        assert_eq!(parse("{\"a\": 1, \"a\": 2}").unwrap().get("a").unwrap().as_u64(), Some(2));
    }

    #[test]
    fn a_mistake_is_placed_and_what_came_before_it_kept() {
        let line = |t: &str, at: usize| t[..at].matches('\n').count() + 1;
        let t = "{\n  \"a\": true\n  \"b\": 2,\n  \"c\": nope,\n  \"d\": 1\n}";
        let (n, p) = read(t);
        let n = n.unwrap();
        assert_eq!((n.get("a").unwrap().as_bool(), n.get("b").unwrap().as_u64()), (Some(true), Some(2)));
        assert!(n.get("c").is_none());
        assert_eq!(p.iter().map(|(at, _)| line(t, *at)).collect::<Vec<_>>(), [2, 4], "{p:?}");
        for bad in
            ["", "{", "{\"a\"", "{\"a\":", "[1", "\"abc", "\"a\\q\"", "\"\\u12", "\"\\ud8", "/* ", "{} x", "{a: 1}", "\"é\\", "--1", "é"]
        {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
        assert!(parse(&"[".repeat(100_000)).is_err(), "deep nesting is refused, not a stack overflow");
    }

    #[test]
    fn set_changes_one_setting_and_nothing_else() {
        let t = "{\n  // mine\n  \"general\": {\n    \"show_hidden\": false, // dotfiles\n    \"other\": [1,2]\n  },\n  \"keys\": {}\n}\n";
        assert_eq!(set(t, "general", "show_hidden", "true").unwrap(), t.replace("false", "true"));
        assert_eq!(set(t, "general", "x", "1").unwrap(), t.replace("[1,2]", "[1,2],\n    \"x\": 1"));
        assert_eq!(set(t, "keys", "a", "[]").unwrap(), t.replace("\"keys\": {}", "\"keys\": {\n    \"a\": []\n  }"));
        assert_eq!(set(t, "new", "a", "1").unwrap(), t.replace("\"keys\": {}", "\"keys\": {},\n  \"new\": {\n    \"a\": 1\n  }"));
        assert_eq!(set("{}", "s", "a", "1").unwrap(), "{\n  \"s\": {\n    \"a\": 1\n  }\n}");
        // Whatever the layout, what comes out reads back with the change and the rest.
        for t in [
            "{\"s\":{\"b\":2}}",
            "{ \"s\": { \"b\": 2, }, }",
            "{ // c\n}",
            "{\"s\": {\"a\": 1, \"a\": 3, \"b\": 2}}",
            "{\"s\": { /* c */ }}",
        ] {
            let out = set(t, "s", "a", "7").unwrap();
            let n = parse(&out).unwrap_or_else(|e| panic!("{t} -> {out}: {e}"));
            assert_eq!(n.get("s").unwrap().get("a").unwrap().as_u64(), Some(7), "{out}");
            assert_eq!(t.contains("\"b\""), n.get("s").unwrap().get("b").is_some(), "{out}");
        }
        // A file with a mistake, or a section that isn't one, is left alone.
        assert!(set("{\"s\": {\"a\": 1} \"t\": 2}", "s", "a", "2").is_err());
        assert!(set("{\"s\": 3}", "s", "a", "2").is_err() && set("[]", "s", "a", "2").is_err() && set("", "s", "a", "2").is_err());
    }
}
