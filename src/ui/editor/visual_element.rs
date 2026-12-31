use super::*;
use crate::latex::visual_document::VisualSpan;
use std::ops::Range;

fn element_at(projection: &VisualDocument, offset: usize) -> Option<&VisualSpan> {
    projection.spans().iter().find(|span| {
        span.kind == VisualKind::Atomic
            && span.visible.contains(&offset)
            && span
                .styles
                .iter()
                .any(|style| matches!(style, VisualStyle::Citation | VisualStyle::Math))
    })
}

fn selected_element(projection: &VisualDocument, buffer: &TextBuffer) -> Option<Range<usize>> {
    let (start, end) = buffer.selection_bounds()?;
    let range = start.offset().max(0) as usize..end.offset().max(0) as usize;
    let span = element_at(projection, range.start)?;
    (span.visible == range).then(|| span.visible.clone())
}

fn show_element_editor(
    view: &TextView,
    source: &sourceview5::Buffer,
    runtime: &Rc<RefCell<Runtime>>,
    finish: &Rc<dyn Fn(VisualEdit)>,
    range: Range<usize>,
) {
    let Some(projection) = runtime.borrow().visual_document.clone() else {
        return;
    };
    let Some(span) = element_at(&projection, range.start) else {
        return;
    };
    if span.visible != range {
        return;
    }
    let original = projection.source()[span.source.clone()].to_owned();
    let previous = projection.source().to_owned();
    let buffer = view.buffer();
    let start = buffer.iter_at_offset(range.start as i32);
    let end = buffer.iter_at_offset(range.end as i32);
    buffer.select_range(&end, &start);

    let location = view.iter_location(&start);
    let (x, y) =
        view.buffer_to_window_coords(gtk::TextWindowType::Widget, location.x(), location.y());
    let anchor = gtk::gdk::Rectangle::new(x, y, location.width().max(1), location.height().max(1));
    let popover = gtk::Popover::new();
    popover.set_parent(view);
    popover.set_pointing_to(Some(&anchor));
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    let heading = gtk::Label::new(Some("LaTeX"));
    heading.set_halign(gtk::Align::Start);
    content.append(&heading);
    let text = gtk::TextView::new();
    text.set_monospace(true);
    text.set_wrap_mode(gtk::WrapMode::WordChar);
    text.buffer().set_text(&original);
    let scroll = gtk::ScrolledWindow::builder()
        .min_content_width(320)
        .min_content_height(72)
        .max_content_height(160)
        .child(&text)
        .build();
    content.append(&scroll);
    let error = gtk::Label::new(Some(&crate::i18n::gettext(
        "Enter one complete citation or math expression.",
    )));
    error.set_wrap(true);
    error.add_css_class("error");
    error.set_visible(false);
    content.append(&error);
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    let delete = gtk::Button::with_label(&crate::i18n::gettext("Delete"));
    let save = gtk::Button::with_label(&crate::i18n::gettext("Save"));
    save.add_css_class("suggested-action");
    actions.append(&delete);
    actions.append(&save);
    content.append(&actions);
    popover.set_child(Some(&content));
    popover.connect_closed(|popover| popover.unparent());

    {
        let save = save.downgrade();
        let error = error.downgrade();
        text.buffer().connect_changed(move |buffer| {
            let valid = VisualDocument::is_editable_element(&buffer_text(buffer));
            if let Some(save) = save.upgrade() {
                save.set_sensitive(valid);
            }
            if let Some(error) = error.upgrade() {
                error.set_visible(!valid);
            }
        });
    }
    let apply = {
        let source = source.downgrade();
        let runtime = runtime.clone();
        let finish = finish.clone();
        let popover = popover.downgrade();
        let range = range.clone();
        let previous = previous.clone();
        move |replacement: &str| {
            let Some(source) = source.upgrade() else {
                return;
            };
            let state = runtime.borrow();
            if state
                .visual_document
                .as_ref()
                .is_none_or(|projection| projection.source() != previous)
            {
                return;
            }
            let edit = prepare_projected_edit(
                &state,
                &buffer_text(&source),
                range.clone(),
                replacement,
                true,
            );
            drop(state);
            if let Some(edit) = edit {
                finish(edit);
                if let Some(popover) = popover.upgrade() {
                    popover.popdown();
                }
            }
        }
    };
    let apply = Rc::new(apply);
    {
        let apply = apply.clone();
        let text = text.downgrade();
        save.connect_clicked(move |_| {
            if let Some(text) = text.upgrade() {
                let replacement = buffer_text(&text.buffer());
                if VisualDocument::is_editable_element(&replacement) {
                    apply(&replacement);
                }
            }
        });
    }
    delete.connect_clicked(move |_| apply(""));
    popover.popup();
    text.grab_focus();
}

pub(super) fn install_visual_element_popover(
    view: &TextView,
    source: &sourceview5::Buffer,
    runtime: &Rc<RefCell<Runtime>>,
    finish: Rc<dyn Fn(VisualEdit)>,
) {
    let click = gtk::GestureClick::new();
    click.set_button(1);
    {
        let view = view.downgrade();
        let source = source.downgrade();
        let runtime = runtime.clone();
        let finish = finish.clone();
        click.connect_released(move |_, _, x, y| {
            let (Some(view), Some(source)) = (view.upgrade(), source.upgrade()) else {
                return;
            };
            if runtime.borrow().mode != EditorMode::Visual {
                return;
            }
            let buffer = view.buffer();
            let range = {
                let state = runtime.borrow();
                let Some(projection) = state.visual_document.as_ref() else {
                    return;
                };
                if buffer.selection_bounds().is_some() {
                    selected_element(projection, &buffer)
                } else {
                    let (x, y) = view.window_to_buffer_coords(
                        gtk::TextWindowType::Widget,
                        x as i32,
                        y as i32,
                    );
                    view.iter_at_position(x, y).and_then(|(iter, _)| {
                        element_at(projection, iter.offset().max(0) as usize)
                            .map(|span| span.visible.clone())
                    })
                }
            };
            if let Some(range) = range {
                show_element_editor(&view, &source, &runtime, &finish, range);
            }
        });
    }
    view.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    {
        let view_weak = view.downgrade();
        let source = source.downgrade();
        let runtime = runtime.clone();
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            if key != gtk::gdk::Key::Return && key != gtk::gdk::Key::KP_Enter {
                return gtk::glib::Propagation::Proceed;
            }
            let (Some(view), Some(source)) = (view_weak.upgrade(), source.upgrade()) else {
                return gtk::glib::Propagation::Proceed;
            };
            let buffer = view.buffer();
            let range = {
                let state = runtime.borrow();
                if state.mode != EditorMode::Visual {
                    return gtk::glib::Propagation::Proceed;
                }
                let Some(projection) = state.visual_document.as_ref() else {
                    return gtk::glib::Propagation::Proceed;
                };
                selected_element(projection, &buffer).or_else(|| {
                    if !modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                        return None;
                    }
                    let offset = buffer.iter_at_mark(&buffer.get_insert()).offset().max(0) as usize;
                    element_at(projection, offset).map(|span| span.visible.clone())
                })
            };
            if let Some(range) = range {
                show_element_editor(&view, &source, &runtime, &finish, range);
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
    }
    view.add_controller(keys);
}
