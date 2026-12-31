use super::*;

pub(super) fn visual_mode_supported(file: Option<&Path>) -> bool {
    file.is_none_or(|path| {
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("tex"))
    })
}

pub(super) fn indent_line_starts(
    text: &str,
    selection: Option<(usize, usize)>,
    cursor_offset: usize,
) -> Vec<usize> {
    let mut starts = vec![0];
    for (offset, character) in text.chars().enumerate() {
        if character == '\n' {
            starts.push(offset + 1);
        }
    }

    let text_length = text.chars().count();
    let first_offset = selection
        .map_or(cursor_offset, |(start, _)| start)
        .min(text_length);
    let mut last_offset = selection
        .map_or(cursor_offset, |(_, end)| end)
        .min(text_length);
    let line_for_offset = |offset: usize| {
        starts
            .partition_point(|start| *start <= offset)
            .saturating_sub(1)
    };
    let first_line = line_for_offset(first_offset);
    let mut last_line = line_for_offset(last_offset);
    if selection.is_some() && last_line > first_line && starts[last_line] == last_offset {
        last_offset = last_offset.saturating_sub(1);
        last_line = line_for_offset(last_offset);
    }
    starts[first_line..=last_line].to_vec()
}

pub(super) fn indent_line_text(line: &str, increase: bool) -> Option<String> {
    if increase {
        (!line.trim().is_empty()).then(|| format!("{INDENT_PREFIX}{line}"))
    } else {
        line.strip_prefix(INDENT_PREFIX).map(str::to_owned)
    }
}

pub(super) fn add_tag(table: &gtk::TextTagTable, name: &str) -> TextTag {
    let tag = TextTag::new(Some(name));
    table.add(&tag);
    tag
}

pub(super) fn create_tags(buffer: &TextBuffer) -> HashMap<String, TextTag> {
    let table = buffer.tag_table();
    let mut tags = HashMap::new();
    let bold = add_tag(&table, "bold");
    bold.set_weight(pango::Weight::Bold.into_glib());
    tags.insert("bold".to_owned(), bold);
    let italic = add_tag(&table, "italic");
    italic.set_style(pango::Style::Italic);
    tags.insert("italic".to_owned(), italic);
    let underline = add_tag(&table, "underline");
    underline.set_underline(pango::Underline::Single);
    tags.insert("underline".to_owned(), underline);
    let monospace = add_tag(&table, "monospace");
    monospace.set_family(Some("monospace"));
    tags.insert("monospace".to_owned(), monospace);
    let raw = add_tag(&table, "raw");
    raw.set_family(Some("monospace"));
    raw.set_scale(0.95);
    tags.insert("raw".to_owned(), raw);
    let citation = add_tag(&table, "citation");
    citation.set_underline(pango::Underline::Single);
    tags.insert("citation".to_owned(), citation);
    let math = add_tag(&table, "math");
    math.set_family(Some("serif"));
    math.set_style(pango::Style::Italic);
    tags.insert("math".to_owned(), math);
    let blank_line = add_tag(&table, "blank-line");
    blank_line.set_scale(0.8);
    blank_line.set_pixels_below_lines(0);
    tags.insert("blank-line".to_owned(), blank_line);
    for (level, scale, above, below) in [
        (1, 1.50, 7, 3),
        (2, 1.28, 6, 3),
        (3, 1.15, 5, 2),
        (4, 1.08, 4, 2),
        (5, 1.03, 3, 1),
    ] {
        let name = format!("heading{level}");
        let tag = add_tag(&table, &name);
        tag.set_weight(pango::Weight::Bold.into_glib());
        tag.set_scale(scale);
        tag.set_pixels_above_lines(above);
        tag.set_pixels_below_lines(below);
        tags.insert(name, tag);
    }
    tags
}

pub(super) fn update_visual_colors(tags: &HashMap<String, TextTag>, dark: bool) {
    let (raw, citation, math) = if dark {
        ("#b8bec5", "#91d3ac", "#9dcee5")
    } else {
        ("#535960", "#286346", "#245b75")
    };
    for (name, color) in [("raw", raw), ("citation", citation), ("math", math)] {
        if let Some(tag) = tags.get(name) {
            tag.set_foreground(Some(color));
        }
    }
}

