use std::ops::Range;

mod elements;
use elements::{citation, math_element, math_parenthesized};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualKind {
    Text,
    Syntax,
    Atomic,
    Protected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualEditError {
    InvalidRange,
    PartialAtomic,
    MixedSyntax,
    Protected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualStyle {
    Heading(u8),
    Bold,
    Italic,
    Underline,
    Monospace,
    Citation,
    Math,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualSpan {
    /// UTF-8 byte range in the original source.
    pub source: Range<usize>,
    /// Character range in the projected text.
    pub visible: Range<usize>,
    pub kind: VisualKind,
    pub styles: Vec<VisualStyle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualDocument {
    source: String,
    text: String,
    spans: Vec<VisualSpan>,
}

impl VisualDocument {
    pub fn parse(body: &str) -> Self {
        Self::parse_with_preamble("", body)
    }

    pub fn parse_with_preamble(preamble: &str, body: &str) -> Self {
        Self::parse_with_preamble_and_labels(preamble, body, &|_| None)
    }

    pub fn parse_with_labels(body: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Self {
        Self::parse_with_preamble_and_labels("", body, resolve)
    }

    pub fn parse_with_preamble_and_labels(
        preamble: &str,
        body: &str,
        resolve: &dyn Fn(&str) -> Option<String>,
    ) -> Self {
        Self::parse_with_display_labels(preamble, body, resolve, ("Abstract", "Keywords"))
    }

    pub fn parse_with_display_labels(
        preamble: &str,
        body: &str,
        resolve: &dyn Fn(&str) -> Option<String>,
        labels: (&str, &str),
    ) -> Self {
        let mut parser = Parser {
            source: body,
            title: simple_title(preamble),
            resolve,
            labels,
            text: String::new(),
            spans: Vec::new(),
            characters: 0,
        };
        parser.project(0..body.len(), &[], 0);
        Self {
            source: body.to_owned(),
            text: parser.text,
            spans: parser.spans,
        }
    }

    /// Accept exactly one complete citation or math expression for the element editor.
    pub fn is_editable_element(source: &str) -> bool {
        let document = Self::parse(source);
        document.spans.len() == 1
            && document.spans[0].source == (0..source.len())
            && document.spans[0].kind == VisualKind::Atomic
            && document.spans[0]
                .styles
                .iter()
                .any(|style| matches!(style, VisualStyle::Citation | VisualStyle::Math))
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn spans(&self) -> &[VisualSpan] {
        &self.spans
    }

    /// Map a projected character position to a UTF-8 source boundary.
    pub fn source_offset_at(&self, position: usize) -> Option<usize> {
        (position <= self.text.chars().count()).then(|| self.insertion_offset(position))
    }

    /// Map a UTF-8 source boundary to a projected character position.
    pub fn visible_offset_at(&self, position: usize) -> Option<usize> {
        if position > self.source.len() || !self.source.is_char_boundary(position) {
            return None;
        }
        for span in &self.spans {
            if position < span.source.end {
                if span.visible.is_empty() || position <= span.source.start {
                    return Some(span.visible.start);
                }
                return Some(
                    if matches!(span.kind, VisualKind::Atomic | VisualKind::Protected) {
                        span.visible.end
                    } else {
                        span.visible.start
                            + self.source[span.source.start..position].chars().count()
                    },
                );
            }
        }
        Some(self.text.chars().count())
    }

    /// Replace a character range in the projection, preserving hidden source syntax.
    pub fn replace(&self, range: Range<usize>, text: &str) -> Result<String, VisualEditError> {
        self.replace_inner(range, text, false)
    }

    /// Replace a projected range with an explicit LaTeX command from an editor action.
    pub fn replace_latex(
        &self,
        range: Range<usize>,
        text: &str,
    ) -> Result<String, VisualEditError> {
        self.replace_inner(range, text, true)
    }

    fn replace_inner(
        &self,
        range: Range<usize>,
        text: &str,
        raw: bool,
    ) -> Result<String, VisualEditError> {
        if range.start > range.end || range.end > self.text.chars().count() {
            return Err(VisualEditError::InvalidRange);
        }

        if range.is_empty() {
            let position = range.start;
            for span in &self.spans {
                if span.visible.start < position && position < span.visible.end {
                    if span.kind == VisualKind::Protected {
                        return Err(VisualEditError::Protected);
                    }
                    if span.kind == VisualKind::Atomic {
                        return Err(VisualEditError::PartialAtomic);
                    }
                    if span.kind == VisualKind::Syntax {
                        let offset = self.source_offset(span, position);
                        let mut source = self.source.clone();
                        source.insert_str(offset, text);
                        return Ok(source);
                    }
                }
            }
            let offset = self.insertion_offset(position);
            let mut source = self.source.clone();
            source.insert_str(
                offset,
                &if raw {
                    text.to_owned()
                } else {
                    escape_text(text)
                },
            );
            return Ok(source);
        }

        let spans: Vec<_> = self
            .spans
            .iter()
            .filter(|span| {
                !span.visible.is_empty()
                    && span.visible.start < range.end
                    && range.start < span.visible.end
            })
            .collect();
        if spans.iter().all(|span| span.kind == VisualKind::Protected) {
            return Err(VisualEditError::Protected);
        }
        if spans.iter().any(|span| {
            span.kind == VisualKind::Atomic
                && (range.start > span.visible.start || range.end < span.visible.end)
        }) {
            return Err(VisualEditError::PartialAtomic);
        }
        if spans.iter().any(|span| span.kind == VisualKind::Syntax) && spans.len() == 1 {
            let span = spans[0];
            let start = self.source_offset(span, range.start);
            let end = self.source_offset(span, range.end);
            let mut source = self.source.clone();
            source.replace_range(start..end, text);
            return Ok(source);
        }
        if spans.iter().any(|span| {
            span.kind == VisualKind::Syntax
                && (range.start > span.visible.start || range.end < span.visible.end)
        }) {
            return Err(VisualEditError::MixedSyntax);
        }

        let mut ranges = Vec::with_capacity(spans.len());
        for span in spans {
            if span.kind == VisualKind::Protected {
                continue;
            }
            if span.kind == VisualKind::Atomic {
                ranges.push(span.source.clone());
            } else {
                let start = range.start.max(span.visible.start);
                let end = range.end.min(span.visible.end);
                ranges.push(self.source_offset(span, start)..self.source_offset(span, end));
            }
        }
        let Some(start) = ranges.first().map(|range| range.start) else {
            return Err(VisualEditError::InvalidRange);
        };
        let mut source = self.source.clone();
        for range in ranges.into_iter().rev() {
            source.replace_range(range, "");
        }
        source.insert_str(
            start,
            &if raw {
                text.to_owned()
            } else {
                escape_text(text)
            },
        );
        Ok(source)
    }

    fn source_offset(&self, span: &VisualSpan, position: usize) -> usize {
        if matches!(span.kind, VisualKind::Atomic | VisualKind::Protected) {
            return if position == span.visible.start {
                span.source.start
            } else {
                span.source.end
            };
        }
        let offset = position - span.visible.start;
        let source = &self.source[span.source.clone()];
        span.source.start
            + source
                .char_indices()
                .nth(offset)
                .map_or(source.len(), |(i, _)| i)
    }

    fn insertion_offset(&self, position: usize) -> usize {
        // An empty formatting group has no visible text to anchor an insertion.
        for pair in self.spans.windows(2) {
            let (open, close) = (&pair[0], &pair[1]);
            if open.kind == VisualKind::Syntax
                && close.kind == VisualKind::Syntax
                && open.visible == (position..position)
                && close.visible == (position..position)
                && open.source.end == close.source.start
                && self.source[open.source.clone()].ends_with('{')
                && self.source[close.source.clone()].starts_with('}')
            {
                return open.source.end;
            }
        }
        if let Some(span) = self
            .spans
            .iter()
            .find(|span| span.visible.start < position && position < span.visible.end)
        {
            return self.source_offset(span, position);
        }
        let left = self
            .spans
            .iter()
            .rev()
            .find(|span| !span.visible.is_empty() && span.visible.end == position);
        let right = self
            .spans
            .iter()
            .find(|span| !span.visible.is_empty() && span.visible.start == position);
        match (left, right) {
            (Some(left), Some(right)) if right.styles.len() > left.styles.len() => {
                right.source.start
            }
            (Some(left), _) => left.source.end,
            (_, Some(right)) => right.source.start,
            _ => 0,
        }
    }
}

fn escape_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '#' | '$' | '%' | '&' | '_' | '{' | '}' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            '~' => escaped.push_str("\\textasciitilde{}"),
            '^' => escaped.push_str("\\textasciicircum{}"),
            '\\' => escaped.push_str("\\textbackslash{}"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

struct Parser<'a> {
    source: &'a str,
    title: Option<String>,
    resolve: &'a dyn Fn(&str) -> Option<String>,
    labels: (&'a str, &'a str),
    text: String,
    spans: Vec<VisualSpan>,
    characters: usize,
}

impl Parser<'_> {
    fn push_element(
        &mut self,
        source: Range<usize>,
        text: &str,
        styles: &[VisualStyle],
        style: VisualStyle,
    ) {
        let start = self.characters;
        self.text.push_str(text);
        self.characters += text.chars().count();
        let mut styles = styles.to_vec();
        styles.push(style);
        self.spans.push(VisualSpan {
            source,
            visible: start..self.characters,
            kind: VisualKind::Atomic,
            styles,
        });
    }

    fn push_protected(&mut self, source: Range<usize>, text: &str, styles: &[VisualStyle]) {
        if source.is_empty() {
            return;
        }
        let start = self.characters;
        self.text.push_str(text);
        self.characters += text.chars().count();
        self.spans.push(VisualSpan {
            source,
            visible: start..self.characters,
            kind: VisualKind::Protected,
            styles: styles.to_vec(),
        });
    }

    fn push_decoded(&mut self, source: Range<usize>, ch: char, styles: &[VisualStyle]) {
        let start = self.characters;
        self.text.push(ch);
        self.characters += 1;
        self.spans.push(VisualSpan {
            source,
            visible: start..self.characters,
            kind: VisualKind::Atomic,
            styles: styles.to_vec(),
        });
    }

    fn push(
        &mut self,
        source: Range<usize>,
        kind: VisualKind,
        styles: &[VisualStyle],
        visible: bool,
    ) {
        if source.is_empty() {
            return;
        }
        let start = self.characters;
        if visible {
            let text = &self.source[source.clone()];
            self.text.push_str(text);
            self.characters += text.chars().count();
        }
        self.spans.push(VisualSpan {
            source,
            visible: start..self.characters,
            kind,
            styles: styles.to_vec(),
        });
    }

    fn academic_environment(
        &mut self,
        source: &str,
        start: usize,
        after_command: usize,
        styles: &[VisualStyle],
        depth: usize,
    ) -> Option<usize> {
        let (name, content_start) = group(source, whitespace_end(source, after_command), '{', '}')?;
        let name = &source[name];
        if !matches!(name, "abstract" | "IEEEkeywords" | "itemize" | "enumerate") {
            return None;
        }
        let end = environment_end(source, after_command)?;
        let close = content_start + source[content_start..end].rfind("\\end")?;
        if source[content_start..close].trim_start().starts_with('[') {
            return None;
        }
        if matches!(name, "itemize" | "enumerate") {
            let items = simple_items(source, content_start..close)?;
            self.push(start..content_start, VisualKind::Syntax, styles, false);
            let mut position = content_start;
            if self.text.ends_with('\n') {
                let newline = if source[position..close].starts_with("\r\n") {
                    2
                } else if source[position..close].starts_with('\n') {
                    1
                } else {
                    0
                };
                self.push(
                    position..position + newline,
                    VisualKind::Syntax,
                    styles,
                    false,
                );
                position += newline;
            }
            for (index, (item_start, item_end)) in items.iter().copied().enumerate() {
                self.project(position..item_start, styles, depth + 1);
                let mut marker = if name == "itemize" {
                    "•".to_owned()
                } else {
                    format!("{}.", index + 1)
                };
                if !self.text.is_empty() && !self.text.ends_with('\n') {
                    marker.insert(0, '\n');
                }
                let next = items.get(index + 1).map_or(close, |item| item.0);
                if source[item_end..next]
                    .chars()
                    .next()
                    .is_some_and(|ch| !ch.is_whitespace())
                {
                    marker.push(' ');
                }
                self.push_protected(item_start..item_end, &marker, styles);
                position = item_end;
            }
            self.project(position..close, styles, depth + 1);
        } else {
            let label = if name == "abstract" {
                self.labels.0
            } else {
                self.labels.1
            };
            let mut heading = styles.to_vec();
            heading.push(VisualStyle::Bold);
            let prefix = if self.text.is_empty() || self.text.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            let suffix = if source[content_start..close].starts_with('\n') {
                ""
            } else {
                "\n"
            };
            self.push_protected(
                start..content_start,
                &format!("{prefix}{label}{suffix}"),
                &heading,
            );
            self.project(content_start..close, styles, depth + 1);
        }
        let follows_on_line = source[end..]
            .chars()
            .take_while(|&ch| ch != '\n')
            .any(|ch| !ch.is_whitespace());
        if !self.text.ends_with('\n') && follows_on_line {
            self.push_protected(close..end, "\n", styles);
        } else {
            self.push(close..end, VisualKind::Syntax, styles, false);
        }
        Some(end)
    }

    fn project(&mut self, range: Range<usize>, styles: &[VisualStyle], depth: usize) {
        // Deep or incomplete input stays accessible as source.
        if depth >= 64 {
            self.push(range, VisualKind::Syntax, styles, true);
            return;
        }
        let source = &self.source[..range.end];
        let mut position = range.start;
        while position < range.end {
            let ch = source[position..].chars().next().unwrap();
            match ch {
                '%' => {
                    let end = comment_end(source, position);
                    self.push(position..end, VisualKind::Syntax, styles, true);
                    position = end;
                }
                '$' => {
                    let end = math_end(source, position).unwrap_or(range.end);
                    if let Some(text) = math_element(&source[position..end]) {
                        self.push_element(position..end, &text, styles, VisualStyle::Math);
                    } else {
                        self.push(position..end, VisualKind::Syntax, styles, true);
                    }
                    position = end;
                }
                '{' => {
                    if let Some((content, end)) = group(source, position, '{', '}') {
                        self.push(position..content.start, VisualKind::Syntax, styles, false);
                        self.project(content.clone(), styles, depth + 1);
                        self.push(content.end..end, VisualKind::Syntax, styles, false);
                        position = end;
                    } else {
                        self.push(position..range.end, VisualKind::Syntax, styles, true);
                        break;
                    }
                }
                '}' => {
                    self.push(position..position + 1, VisualKind::Syntax, styles, true);
                    position += 1;
                }
                '\\' => {
                    let (name, after_command) = command(source, position);
                    if matches!(name, "(" | "[") {
                        if let Some(end) = math_parenthesized(source, position, name) {
                            if let Some(text) = math_element(&source[position..end]) {
                                self.push_element(position..end, &text, styles, VisualStyle::Math);
                            } else {
                                self.push(position..end, VisualKind::Syntax, styles, true);
                            }
                            position = end;
                            continue;
                        }
                    }
                    if matches!(name, "cite" | "parencite" | "textcite" | "autocite") {
                        if let Some((end, keys)) = citation(source, after_command) {
                            let labels = keys
                                .iter()
                                .map(|key| {
                                    (self.resolve)(key)
                                        .filter(|label| !label.trim().is_empty())
                                        .unwrap_or_else(|| (*key).to_owned())
                                })
                                .collect::<Vec<_>>();
                            let label = format!("({})", labels.join("; "));
                            self.push_element(position..end, &label, styles, VisualStyle::Citation);
                            position = end;
                            continue;
                        }
                    }
                    if name == "maketitle" {
                        if let Some(title) = self.title.clone() {
                            let mut heading = styles.to_vec();
                            heading.push(VisualStyle::Heading(1));
                            self.push_protected(position..after_command, &title, &heading);
                            position = after_command;
                            continue;
                        }
                    }
                    if name == "begin" {
                        if let Some(end) = self.academic_environment(
                            source,
                            position,
                            after_command,
                            styles,
                            depth,
                        ) {
                            position = end;
                            continue;
                        }
                    }
                    if let Some((ch, end)) = decoded_escape(source, name, after_command) {
                        self.push_decoded(position..end, ch, styles);
                        position = end;
                        continue;
                    }
                    if name == "verb" {
                        if let Some(end) = verb_end(source, after_command) {
                            self.push(position..end, VisualKind::Syntax, styles, true);
                            position = end;
                            continue;
                        }
                    }
                    let style = match name {
                        "section" => Some(VisualStyle::Heading(1)),
                        "subsection" => Some(VisualStyle::Heading(2)),
                        "subsubsection" => Some(VisualStyle::Heading(3)),
                        "paragraph" => Some(VisualStyle::Heading(4)),
                        "subparagraph" => Some(VisualStyle::Heading(5)),
                        "textbf" => Some(VisualStyle::Bold),
                        "textit" | "emph" => Some(VisualStyle::Italic),
                        "underline" => Some(VisualStyle::Underline),
                        "texttt" => Some(VisualStyle::Monospace),
                        _ => None,
                    };
                    if let Some(style) = style {
                        let mut argument = after_command;
                        if matches!(style, VisualStyle::Heading(_)) {
                            if source[argument..].starts_with('*') {
                                argument += 1;
                            }
                            argument = whitespace_end(source, argument);
                            if let Some((_, end)) = group(source, argument, '[', ']') {
                                argument = end;
                            }
                        }
                        argument = whitespace_end(source, argument);
                        if let Some((content, end)) = group(source, argument, '{', '}') {
                            self.push(position..content.start, VisualKind::Syntax, styles, false);
                            let mut nested = styles.to_vec();
                            nested.push(style);
                            self.project(content.clone(), &nested, depth + 1);
                            self.push(content.end..end, VisualKind::Syntax, styles, false);
                            position = end;
                            continue;
                        }
                    }
                    let end = if name == "begin" {
                        environment_end(source, after_command).unwrap_or(range.end)
                    } else {
                        let arguments =
                            after_command + usize::from(source[after_command..].starts_with('*'));
                        arguments_end(source, arguments)
                    };
                    self.push(position..end, VisualKind::Syntax, styles, true);
                    position = end;
                }
                _ => {
                    let end = source[position..]
                        .char_indices()
                        .find(|(_, ch)| matches!(ch, '\\' | '%' | '$' | '{' | '}'))
                        .map_or(range.end, |(offset, _)| position + offset);
                    self.push(position..end, VisualKind::Text, styles, true);
                    position = end;
                }
            }
        }
    }
}

fn simple_title(preamble: &str) -> Option<String> {
    let mut position = 0;
    let mut title = None;
    while position < preamble.len() {
        let ch = preamble[position..].chars().next()?;
        match ch {
            '%' => position = comment_end(preamble, position),
            '{' => position = group(preamble, position, '{', '}')?.1,
            '\\' => {
                let (name, after) = command(preamble, position);
                position = after;
                if name == "title" {
                    if title.is_some() {
                        return None;
                    }
                    let (content, end) =
                        group(preamble, whitespace_end(preamble, after), '{', '}')?;
                    let value = preamble[content].trim();
                    if value.is_empty() || value.chars().any(|ch| "\\{}%$#&_^~".contains(ch)) {
                        return None;
                    }
                    title = Some(value.to_owned());
                    position = end;
                }
            }
            _ => position += ch.len_utf8(),
        }
    }
    title
}

fn simple_items(source: &str, content: Range<usize>) -> Option<Vec<(usize, usize)>> {
    let source = &source[..content.end];
    let mut position = content.start;
    let mut items = Vec::new();
    while position < content.end {
        let ch = source[position..].chars().next()?;
        match ch {
            '%' => position = comment_end(source, position),
            '$' => position = math_end(source, position)?,
            '{' => {
                if items.is_empty() {
                    return None;
                }
                position = group(source, position, '{', '}')?.1;
            }
            '\\' => {
                let (name, after) = command(source, position);
                match name {
                    "begin" | "end" => return None,
                    "item" => {
                        if source[whitespace_end(source, after)..].starts_with('[') {
                            return None;
                        }
                        items.push((position, after));
                    }
                    "verb" if !items.is_empty() => {
                        position = verb_end(source, after)?;
                        continue;
                    }
                    _ if items.is_empty() => return None,
                    _ => {}
                }
                position = after;
            }
            _ if items.is_empty() && !ch.is_whitespace() => return None,
            _ => position += ch.len_utf8(),
        }
    }
    (!items.is_empty()).then_some(items)
}

fn decoded_escape(source: &str, name: &str, after_command: usize) -> Option<(char, usize)> {
    let ch = match name {
        "#" => '#',
        "$" => '$',
        "%" => '%',
        "&" => '&',
        "_" => '_',
        "{" => '{',
        "}" => '}',
        "textasciitilde" | "textasciicircum" | "textbackslash"
            if source[after_command..].starts_with("{}") =>
        {
            return Some((
                match name {
                    "textasciitilde" => '~',
                    "textasciicircum" => '^',
                    _ => '\\',
                },
                after_command + 2,
            ));
        }
        _ => return None,
    };
    Some((ch, after_command))
}

fn command(source: &str, start: usize) -> (&str, usize) {
    let name = start + 1;
    let Some(first) = source[name..].chars().next() else {
        return ("", name);
    };
    let end = if first.is_ascii_alphabetic() {
        source[name..]
            .find(|ch: char| !ch.is_ascii_alphabetic())
            .map_or(source.len(), |offset| name + offset)
    } else {
        name + first.len_utf8()
    };
    (&source[name..end], end)
}

fn whitespace_end(source: &str, start: usize) -> usize {
    source[start..]
        .find(|ch: char| !ch.is_whitespace())
        .map_or(source.len(), |offset| start + offset)
}

fn comment_end(source: &str, start: usize) -> usize {
    source[start..]
        .find('\n')
        .map_or(source.len(), |offset| start + offset)
}

fn verb_end(source: &str, start: usize) -> Option<usize> {
    let delimiter_at = start + usize::from(source[start..].starts_with('*'));
    let delimiter = source[delimiter_at..].chars().next()?;
    if delimiter.is_whitespace() {
        return None;
    }
    let content = delimiter_at + delimiter.len_utf8();
    for (offset, ch) in source[content..].char_indices() {
        if ch == delimiter {
            return Some(content + offset + ch.len_utf8());
        }
        if ch == '\n' {
            return Some(content + offset);
        }
    }
    Some(source.len())
}

fn group(source: &str, start: usize, open: char, close: char) -> Option<(Range<usize>, usize)> {
    if !source[start..].starts_with(open) {
        return None;
    }
    let mut depth = 0usize;
    let mut braces = 0usize;
    let mut position = start;
    while position < source.len() {
        let ch = source[position..].chars().next()?;
        match ch {
            '\\' => {
                let (name, end) = command(source, position);
                position = if name == "verb" {
                    verb_end(source, end).unwrap_or(end)
                } else {
                    end
                };
                continue;
            }
            '%' => {
                position = comment_end(source, position);
                continue;
            }
            '{' if open == '[' => braces += 1,
            '}' if open == '[' && braces > 0 => braces -= 1,
            _ if braces > 0 => {}
            _ if ch == open => depth += 1,
            _ if ch == close => {
                depth -= 1;
                if depth == 0 {
                    return Some((start + open.len_utf8()..position, position + ch.len_utf8()));
                }
            }
            _ => {}
        }
        position += ch.len_utf8();
    }
    None
}

fn arguments_end(source: &str, start: usize) -> usize {
    let mut end = start;
    loop {
        let next = whitespace_end(source, end);
        let Some((_, finish)) =
            group(source, next, '[', ']').or_else(|| group(source, next, '{', '}'))
        else {
            if source[next..].starts_with(['[', '{']) {
                return source.len();
            }
            return end;
        };
        end = finish;
    }
}

fn environment_end(source: &str, start: usize) -> Option<usize> {
    let (name, mut position) = group(source, whitespace_end(source, start), '{', '}')?;
    let name = &source[name];
    let mut depth = 1usize;
    while position < source.len() {
        let ch = source[position..].chars().next()?;
        if ch == '%' {
            position = comment_end(source, position);
        } else if ch == '\\' {
            let (command_name, after_command) = command(source, position);
            position = after_command;
            if command_name == "verb" {
                position = verb_end(source, after_command).unwrap_or(after_command);
            } else if command_name == "begin" || command_name == "end" {
                if let Some((argument, end)) =
                    group(source, whitespace_end(source, after_command), '{', '}')
                {
                    if &source[argument] == name {
                        if command_name == "begin" {
                            depth += 1;
                        } else {
                            depth -= 1;
                            if depth == 0 {
                                return Some(end);
                            }
                        }
                    }
                    position = end;
                }
            }
        } else {
            position += ch.len_utf8();
        }
    }
    None
}

fn math_end(source: &str, start: usize) -> Option<usize> {
    let delimiter = if source[start..].starts_with("$$") {
        "$$"
    } else {
        "$"
    };
    let mut position = start + delimiter.len();
    while position < source.len() {
        if source[position..].starts_with(delimiter) {
            return Some(position + delimiter.len());
        }
        let ch = source[position..].chars().next()?;
        if ch == '\\' {
            position = command(source, position).1;
        } else {
            position += ch.len_utf8();
        }
    }
    None
}

#[cfg(test)]
mod tests;
