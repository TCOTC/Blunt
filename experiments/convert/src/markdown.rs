mod simple;

use super::{Error, allowed, inline};
use html5ever::{QualName, local_name, ns, parse_fragment, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use std::borrow::Cow;
use std::fmt::Write;

pub fn to_markdown(source: &str) -> Result<String, Error> {
    if let Some(text) = simple::blocks(source) {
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
        out.children(&self.0, true)?;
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

const LAST_ORDERED_MARKER: u32 = 999_999_999;

fn ordered_start(node: &Handle) -> Result<u32, Error> {
    let Some(start) = attr(node, "start") else {
        return Ok(1);
    };
    ordered_number(&start)
}

fn ordered_number(start: &str) -> Result<u32, Error> {
    let start = start.trim_ascii();
    let digits = start.strip_prefix(['+', '-']).unwrap_or(start);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(1);
    }
    let number = digits
        .parse::<u32>()
        .map_err(|_| Error::Unsupported("ol".into()))?;
    if number > LAST_ORDERED_MARKER || number != 0 && start.starts_with('-') {
        return Err(Error::Unsupported("ol".into()));
    }
    Ok(number)
}

fn block_wrapper(name: &str) -> bool {
    matches!(
        name,
        "div" | "section" | "main" | "article" | "header" | "footer"
    )
}

fn transparent(node: &Handle) -> bool {
    let NodeData::Element { name, attrs, .. } = &node.data else {
        return false;
    };
    let key = match &*name.local {
        "a" => "href",
        "img" => "src",
        name => return name == "span" || block_wrapper(name),
    };
    !attrs.borrow().iter().any(|a| &*a.name.local == key)
}

fn visible_child(node: &Handle) -> bool {
    match &node.data {
        NodeData::Text { contents } => !contents.borrow().trim_ascii().is_empty(),
        NodeData::Element { .. } if transparent(node) || tag(node) == "p" => {
            node.children.borrow().iter().any(visible_child)
        }
        NodeData::Element { .. } if matches!(tag(node), "ol" | "ul") => node
            .children
            .borrow()
            .iter()
            .any(|child| tag(child) == "li"),
        NodeData::Element { .. } => !hidden(tag(node)),
        _ => false,
    }
}

fn interrupts_paragraph(list: &Handle) -> bool {
    if tag(list) == "ol" && ordered_start(list) != Ok(1) {
        return false;
    }
    list.children
        .borrow()
        .iter()
        .find(|child| tag(child) == "li")
        .is_some_and(|item| item.children.borrow().iter().any(visible_child))
}

fn is_heading(name: &str) -> bool {
    matches!(name.as_bytes(), [b'h', b'1'..=b'6'])
}

fn standalone_block(name: &str) -> bool {
    matches!(name, "hr" | "pre") || is_heading(name)
}

fn inline_content(node: &Handle) -> bool {
    let name = tag(node);
    !transparent(node)
        && !matches!(name, "ol" | "ul" | "blockquote" | "table" | "p")
        && !standalone_block(name)
        && visible_child(node)
}

fn last_visible_child(node: &Handle) -> Option<Handle> {
    node.children.borrow().iter().rev().find_map(|child| {
        if transparent(child) || tag(child) == "p" {
            last_visible_child(child)
        } else {
            visible_child(child).then(|| child.clone())
        }
    })
}

fn accepts_lazy_line(node: &Handle) -> bool {
    let name = tag(node);
    if matches!(name, "ol" | "ul") {
        return node
            .children
            .borrow()
            .iter()
            .rev()
            .find(|child| tag(child) == "li")
            .is_some_and(accepts_lazy_line);
    }
    if transparent(node) || matches!(name, "p" | "li" | "blockquote") {
        return last_visible_child(node).is_some_and(|last| accepts_lazy_line(&last));
    }
    visible_child(node) && name != "table" && !standalone_block(name)
}

#[derive(Default)]
struct ItemFlow {
    previous: Option<Handle>,
    block_boundary: bool,
}

fn needs_blank_line(item: &Handle, flow: &mut ItemFlow) -> bool {
    for child in item.children.borrow().iter() {
        let name = tag(child);
        if transparent(child) {
            let block = block_wrapper(name);
            flow.block_boundary |= block;
            if needs_blank_line(child, flow) {
                return true;
            }
            flow.block_boundary |= block;
            continue;
        }
        if name == "p" {
            if visible_child(child) || flow.previous.as_ref().is_some_and(inline_content) {
                return true;
            }
            continue;
        }
        if !visible_child(child) {
            continue;
        }
        let boundary = std::mem::take(&mut flow.block_boundary);
        let Some(before) = flow.previous.replace(child.clone()) else {
            continue;
        };
        let separate = match (tag(&before), name) {
            ("blockquote", "blockquote") => true,
            ("blockquote" | "ol" | "ul", "ol" | "ul") => false,
            (_, next) if next == "blockquote" || standalone_block(next) => false,
            ("blockquote", _) => last_visible_child(&before)
                .is_some_and(|last| matches!(tag(&last), "ol" | "ul") && accepts_lazy_line(&last)),
            ("ol" | "ul", _) => accepts_lazy_line(&before),
            (_, "ol" | "ul") => accepts_lazy_line(&before) && !interrupts_paragraph(child),
            ("table", _) => true,
            _ => boundary && inline_content(&before) && inline_content(child),
        };
        if separate {
            return true;
        }
    }
    false
}

fn literal(node: &Handle, out: &mut String) -> Result<(), Error> {
    match &node.data {
        NodeData::Text { contents } => out.push_str(&contents.borrow()),
        NodeData::Element { .. } if hidden(tag(node)) => {}
        NodeData::Element { .. } if tag(node) == "br" => out.push('\n'),
        NodeData::Element { .. } if tag(node) == "img" && !transparent(node) => {
            return Err(Error::Unsupported("img".into()));
        }
        _ => {
            for child in node.children.borrow().iter() {
                literal(child, out)?;
            }
        }
    }
    Ok(())
}

fn hidden(name: &str) -> bool {
    matches!(
        name,
        "script" | "style" | "template" | "title" | "meta" | "link"
    )
}

fn word_neighbor(c: char) -> bool {
    !c.is_ascii_punctuation() && !c.is_whitespace()
}

fn punctuation(c: char) -> bool {
    !c.is_alphanumeric() || matches!(c, '\u{24b6}'..='\u{24e9}' | '\u{1f130}'..='\u{1f189}')
}

fn normalize_newlines(s: &str) -> Cow<'_, str> {
    if s.contains('\r') {
        Cow::Owned(s.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(s)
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

fn escaped(s: &str, out: &mut String, extra: &str, in_table: bool) {
    for c in normalize_newlines(s).chars() {
        if c == '\n' || in_table && c == '|' {
            write!(out, "&#{};", c as u32).unwrap();
            continue;
        }
        if extra.contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
}

fn code_text(content: &str, out: &mut String) {
    out.push_str("<code>");
    for c in normalize_newlines(content).chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\n' | '\r' | '`' | '\\' | '*' | '_' | '~' | '[' | ']' | '|' => {
                write!(out, "&#{};", c as u32).unwrap();
            }
            _ => out.push(c),
        }
    }
    out.push_str("</code>");
}

struct List {
    start: usize,
    number: Option<u32>,
    alternate: bool,
}

#[derive(Default)]
struct Table {
    columns: usize,
    width: usize,
    alignments: String,
}

impl Table {
    fn tag(&self) -> &'static str {
        if self.columns == 0 { "th" } else { "td" }
    }

    fn cell(&mut self, out: &mut String, value: &str) -> Result<(), Error> {
        if value.contains('\n') {
            return Err(Error::Unsupported(self.tag().to_owned()));
        }
        if self.width == 0 {
            out.push('|');
        }
        out.push(' ');
        let mut slash = false;
        for c in value.chars() {
            if c == '|' && !slash {
                out.push('\\');
            }
            out.push(c);
            slash = c == '\\' && !slash;
        }
        out.push_str(" |");
        self.width += 1;
        Ok(())
    }

    fn align(&mut self, direction: &str) {
        self.alignments.push_str(match direction {
            "left" => " :--- |",
            "center" => " :---: |",
            "right" => " ---: |",
            _ => " --- |",
        });
    }

    fn end_row(&mut self, out: &mut String) -> Result<(), Error> {
        if self.width == 0 || self.columns != 0 && self.width != self.columns {
            return Err(Error::Unsupported("tr".into()));
        }
        out.push('\n');
        if self.columns == 0 {
            self.columns = self.width;
            out.push('|');
            out.push_str(&self.alignments);
            out.push('\n');
            self.alignments = String::new();
        }
        self.width = 0;
        Ok(())
    }
}

#[derive(PartialEq)]
enum BlockEnd {
    List(bool),
    LazyQuote,
}

#[derive(Default)]
struct Writer {
    text: String,
    last_block: Option<(usize, BlockEnd)>,
    space: bool,
    leading: bool,
    tight: bool,
    underscore: bool,
    protect_next: bool,
    in_table: bool,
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

    fn start_style(&mut self, parent: &Self, tag: &inline::Element) {
        self.in_table = parent.in_table;
        self.underscore = !tag.preserve && !parent.underscore;
    }

    fn style(&mut self, name: &str, tag: &inline::Element, nested: &Self) -> Result<(), Error> {
        if nested.text.contains('\n') {
            return Err(Error::Unsupported(name.to_owned()));
        }
        if tag.preserve {
            self.gap();
            self.text.push_str(tag.open);
            self.append_inline(nested);
            self.text.push_str(tag.close);
            self.protect_next = false;
            return Ok(());
        }
        let (primary, alternate) = match tag.name {
            "em" => ("*", "_"),
            "strong" => ("**", "__"),
            _ => ("~~", "~~"),
        };
        if !nested.text.is_empty() && nested.leading {
            self.leading |= self.text.is_empty();
            self.space = true;
        }
        self.gap();
        let delimiters = if self.underscore {
            [alternate, primary]
        } else {
            [primary, alternate]
        };
        let delimiter = delimiters.into_iter().find(|d| {
            let marker = d.as_bytes()[0] as char;
            !self.text.ends_with(marker) && !nested.text.contains(marker)
        });
        if let Some(delimiter) = delimiter
            && !nested.text.is_empty()
            && !nested.text.starts_with(char::is_whitespace)
            && !nested.text.ends_with(char::is_whitespace)
        {
            let boundary = |c: char| delimiter.starts_with('_') || punctuation(c);
            if nested.text.starts_with(boundary) && self.text.ends_with(word_neighbor) {
                let previous = self.text.pop().unwrap();
                write!(self.text, "&#x{:X};", previous as u32).unwrap();
            }
            self.text.push_str(delimiter);
            self.text.push_str(&nested.text);
            self.text.push_str(delimiter);
            self.protect_next = nested.text.ends_with(boundary);
        } else {
            self.text.push_str(tag.open);
            if nested.text.is_empty() && nested.leading {
                self.text.push(' ');
            }
            self.text.push_str(&nested.text);
            self.text.push_str(tag.close);
            self.protect_next = false;
        }
        self.space = nested.trailing_space();
        Ok(())
    }

    fn inline_code(&mut self, content: &str) {
        self.gap();
        self.protect_next = false;
        if content.is_empty()
            || self.text.ends_with('`')
            || content.contains(['\n', '\r'])
            || content.contains('<') && content.contains('>')
            || self.in_table && content.contains("\\|")
        {
            code_text(content, &mut self.text);
            return;
        }
        let fence = ticks(content, 1);
        let pad = content.starts_with('`')
            || content.ends_with('`')
            || (content.starts_with(' ')
                && content.ends_with(' ')
                && !content.trim_matches(' ').is_empty());
        self.text.extend(std::iter::repeat_n('`', fence));
        if pad {
            self.text.push(' ');
        }
        self.text.push_str(content);
        if pad {
            self.text.push(' ');
        }
        self.text.extend(std::iter::repeat_n('`', fence));
    }

    fn trailing_space(&self) -> bool {
        self.space
            && !self.text.is_empty()
            && !self.text.ends_with('\n')
            && !self.text.ends_with("<br>")
    }

    fn append_inline(&mut self, nested: &Self) {
        if nested.leading {
            self.text.push(' ');
        }
        self.text.push_str(&nested.text);
        if nested.trailing_space() {
            self.text.push(' ');
        }
    }

    fn link(
        &mut self,
        image: bool,
        label: &Self,
        url: &str,
        title: Option<&str>,
    ) -> Result<(), Error> {
        if url.contains(['\n', '\r']) {
            return Err(Error::Destination);
        }
        let url = url.trim_ascii();
        if !allowed(url) {
            return Err(Error::Destination);
        }
        if label.text.contains('\n') {
            return Err(Error::Unsupported("a".into()));
        }
        self.gap();
        self.protect_next = false;
        if !image && self.text.ends_with('!') {
            self.text.insert(self.text.len() - 1, '\\');
        }
        if image {
            self.text.push('!');
        }
        self.text.push('[');
        self.append_inline(label);
        self.text.push_str("](<");
        crate::address::markdown(&mut self.text, url);
        self.text.push('>');
        if let Some(title) = title.filter(|s| !s.is_empty()) {
            self.text.push_str(" \"");
            escaped(title, &mut self.text, "\\\"&", self.in_table);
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
        if self.trailing_space() {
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
            if word_neighbor(c) {
                write!(self.text, "&#x{:X};", c as u32).unwrap();
                run = &run[c.len_utf8()..];
            }
        }
        if (self.text.is_empty() || self.text.ends_with('\n'))
            && run.starts_with(['#', '+', '-', '='])
        {
            self.text.push('\\');
        }
        if self.text.is_empty() {
            if run.len() >= 64 {
                self.text.reserve(run.len() + 2);
            } else if self.text.capacity() == 0 && run.len() > 8 {
                self.text.reserve(run.len().next_power_of_two());
            }
        }
        self.text.push_str(run);
    }

    fn plain(&mut self, input: &str) {
        const SPECIAL: [bool; 256] = {
            let mut table = [false; 256];
            let mut i = 0;
            while i < 128 {
                let b = i as u8;
                table[i] = b.is_ascii_whitespace()
                    || matches!(
                        b,
                        11 | b'\\'
                            | b'`'
                            | b'*'
                            | b'_'
                            | b'['
                            | b']'
                            | b'<'
                            | b'>'
                            | b'~'
                            | b'&'
                            | b'|'
                            | b'.'
                            | b')'
                    );
                i += 1;
            }
            table
        };

        let bytes = input.as_bytes();
        let mut start = 0;
        let mut i = 0;
        while let Some(&byte) = bytes.get(i) {
            let at = i;
            i += 1;
            if !SPECIAL[byte as usize]
                || byte == b' ' && start < at && bytes.get(i).is_some_and(|&b| b > b' ')
            {
                continue;
            }
            self.literal_run(&input[start..at]);
            if byte.is_ascii_whitespace() {
                self.leading |= self.text.is_empty();
                self.space = true;
                while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                    i += 1;
                }
            } else {
                self.gap();
                self.protect_next = false;
                if byte == 11 {
                    self.text.push_str("&#11;");
                } else {
                    if !matches!(byte, b'.' | b')')
                        || self.text.as_bytes().last().is_some_and(u8::is_ascii_digit)
                    {
                        self.text.push('\\');
                    }
                    self.text.push(byte as char);
                }
            }
            start = i;
        }
        self.literal_run(&input[start..]);
    }

    fn children(&mut self, node: &Handle, multiline: bool) -> Result<(), Error> {
        let children = node.children.borrow();
        for (index, child) in children.iter().enumerate() {
            if self.tight
                && self.last_block == Some((self.text.len(), BlockEnd::LazyQuote))
                && (tag(child) == "table" || inline_content(child))
            {
                self.text.push_str(">\n");
            }
            match &child.data {
                NodeData::Text { contents } => self.plain(&contents.borrow()),
                NodeData::Element { .. } if tag(child) == "br" => {
                    let next = children.get(index + 1).and_then(|n| match &n.data {
                        NodeData::Text { contents } => Some(contents.borrow()),
                        _ => None,
                    });
                    self.line_break(multiline, next.as_deref().map_or("", |s| s));
                }
                NodeData::Element { .. } => self.element(child, multiline)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn inner(&self, node: &Handle, multiline: bool) -> Result<Self, Error> {
        let mut out = Self {
            in_table: self.in_table || matches!(tag(node), "th" | "td"),
            ..Self::default()
        };
        out.children(node, multiline)?;
        Ok(out)
    }

    fn line_break(&mut self, multiline: bool, next: &str) {
        let followed_by_text = multiline && !next.trim_ascii().is_empty();
        self.space = false;
        self.protect_next = false;
        self.text
            .push_str(if followed_by_text { "\\\n" } else { "<br>" });
    }

    fn image_label(&mut self, alt: &str, in_table: bool) {
        escaped(alt, &mut self.text, "\\[]`*_&<>~", in_table);
    }

    fn rule(&mut self) {
        self.separate();
        self.text.push_str("***");
        self.separate();
    }

    fn heading(&mut self, name: &str, content: &str) {
        let level = (name.as_bytes()[1] - b'0') as usize;
        self.separate();
        self.text.extend(std::iter::repeat_n('#', level));
        if !content.is_empty() {
            self.text.push(' ');
            self.text.push_str(content);
        }
        let stem = self.text.trim_end_matches('#');
        if self.text.len() > stem.len() && stem.ends_with(' ') {
            self.text.insert(stem.len(), '\\');
        }
        self.separate();
    }

    fn quote(&mut self, content: &str) {
        self.separate();
        for line in content.trim_end_matches('\n').split('\n') {
            self.text.push('>');
            if !line.is_empty() {
                self.text.push(' ');
                self.text.push_str(line);
            }
            self.text.push('\n');
        }
        self.separate();
    }

    fn code_block(&mut self, content: &str, class: &str) {
        let content = normalize_newlines(content);
        let width = ticks(&content, 3);
        let lang = class
            .split_ascii_whitespace()
            .filter_map(|s| s.strip_prefix("language-"))
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        self.separate();
        let start = self.text.len();
        self.text.extend(std::iter::repeat_n('`', width));
        for c in lang.chars() {
            match c {
                '\x0b' => self.text.push_str("&#11;"),
                '`' => self.text.push_str("&#96;"),
                '&' => self.text.push_str("&amp;"),
                '\\' => self.text.push_str("\\\\"),
                _ => self.text.push(c),
            }
        }
        self.text.push('\n');
        self.text.push_str(&content);
        if !content.is_empty() && !content.ends_with('\n') {
            self.text.push('\n');
        }
        self.text.extend_from_within(start..start + width);
        self.separate();
    }

    fn begin_list(&mut self, number: Option<u32>) -> List {
        self.separate();
        let start = self.text.len();
        List {
            start,
            number,
            alternate: self.last_block == Some((start, BlockEnd::List(number.is_some()))),
        }
    }

    fn end_list(&mut self, list: List) {
        self.separate();
        let end = self.text.len();
        if end != list.start {
            self.last_block =
                (!list.alternate).then_some((end, BlockEnd::List(list.number.is_some())));
        }
    }

    fn list_item(&mut self, list: &mut List, loose: bool, text: &str) {
        let start = self.text.len();
        if let Some(value) = &mut list.number {
            let suffix = if list.alternate { ')' } else { '.' };
            write!(self.text, "{value}{suffix} ").unwrap();
            *value = (*value + 1).min(LAST_ORDERED_MARKER);
        } else {
            self.text.push_str(if list.alternate { "+ " } else { "- " });
        }
        let indent = self.text.len() - start;
        let mut lines = text.trim_end_matches('\n').split('\n');
        let first = lines.next().unwrap_or_default();
        if first == "- - " && list.number.is_none() && !list.alternate {
            self.text.push_str("- \n    - ");
        } else {
            self.text.push_str(first);
        }
        self.text.push('\n');
        for line in lines {
            if !line.is_empty() {
                self.text.extend(std::iter::repeat_n(' ', indent));
                self.text.push_str(line);
            }
            self.text.push('\n');
        }
        if loose {
            self.text.push('\n');
        }
    }

    fn element(&mut self, node: &Handle, multiline: bool) -> Result<(), Error> {
        let name = tag(node);
        match name {
            "html" | "body" | "span" => self.children(node, multiline)?,
            tag if hidden(tag) => {}
            name if name == "p" || block_wrapper(name) => {
                self.separate();
                self.children(node, multiline)?;
                self.separate();
            }
            name if is_heading(name) => self.heading(name, &self.inner(node, false)?.text),
            "hr" => self.rule(),
            "code" => {
                let mut content = String::new();
                literal(node, &mut content)?;
                self.inline_code(&content);
            }
            "pre" => {
                let mut content = String::new();
                literal(node, &mut content)?;
                let class = node
                    .children
                    .borrow()
                    .iter()
                    .find(|c| tag(c) == "code")
                    .and_then(|c| attr(c, "class"))
                    .unwrap_or_default();
                self.code_block(&content, &class);
            }
            "a" | "img" => {
                let image = name == "img";
                let Some(url) = attr(node, if image { "src" } else { "href" }) else {
                    return self.children(node, multiline);
                };
                let label = if image {
                    let mut label = Self::default();
                    label.image_label(&attr(node, "alt").unwrap_or_default(), self.in_table);
                    label
                } else {
                    self.inner(node, false)?
                };
                self.link(image, &label, &url, attr(node, "title").as_deref())?;
            }
            "ol" | "ul" => self.list(node, multiline)?,
            "blockquote" => {
                self.quote(&self.inner(node, multiline)?.text);
                if self.tight && accepts_lazy_line(node) {
                    self.last_block = Some((self.text.len(), BlockEnd::LazyQuote));
                }
            }
            "table" => self.table(node)?,
            _ => {
                let canonical = match name {
                    "i" => "em",
                    "b" => "strong",
                    "s" | "strike" => "del",
                    _ => name,
                };
                let element =
                    inline::lookup(canonical).ok_or_else(|| Error::Unsupported(name.to_owned()))?;
                let mut nested = Self::default();
                nested.start_style(self, element);
                nested.children(node, false)?;
                self.style(name, element, &nested)?;
            }
        }
        Ok(())
    }

    fn list(&mut self, node: &Handle, multiline: bool) -> Result<(), Error> {
        let number = if tag(node) == "ol" {
            Some(ordered_start(node)?)
        } else {
            None
        };
        let mut list = self.begin_list(number);
        let children = node.children.borrow();
        let items = children.iter().filter(|child| tag(child) == "li");
        let loose = items
            .clone()
            .any(|item| needs_blank_line(item, &mut ItemFlow::default()));
        for child in items {
            let mut inner = Self {
                tight: !loose,
                ..Self::default()
            };
            inner.children(child, multiline)?;
            self.list_item(&mut list, loose, &inner.text);
        }
        self.end_list(list);
        Ok(())
    }

    fn table(&mut self, node: &Handle) -> Result<(), Error> {
        self.separate();
        let mut table = Table::default();
        for group in node.children.borrow().iter().filter(|n| !tag(n).is_empty()) {
            if !matches!(tag(group), "thead" | "tbody") {
                return Err(Error::Unsupported(tag(group).to_owned()));
            }
            for row in group.children.borrow().iter().filter(|n| tag(n) == "tr") {
                for cell in row.children.borrow().iter().filter(|n| !tag(n).is_empty()) {
                    if tag(cell) != table.tag()
                        || attr(cell, "colspan").is_some()
                        || attr(cell, "rowspan").is_some()
                    {
                        return Err(Error::Unsupported(tag(cell).to_owned()));
                    }
                    let value = self.inner(cell, false)?.text;
                    table.cell(&mut self.text, &value)?;
                    if table.columns == 0 {
                        let style = attr(cell, "style").unwrap_or_default();
                        let align = attr(cell, "align");
                        let direction = style
                            .split(';')
                            .filter_map(|s| s.split_once(':'))
                            .find(|(key, _)| key.trim().eq_ignore_ascii_case("text-align"))
                            .map(|(_, v)| v.trim())
                            .or(align.as_deref())
                            .unwrap_or_default();
                        table.align(direction);
                    }
                }
                table.end_row(&mut self.text)?;
            }
        }
        if table.columns == 0 {
            return Err(Error::Unsupported("table".into()));
        }
        self.separate();
        Ok(())
    }
}