pub(super) fn discard_visual(buffer: &TextBuffer, runtime: &Rc<RefCell<Runtime>>) {
    let synchronizing = {
        let mut state = runtime.borrow_mut();
        let synchronizing = state.synchronizing;
        state.synchronizing = true;
        state.visual_document = None;
        state.visual_refresh_pending = false;
        state.visual_cursor_after_edit = None;
        state.visual_entry_cursor = None;
        state.pending_visual_edit = None;
        synchronizing
    };
    if buffer.char_count() > 0 {
        buffer.set_text("");
    }
    runtime.borrow_mut().synchronizing = synchronizing;
}

pub(super) fn render_visual(
    text: &str,
    buffer: &TextBuffer,
    view: &TextView,
    tags: &HashMap<String, TextTag>,
    runtime: &Rc<RefCell<Runtime>>,
) -> Option<VisualDocument> {
    let document = latex::split_document(text);
    if !document.valid {
        buffer.set_text(&crate::i18n::gettext(
            "Visual mode needs a document with \\begin{document} and \\end{document}.\n\nSwitch to Code mode to review the document structure.",
        ));
        view.set_editable(false);
        view.set_cursor_visible(false);
        return None;
    }

    view.set_editable(true);
    view.set_cursor_visible(true);
    let projection = runtime.borrow().project(&document.preamble, &document.body);
    if buffer_text(buffer) != projection.text() {
        buffer.set_text(projection.text());
    }
    style_visual(buffer, tags, &projection);
    Some(projection)
}

pub(super) fn style_visual(
    buffer: &TextBuffer,
    tags: &HashMap<String, TextTag>,
    projection: &VisualDocument,
) {
    let start = buffer.start_iter();
    let end = buffer.end_iter();
    for tag in tags.values() {
        buffer.remove_tag(tag, &start, &end);
    }
    if let Some(tag) = tags.get("blank-line") {
        let mut offset = 0;
        for line in projection.text().split_inclusive('\n') {
            let end = offset + line.chars().count();
            if line.trim().is_empty() {
                buffer.apply_tag(
                    tag,
                    &buffer.iter_at_offset(offset as i32),
                    &buffer.iter_at_offset(end as i32),
                );
            }
            offset = end;
        }
    }
    for span in projection
        .spans()
        .iter()
        .filter(|span| !span.visible.is_empty())
    {
        let start = buffer.iter_at_offset(span.visible.start as i32);
        let end = buffer.iter_at_offset(span.visible.end as i32);
        if span.kind == VisualKind::Syntax {
            if let Some(tag) = tags.get("raw") {
                buffer.apply_tag(tag, &start, &end);
            }
        }
        for style in &span.styles {
            let name = match style {
                VisualStyle::Heading(level) => format!("heading{level}"),
                VisualStyle::Bold => "bold".to_owned(),
                VisualStyle::Italic => "italic".to_owned(),
                VisualStyle::Underline => "underline".to_owned(),
                VisualStyle::Monospace => "monospace".to_owned(),
                VisualStyle::Citation => "citation".to_owned(),
                VisualStyle::Math => "math".to_owned(),
            };
            if let Some(tag) = tags.get(&name) {
                buffer.apply_tag(tag, &start, &end);
            }
        }
    }
}

pub(super) fn visual_offset_for_source(
    source: &str,
    projection: &VisualDocument,
    source_offset: usize,
) -> usize {
    let document = latex::split_document(source);
    let offset = source_offset.saturating_sub(character_count(&document.preamble));
    let byte = document
        .body
        .char_indices()
        .nth(offset)
        .map_or(document.body.len(), |(byte, _)| byte);
    projection.visible_offset_at(byte).unwrap_or(0)
}

