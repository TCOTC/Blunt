mod simple;

use super::{Error, allowed, inline};
use html5ever::{QualName, local_name, ns, parse_fragment, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use std::fmt::Write;

pub fn to_markdown(source: &str) -> Result<String, Error> {
    if let Some(text) = simple::paragraphs(source) {
        return Ok(text);
    }
    Fragment::parse(source)?.to_markdown()
}

pub struct Fragment(pub(crate) Handle);

impl Fragment {
    pub fn parse(source: &str) -> Result<Self, Error> {
        let dom = parse_fragment(
            RcDom::default(),
            Default::default(),
            QualName::new(None, ns!(html), local_name!("body")),
            vec![],
            false,
        )
        .one(source);
        let mut stack = vec![(dom.document.clone(), 0)];
        while let Some((node, depth)) = stack.pop() {
            if depth > 96 {
                return Err(Error::Depth);
            }
            for child in node.children.borrow().iter() {
                stack.push((child.clone(), depth + 1));
            }
        }
        Ok(Self(dom.document))
    }

    pub fn to_markdown(&self) -> Result<String, Error> {
        let mut out = Writer::default();
        out.children(&self.0)?;
        Ok(out.finish())
    }
}

fn tag(node: &Handle) -> &str {
    match &node.data {
        NodeData::Element { name, .. } => &name.local,
        _ => "",
    }
}

fn attr(node: &Handle, key: &str) -> Option<String> {
    let NodeData::Element { attrs, .. } = &node.data else {
        return None;
    };
    attrs
        .borrow()
        .iter()
        .find(|a| &*a.name.local == key)
        .map(|a| a.value.to_string())
}

fn literal(node: &Handle, out: &mut String) {
    if let NodeData::Text { contents } = &node.data {
        out.push_str(&contents.borrow());
    } else {
        for child in node.children.borrow().iter() {
            literal(child, out);
        }
    }
}

fn ticks(s: &str, min: usize) -> usize {
    let mut longest = min - 1;
    let mut run = 0;
    for b in s.bytes() {
        if b == 96 {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest + 1
}

fn escaped(s: &str, out: &mut String, extra: &str) {
    for c in s.chars() {
        if extra.contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
}

#[derive(Default)]
struct Writer {
    text: String,
    space: bool,
    leading: bool,
    tight: bool,
    underscore: bool,
    protect_next: bool,
}

impl Writer {
    fn finish(mut self) -> String {
        while self.text.ends_with('\n') {
            self.text.pop();
        }
        if !self.text.is_empty() {
            self.text.push('\n');
        }
        self.text
    }

    fn marked(&mut self, name: &str, nested: &Self) -> Result<(), Error> {
        let delimiter = match name {
            "em" | "i" if self.underscore => "_",
            "b" | "strong" if self.underscore => "__",
            "em" | "i" => "*",
            "b" | "strong" => "**",
            _ => "~~",
        };
        if nested.text.contains("\n\n") {
            return Err(Error::Unsupported(name.to_owned()));
        }
        self.space |= nested.leading;
        if !nested.text.is_empty() {
            self.gap();
            let boundary = |c: char| delimiter.starts_with('_') || !c.is_alphanumeric();
            if nested.text.starts_with(boundary) && self.text.ends_with(char::is_alphanumeric) {
                let previous = self.text.pop().unwrap();
                write!(self.text, "&#x{:X};", previous as u32).unwrap();
            }
            self.text.push_str(delimiter);
            self.text.push_str(&nested.text);
            self.text.push_str(delimiter);
            self.protect_next = nested.text.ends_with(boundary);
        }
        self.space |= nested.space;
        Ok(())
    }

    fn inline_code(&mut self, content: &str) -> Result<(), Error> {
        if content.is_empty() {
            return Err(Error::Unsupported("code".into()));
        }
        let fence = ticks(content, 1);
        let pad = content.starts_with('`')
            || content.ends_with('`')
            || (content.starts_with(' ')
                && content.ends_with(' ')
                && !content.trim_matches(' ').is_empty());
        self.gap();
        self.text.extend(std::iter::repeat_n('`', fence));
        if pad {
            self.text.push(' ');
        }
        self.text.push_str(content);
        if pad {
            self.text.push(' ');
        }
        self.text.extend(std::iter::repeat_n('`', fence));
        Ok(())
    }

    fn semantic(&mut self, element: &inline::Element, content: &str) -> Result<(), Error> {
        if content.contains("\n\n") {
            return Err(Error::Unsupported(element.name.to_owned()));
        }
        self.gap();
        self.text.push_str(element.open);
        self.text.push_str(content);
        self.text.push_str(element.close);
        self.protect_next = false;
        Ok(())
    }

    fn link(
        &mut self,
        image: bool,
        label: &str,
        url: &str,
        title: Option<&str>,
    ) -> Result<(), Error> {
        if !allowed(url) || url.contains(['\n', '\r']) {
            return Err(Error::Destination);
        }
        self.gap();
        if !image && self.text.ends_with('!') {
            self.text.insert(self.text.len() - 1, '\\');
        }
        if image {
            self.text.push('!');
        }
        self.text.push('[');
        self.text.push_str(label);
        self.text.push_str("](<");
        pulldown_cmark_escape::escape_href(&mut self.text, url).unwrap();
        self.text.push('>');
        if let Some(title) = title.filter(|s| !s.is_empty()) {
            self.text.push_str(" \"");
            escaped(title, &mut self.text, "\\\"&");
            self.text.push('"');
        }
        self.text.push(')');
        Ok(())
    }

    fn separate(&mut self) {
        self.space = false;
        self.protect_next = false;
        if !self.text.is_empty() && !self.text.ends_with("\n\n") {
            if !self.text.ends_with('\n') {
                self.text.push('\n');
            }
            if !self.tight {
                self.text.push('\n');
            }
        }
    }

    fn gap(&mut self) {
        if self.space && !self.text.is_empty() && !self.text.ends_with('\n') {
            self.protect_next = false;
            self.text.push(' ');
        }
        self.space = false;
    }

    fn literal_run(&mut self, mut run: &str) {
        if run.is_empty() {
            return;
        }
        self.gap();
        if std::mem::take(&mut self.protect_next) {
            let c = run.chars().next().unwrap();
            if c.is_alphanumeric() {
                write!(self.text, "&#x{:X};", c as u32).unwrap();
                run = &run[c.len_utf8()..];
            }
        }
        if (self.text.is_empty() || self.text.ends_with('\n'))
            && run.starts_with(['#', '+', '-', '='])
        {
            self.text.push('\\');
        }
        if self.text.is_empty() && run.len() >= 64 {
            self.text.reserve(run.len() + 2);
        }
        self.text.push_str(run);
    }

    fn plain(&mut self, input: &str) {
        let mut start = 0;
        for (i, byte) in input.bytes().enumerate() {
            match byte {
                b' ' | b'\n' | b'\r' | b'\t' | 12 => {
                    self.literal_run(&input[start..i]);
                    self.leading |= self.text.is_empty();
                    self.space = true;
                }
                b'\\' | b'`' | b'*' | b'_' | b'[' | b']' | b'<' | b'>' | b'~' | b'&' | b'|'
                | b'.' | b')' => {
                    self.literal_run(&input[start..i]);
                    self.gap();
                    self.protect_next = false;
                    if !matches!(byte, b'.' | b')')
                        || self.text.as_bytes().last().is_some_and(u8::is_ascii_digit)
                    {
                        self.text.push('\\');
                    }
                    self.text.push(byte as char);
                }
                _ => continue,
            }
            start = i + 1;
        }
        self.literal_run(&input[start..]);
    }

    fn children(&mut self, node: &Handle) -> Result<(), Error> {
        let mut previous_list = None;
        for child in node.children.borrow().iter() {
            match &child.data {
                NodeData::Text { contents } => {
                    let contents = contents.borrow();
                    if !contents.trim().is_empty() {
                        previous_list = None;
                    }
                    self.plain(&contents);
                }
                NodeData::Element { .. } if matches!(tag(child), "ol" | "ul") => {
                    let ordered = tag(child) == "ol";
                    let alternate = previous_list == Some((ordered, false));
                    self.list(child, ordered, alternate)?;
                    previous_list = Some((ordered, alternate));
                }
                NodeData::Element { .. } => {
                    previous_list = None;
                    self.element(child)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn inner(node: &Handle) -> Result<Self, Error> {
        let mut out = Self::default();
        out.children(node)?;
        Ok(out)
    }

    fn element(&mut self, node: &Handle) -> Result<(), Error> {
        let name = tag(node);
        if let Some(element) = inline::lookup(name) {
            let inner = Self::inner(node)?;
            return self.semantic(element, &inner.text);
        }
        match name {
            "html" | "body" | "span" => self.children(node)?,
            "script" | "style" | "template" | "title" | "meta" | "link" => {}
            "p" | "div" | "section" | "main" | "article" | "header" | "footer" => {
                self.separate();
                self.children(node)?;
                self.separate();
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.separate();
                self.text
                    .push_str(&"#".repeat((name.as_bytes()[1] - b'0') as usize));
                self.text.push(' ');
                self.children(node)?;
                let stem = self.text.trim_end_matches('#');
                if self.text.len() > stem.len() && stem.ends_with(' ') {
                    self.text.insert(stem.len(), '\\');
                }
                self.separate();
            }
            "hr" => {
                self.separate();
                self.text.push_str("***");
                self.separate();
            }
            "br" => {
                self.space = false;
                self.text.push_str("\\\n");
            }
            "em" | "i" | "strong" | "b" | "s" | "del" | "strike" => {
                let mut nested = Self {
                    underscore: !self.underscore,
                    ..Self::default()
                };
                nested.children(node)?;
                self.marked(name, &nested)?;
            }
            "code" => {
                let mut content = String::new();
                literal(node, &mut content);
                self.inline_code(&content)?;
            }
            "pre" => {
                let mut content = String::new();
                literal(node, &mut content);
                let fence = "`".repeat(ticks(&content, 3));
                let class = node
                    .children
                    .borrow()
                    .iter()
                    .find(|c| tag(c) == "code")
                    .and_then(|c| attr(c, "class"))
                    .unwrap_or_default();
                let lang = class
                    .split_ascii_whitespace()
                    .find_map(|s| s.strip_prefix("language-"))
                    .filter(|s| !s.contains('`'))
                    .unwrap_or_default();
                self.separate();
                writeln!(self.text, "{fence}{lang}").unwrap();
                self.text.push_str(&content);
                if !content.is_empty() && !content.ends_with('\n') {
                    self.text.push('\n');
                }
                self.text.push_str(&fence);
                self.separate();
            }
            "a" | "img" => {
                let image = name == "img";
                let Some(url) = attr(node, if image { "src" } else { "href" }) else {
                    return self.children(node);
                };
                let label = if image {
                    let mut text = String::new();
                    escaped(
                        &attr(node, "alt").unwrap_or_default(),
                        &mut text,
                        "\\[]`*_&<>~",
                    );
                    text
                } else {
                    Self::inner(node)?.text
                };
                self.link(image, &label, &url, attr(node, "title").as_deref())?;
            }
            "blockquote" => {
                self.separate();
                let inner = Self::inner(node)?;
                for line in inner.text.trim_end_matches('\n').split('\n') {
                    self.text.push('>');
                    if !line.is_empty() {
                        self.text.push(' ');
                        self.text.push_str(line);
                    }
                    self.text.push('\n');
                }
                self.separate();
            }
            "table" => self.table(node)?,
            _ => return Err(Error::Unsupported(name.to_owned())),
        }
        Ok(())
    }

    fn list(&mut self, node: &Handle, ordered: bool, alternate: bool) -> Result<(), Error> {
        self.separate();
        let mut number = attr(node, "start")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(1);
        let children = node.children.borrow();
        let loose = children
            .iter()
            .any(|c| c.children.borrow().iter().any(|n| tag(n) == "p"));
        for child in children.iter().filter(|c| tag(c) == "li") {
            let marker = if ordered {
                let suffix = if alternate { ')' } else { '.' };
                let s = format!("{number}{suffix} ");
                number = number.saturating_add(1);
                s
            } else if alternate {
                "+ ".into()
            } else {
                "- ".into()
            };
            let indent = " ".repeat(marker.len());
            self.text.push_str(&marker);
            let mut inner = Self {
                tight: !loose,
                ..Self::default()
            };
            inner.children(child)?;
            let mut lines = inner.text.trim_end_matches('\n').split('\n');
            self.text.push_str(lines.next().unwrap_or_default());
            self.text.push('\n');
            for line in lines {
                if !line.is_empty() {
                    self.text.push_str(&indent);
                }
                self.text.push_str(line);
                self.text.push('\n');
            }
            if loose {
                self.text.push('\n');
            }
        }
        self.separate();
        Ok(())
    }

    fn table(&mut self, node: &Handle) -> Result<(), Error> {
        self.separate();
        let mut columns = 0;
        for group in node.children.borrow().iter().filter(|n| !tag(n).is_empty()) {
            if !matches!(tag(group), "thead" | "tbody") {
                return Err(Error::Unsupported(tag(group).to_owned()));
            }
            for row in group.children.borrow().iter().filter(|n| tag(n) == "tr") {
                let header = columns == 0;
                let mut width = 0;
                let mut alignments = String::from("|");
                self.text.push('|');
                for cell in row.children.borrow().iter().filter(|n| !tag(n).is_empty()) {
                    if tag(cell) != if header { "th" } else { "td" }
                        || attr(cell, "colspan").is_some()
                        || attr(cell, "rowspan").is_some()
                    {
                        return Err(Error::Unsupported(tag(cell).to_owned()));
                    }
                    let value = Self::inner(cell)?.text;
                    if value.contains('\n') {
                        return Err(Error::Unsupported(tag(cell).to_owned()));
                    }
                    self.text.push(' ');
                    let mut slash = false;
                    for c in value.chars() {
                        if c == '|' && !slash {
                            self.text.push('\\');
                        }
                        self.text.push(c);
                        slash = c == '\\' && !slash;
                    }
                    self.text.push_str(" |");
                    width += 1;
                    if header {
                        let style = attr(cell, "style").unwrap_or_default();
                        let align = attr(cell, "align");
                        let direction = style
                            .split(';')
                            .filter_map(|s| s.split_once(':'))
                            .find(|(key, _)| key.trim().eq_ignore_ascii_case("text-align"))
                            .map(|(_, v)| v.trim())
                            .or(align.as_deref())
                            .unwrap_or_default();
                        alignments.push_str(match direction {
                            "left" => " :--- |",
                            "center" => " :---: |",
                            "right" => " ---: |",
                            _ => " --- |",
                        });
                    }
                }
                self.text.push('\n');
                if header {
                    columns = width;
                    self.text.push_str(&alignments);
                    self.text.push('\n');
                }
                if width == 0 || width != columns {
                    return Err(Error::Unsupported("tr".into()));
                }
            }
        }
        if columns == 0 {
            return Err(Error::Unsupported("table".into()));
        }
        self.separate();
        Ok(())
    }
}