pub(super) fn source_offset_for_visual(
    source: &str,
    projection: &VisualDocument,
    visual_offset: usize,
) -> usize {
    let document = latex::split_document(source);
    let byte = projection
        .source_offset_at(visual_offset)
        .unwrap_or(projection.source().len());
    character_count(&document.preamble) + character_count(&projection.source()[..byte])
}

// GTK can briefly display the text before a structural edit is projected again.
pub(super) fn projected_offset(display: &str, projected: &str, offset: usize) -> usize {
    let display: Vec<_> = display.chars().collect();
    let projected: Vec<_> = projected.chars().collect();
    let prefix = display
        .iter()
        .zip(&projected)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = display[prefix..]
        .iter()
        .rev()
        .zip(projected[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    if offset <= prefix {
        offset
    } else if offset >= display.len() - suffix {
        (projected.len() - suffix + offset.saturating_sub(display.len() - suffix))
            .min(projected.len())
    } else {
        prefix
    }
}

pub(super) fn prepare_visual_edit(
    runtime: &Runtime,
    source: &str,
    display: &str,
    range: std::ops::Range<usize>,
    text: &str,
    latex: bool,
) -> Option<VisualEdit> {
    let projection = runtime.visual_document.as_ref()?;
    let range = projected_offset(display, projection.text(), range.start)
        ..projected_offset(display, projection.text(), range.end);
    prepare_projected_edit(runtime, source, range, text, latex)
}

pub(super) fn prepare_projected_edit(
    runtime: &Runtime,
    source: &str,
    range: std::ops::Range<usize>,
    text: &str,
    latex: bool,
) -> Option<VisualEdit> {
    if runtime.mode != EditorMode::Visual {
        return None;
    }
    let projection = runtime.visual_document.as_ref()?;
    let start = if range.is_empty() {
        projection.source_offset_at(range.start)?
    } else {
        let span = projection.spans().iter().find(|span| {
            span.kind != VisualKind::Protected
                && span.visible.start < range.end
                && range.start < span.visible.end
        })?;
        if span.kind == VisualKind::Atomic {
            span.source.start
        } else {
            let offset = range.start.saturating_sub(span.visible.start);
            let source = &projection.source()[span.source.clone()];
            span.source.start
                + source
                    .char_indices()
                    .nth(offset)
                    .map_or(source.len(), |(i, _)| i)
        }
    };
    let deleted = projection.replace(range.clone(), "").ok()?;
    let updated = if latex {
        projection.replace_latex(range, text)
    } else {
        projection.replace(range, text)
    }
    .ok()?;
    let cursor = start + updated.len().checked_sub(deleted.len())?;
    let document = latex::split_document(source);
    if !document.valid || document.body != projection.source() {
        return None;
    }
    let source = format!("{}{}{}", document.preamble, updated, document.ending);
    let source_cursor = character_count(&document.preamble) + character_count(&updated[..cursor]);
    Some(VisualEdit {
        source,
        source_cursor,
    })
}

pub(super) fn expand_atomic_range(
    spans: &[latex::visual_document::VisualSpan],
    mut range: std::ops::Range<usize>,
) -> std::ops::Range<usize> {
    if range.is_empty() {
        return range;
    }
    for span in spans.iter().filter(|span| span.kind == VisualKind::Atomic) {
        if span.visible.start < range.end && range.start < span.visible.end {
            range.start = range.start.min(span.visible.start);
            range.end = range.end.max(span.visible.end);
        }
    }
    range
}

pub(super) fn commit_visual_edit(
    edit: &VisualEdit,
    runtime: &Rc<RefCell<Runtime>>,
    source: &sourceview5::Buffer,
) -> usize {
    let document = latex::split_document(&edit.source);
    let projection = runtime.borrow().project(&document.preamble, &document.body);
    let cursor = visual_offset_for_source(&edit.source, &projection, edit.source_cursor);
    runtime.borrow_mut().synchronizing = true;
    source.set_text(&edit.source);
    source.place_cursor(&source.iter_at_offset(edit.source_cursor as i32));
    let mut state = runtime.borrow_mut();
    state.visual_document = Some(projection);
    state.visual_cursor_after_edit = Some(cursor);
    state.visual_entry_cursor = None;
    state.synchronizing = false;
    cursor
}

pub(super) fn queue_visual_refresh(
    runtime: &Rc<RefCell<Runtime>>,
    source: &sourceview5::Buffer,
    buffer: &TextBuffer,
    view: &TextView,
    tags: &Rc<HashMap<String, TextTag>>,
) {
    if runtime.borrow().visual_refresh_pending {
        return;
    }
    runtime.borrow_mut().visual_refresh_pending = true;
    let runtime = runtime.clone();
    let source = source.clone();
    let buffer = buffer.clone();
    let view = view.clone();
    let tags = tags.clone();
    gtk::glib::idle_add_local_once(move || {
        if !runtime.borrow().visual_refresh_pending {
            return;
        }
        let (mode, cursor) = {
            let mut state = runtime.borrow_mut();
            state.visual_refresh_pending = false;
            (state.mode, state.visual_cursor_after_edit.take())
        };
        if mode != EditorMode::Visual {
            return;
        }
        runtime.borrow_mut().synchronizing = true;
        let text = buffer_text(&source);
        let changed = runtime
            .borrow()
            .visual_document
            .as_ref()
            .is_some_and(|projection| projection.text() != buffer_text(&buffer));
        let projection = render_visual(&text, &buffer, &view, &tags, &runtime);
        runtime.borrow_mut().visual_document = projection;
        if changed {
            if let Some(cursor) = cursor {
                buffer.place_cursor(&buffer.iter_at_offset(cursor as i32));
            }
        }
        runtime.borrow_mut().synchronizing = false;
    });
}

struct VisualGroup {
    open: std::ops::Range<usize>,
    close: std::ops::Range<usize>,
    visible: std::ops::Range<usize>,
}

fn visual_groups(projection: &VisualDocument) -> Vec<VisualGroup> {
    let mut stack = Vec::new();
    let mut groups = Vec::new();
    for span in projection
        .spans()
        .iter()
        .filter(|span| span.visible.is_empty())
    {
        let text = &projection.source()[span.source.clone()];
        if text.ends_with('{') {
            stack.push(span);
        } else if text == "}" {
            if let Some(open) = stack.pop() {
                groups.push(VisualGroup {
                    open: open.source.clone(),
                    close: span.source.clone(),
                    visible: open.visible.start..span.visible.start,
                });
            }
        }
    }
    groups.sort_by_key(|group| group.open.start);
    groups
}

fn group_command<'a>(projection: &'a VisualDocument, group: &VisualGroup) -> &'a str {
    let open = &projection.source()[group.open.clone()];
    let Some(command) = open.strip_prefix('\\') else {
        return "";
    };
    let end = command
        .find(|ch: char| !ch.is_ascii_alphabetic())
        .unwrap_or(command.len());
    &command[..end]
}

fn visual_boundary(projection: &VisualDocument, position: usize, right: bool) -> Option<usize> {
    let span = projection.spans().iter().find(|span| {
        if right {
            span.visible.start <= position && position < span.visible.end
        } else {
            span.visible.start < position && position <= span.visible.end
        }
    })?;
    if matches!(span.kind, VisualKind::Atomic | VisualKind::Protected) {
        return Some(if right {
            span.source.start
        } else {
            span.source.end
        });
    }
    let text = &projection.source()[span.source.clone()];
    let offset = position - span.visible.start;
    Some(
        span.source.start
            + text
                .char_indices()
                .nth(offset)
                .map_or(text.len(), |(i, _)| i),
    )
}

fn apply_source_changes(
    source: &str,
    mut changes: Vec<(std::ops::Range<usize>, String)>,
) -> String {
    changes.sort_by(|a, b| {
        b.0.start
            .cmp(&a.0.start)
            .then_with(|| b.0.end.cmp(&a.0.end))
    });
    let mut result = source.to_owned();
    for (range, replacement) in changes {
        result.replace_range(range, &replacement);
    }
    result
}

pub(super) fn wrap_visual_range(
    projection: &VisualDocument,
    range: std::ops::Range<usize>,
    command: &str,
) -> Option<String> {
    surround_visual_range(projection, range, &format!("\\{command}{{"), "}")
}

fn visual_surround_changes(
    projection: &VisualDocument,
    range: std::ops::Range<usize>,
    prefix: &str,
    suffix: &str,
) -> Option<Vec<(std::ops::Range<usize>, String)>> {
    if projection.spans().iter().any(|span| {
        span.kind == VisualKind::Protected
            && span.visible.start < range.end
            && range.start < span.visible.end
    }) {
        return None;
    }
    let mut start = visual_boundary(projection, range.start, true)?;
    let mut end = visual_boundary(projection, range.end, false)?;
    let groups = visual_groups(projection);
    for group in groups.iter().rev() {
        if range.start <= group.visible.start
            && group.visible.end <= range.end
            && !group.visible.is_empty()
        {
            start = start.min(group.open.start);
            end = end.max(group.close.end);
        }
    }
    let enclosing = |position| {
        groups
            .iter()
            .filter(move |group| group.open.end <= position && position <= group.close.start)
    };
    let at_start: Vec<_> = enclosing(start)
        .filter(|group| end > group.close.start)
        .collect();
    let at_end: Vec<_> = enclosing(end)
        .filter(|group| start < group.open.end)
        .collect();
    let reopen = |groups: &[&VisualGroup]| {
        groups
            .iter()
            .map(|group| &projection.source()[group.open.clone()])
            .collect::<String>()
    };
    let opening = format!(
        "{}{prefix}{}",
        "}".repeat(at_start.len()),
        reopen(&at_start)
    );
    let closing = format!("{}{suffix}{}", "}".repeat(at_end.len()), reopen(&at_end));
    Some(vec![(start..start, opening), (end..end, closing)])
}

pub(super) fn surround_visual_range(
    projection: &VisualDocument,
    range: std::ops::Range<usize>,
    prefix: &str,
    suffix: &str,
) -> Option<String> {
    let changes = visual_surround_changes(projection, range, prefix, suffix)?;
    Some(apply_source_changes(projection.source(), changes))
}

pub(super) fn list_visual_range(
    projection: &VisualDocument,
    range: std::ops::Range<usize>,
    kind: &str,
) -> Option<String> {
    let prefix = format!("\\begin{{{kind}}}\n\\item ");
    let suffix = format!("\n\\end{{{kind}}}");
    let mut changes = visual_surround_changes(projection, range.clone(), &prefix, &suffix)?;
    let groups = visual_groups(projection);
    for span in projection.spans() {
        if span.visible.end <= range.start || range.end <= span.visible.start {
            continue;
        }
        let source = &projection.source()[span.source.clone()];
        if span.kind != VisualKind::Text {
            if span.kind == VisualKind::Syntax && source.contains('\n') {
                return None;
            }
            continue;
        }
        for (byte, _) in source.match_indices('\n') {
            let position = span.visible.start + source[..byte].chars().count();
            if position < range.start || position + 1 >= range.end {
                continue;
            }
            let byte = span.source.start + byte;
            let enclosing: Vec<_> = groups
                .iter()
                .filter(|group| group.open.end <= byte && byte < group.close.start)
                .collect();
            let reopen = enclosing
                .iter()
                .map(|group| &projection.source()[group.open.clone()])
                .collect::<String>();
            changes.push((
                byte..byte + 1,
                format!("{}\n\\item {reopen}", "}".repeat(enclosing.len())),
            ));
        }
    }
    Some(apply_source_changes(projection.source(), changes))
}

pub(super) fn comment_visual_lines(
    projection: &VisualDocument,
    range: std::ops::Range<usize>,
) -> Option<String> {
    if projection.spans().iter().any(|span| {
        span.kind == VisualKind::Protected
            && span.visible.start < range.end
            && range.start < span.visible.end
    }) {
        return None;
    }
    let start = visual_boundary(projection, range.start, true)
        .or_else(|| projection.source_offset_at(range.start))?;
    let end = if range.is_empty() {
        start
    } else {
        visual_boundary(projection, range.end, false)?
    };
    let source = projection.source();
    let first = source[..start].rfind('\n').map_or(0, |index| index + 1);
    let mut changes = vec![(first..first, "% ".to_owned())];
    for (index, _) in source[first..end].match_indices('\n') {
        let next = first + index + 1;
        if next < end {
            changes.push((next..next, "% ".to_owned()));
        }
    }
    Some(apply_source_changes(source, changes))
}

pub(super) fn toggle_visual_format(
    projection: &VisualDocument,
    range: std::ops::Range<usize>,
    style: VisualStyle,
    command: &str,
) -> Option<String> {
    let active = projection
        .spans()
        .iter()
        .any(|span| span.visible.contains(&range.start) && span.styles.contains(&style));
    if !active {
        return wrap_visual_range(projection, range, command);
    }
    let groups = visual_groups(projection);
    let mut changes = Vec::new();
    for group in &groups {
        let name = group_command(projection, group);
        let matches = match style {
            VisualStyle::Bold => name == "textbf",
            VisualStyle::Italic => name == "emph" || name == "textit",
            VisualStyle::Underline => name == "underline",
            VisualStyle::Monospace => name == "texttt",
            VisualStyle::Heading(_) | VisualStyle::Citation | VisualStyle::Math => false,
        };
        if !matches || group.visible.end <= range.start || range.end <= group.visible.start {
            continue;
        }
        let start = if range.start <= group.visible.start {
            group.open.end
        } else {
            visual_boundary(projection, range.start, true)?
        };
        let end = if range.end >= group.visible.end {
            group.close.start
        } else {
            visual_boundary(projection, range.end, false)?
        };
        let nested = |position| {
            groups.iter().filter(move |inner| {
                group.open.start < inner.open.start
                    && inner.close.end < group.close.end
                    && inner.open.end <= position
                    && position <= inner.close.start
            })
        };
        let at_start: Vec<_> = nested(start).collect();
        let at_end: Vec<_> = nested(end).collect();
        let reopen = |groups: &[&VisualGroup]| {
            groups
                .iter()
                .map(|inner| &projection.source()[inner.open.clone()])
                .collect::<String>()
        };
        if range.start <= group.visible.start {
            changes.push((group.open.clone(), String::new()));
        } else {
            changes.push((
                start..start,
                format!("{}{}{}", "}".repeat(at_start.len()), "}", reopen(&at_start)),
            ));
        }
        if range.end >= group.visible.end {
            changes.push((group.close.clone(), String::new()));
        } else {
            changes.push((
                end..end,
                format!(
                    "{}{}{}",
                    "}".repeat(at_end.len()),
                    &projection.source()[group.open.clone()],
                    reopen(&at_end)
                ),
            ));
        }
    }
    (!changes.is_empty()).then(|| apply_source_changes(projection.source(), changes))
}

pub(super) fn set_visual_heading(
    projection: &VisualDocument,
    range: std::ops::Range<usize>,
    command: &str,
) -> Option<String> {
    let groups = visual_groups(projection);
    if let Some(group) = groups.iter().find(|group| {
        matches!(
            group_command(projection, group),
            "section" | "subsection" | "subsubsection" | "paragraph" | "subparagraph"
        ) && group.visible.start <= range.start
            && range.end <= group.visible.end
    }) {
        if command == "normal" {
            return Some(apply_source_changes(
                projection.source(),
                vec![
                    (group.open.clone(), String::new()),
                    (group.close.clone(), String::new()),
                ],
            ));
        }
        let old = group_command(projection, group);
        let start = group.open.start + 1;
        return Some(apply_source_changes(
            projection.source(),
            vec![(start..start + old.len(), command.to_owned())],
        ));
    }
    if command == "normal" {
        Some(projection.source().to_owned())
    } else {
        wrap_visual_range(projection, range, command)
    }
}
