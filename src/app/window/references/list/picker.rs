use super::*;

pub(in crate::app::window) fn show_citation_picker(state: Rc<State>) {
    show_reference_picker(state, ReferencePickerTarget::Latex);
}

pub(in crate::app::window) fn show_bibtex_reference_picker(state: Rc<State>) {
    show_reference_picker(state, ReferencePickerTarget::Bibtex);
}

pub(in crate::app::window) fn show_reference_picker(
    state: Rc<State>,
    target: ReferencePickerTarget,
) {
    show_page(&state, "editor");
    match target {
        ReferencePickerTarget::Latex if !supports_latex_document(&state) => {
            show_toast(
                &state,
                &tr("Open a LaTeX document before inserting a citation."),
            );
            return;
        }
        ReferencePickerTarget::Bibtex
            if current_file_kind(&state) != Some(ProjectFileKind::Bibtex) =>
        {
            show_toast(
                &state,
                &tr("Open a BibTeX file before adding a bibliographic reference."),
            );
            return;
        }
        _ => {}
    }
    let dialog = gtk::Dialog::builder()
        .title(tr(match target {
            ReferencePickerTarget::Latex => "Insert citation",
            ReferencePickerTarget::Bibtex => "Add bibliographic reference",
        }))
        .transient_for(&state.window)
        .modal(true)
        .build();
    dialog.add_button(&tr("Close"), gtk::ResponseType::Close);
    dialog.set_default_size(580, 560);
    let dialog_content = dialog.content_area();
    dialog_content.set_spacing(8);
    let query = gtk::SearchEntry::new();
    query.set_placeholder_text(Some(&tr("Search references…")));
    query.set_margin_top(10);
    query.set_margin_start(10);
    query.set_margin_end(10);
    dialog_content.append(&query);

    let insert_choice = Rc::new(Cell::new(LatexInsertChoice::Citation));
    let style_selector = if target == ReferencePickerTarget::Latex {
        let choice_row = gtk::FlowBox::new();
        choice_row.set_selection_mode(gtk::SelectionMode::None);
        choice_row.set_min_children_per_line(1);
        choice_row.set_max_children_per_line(2);
        choice_row.set_column_spacing(12);
        choice_row.set_margin_start(10);
        choice_row.set_margin_end(10);

        let citation_radio = gtk::CheckButton::with_label(&tr("Citation"));
        citation_radio.set_active(true);
        let bibliography_radio = gtk::CheckButton::with_label(&tr("Bibliographic reference"));
        bibliography_radio.set_group(Some(&citation_radio));
        choice_row.append(&citation_radio);
        choice_row.append(&bibliography_radio);
        dialog_content.append(&choice_row);

        let format_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        format_row.set_margin_start(10);
        format_row.set_margin_end(10);
        let format_label = gtk::Label::new(Some(&tr("Bibliographic reference format")));
        format_label.set_xalign(0.0);
        format_row.append(&format_label);
        let format_names = [
            tr("ABNT"),
            tr("MLA"),
            tr("AMS"),
            tr("APA 7"),
            tr("Chicago (author-date)"),
            tr("Harvard (author-date)"),
            tr("Vancouver"),
            tr("IEEE"),
        ];
        let format_name_refs = format_names.iter().map(String::as_str).collect::<Vec<_>>();
        let selector = gtk::DropDown::from_strings(&format_name_refs);
        selector.set_selected(0);
        selector.set_hexpand(true);
        format_row.append(&selector);
        format_row.set_visible(false);
        dialog_content.append(&format_row);

        let choice_for_citation = insert_choice.clone();
        citation_radio.connect_toggled(move |radio| {
            if radio.is_active() {
                choice_for_citation.set(LatexInsertChoice::Citation);
            }
        });
        let choice_for_bibliography = insert_choice.clone();
        bibliography_radio.connect_toggled(move |radio| {
            if radio.is_active() {
                choice_for_bibliography.set(LatexInsertChoice::Bibliography);
            }
            format_row.set_visible(radio.is_active());
        });
        Some(selector)
    } else {
        None
    };

    let entries = state.library.borrow().bibliography.entries.clone();
    let library_is_empty = entries.is_empty();
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    let rows = entries
        .into_iter()
        .map(glib::BoxedAnyObject::new)
        .collect::<Vec<_>>();
    store.splice(0, 0, &rows);

    let search_term = Rc::new(RefCell::new(String::new()));
    let term_for_filter = search_term.clone();
    let filter = gtk::CustomFilter::new(move |object| {
        let Some(object) = object.downcast_ref::<glib::BoxedAnyObject>() else {
            return false;
        };
        reference_picker_entry_matches_normalized(
            &object.borrow::<BibEntry>(),
            &term_for_filter.borrow(),
        )
    });
    let filtered_model = gtk::FilterListModel::new(Some(store), Some(filter.clone()));
    filtered_model.set_incremental(false);
    let selection = gtk::NoSelection::new(Some(filtered_model.clone()));
    let list = gtk::ListView::new(Some(selection), None::<gtk::ListItemFactory>);
    list.set_show_separators(true);
    list.set_margin_start(10);
    list.set_margin_end(10);
    setup_reference_picker_list(
        &list,
        &state,
        &dialog,
        target,
        insert_choice,
        style_selector,
    );

    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .child(&list)
        .build();
    let list_stack = gtk::Stack::new();
    list_stack.set_vexpand(true);
    list_stack.add_named(&scroll, Some("results"));
    let empty_page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    empty_page.set_halign(gtk::Align::Center);
    empty_page.set_valign(gtk::Align::Center);
    let empty = gtk::Label::new(Some(&tr("No matching references")));
    empty.add_css_class("dim-label");
    empty_page.append(&empty);
    if library_is_empty {
        let add = labeled_button("list-add-symbolic", &tr("Add reference"));
        let state_for_add = state.clone();
        let dialog_for_add = dialog.downgrade();
        add.connect_clicked(move |_| {
            if let Some(dialog) = dialog_for_add.upgrade() {
                dialog.close();
            }
            show_page(
                &state_for_add,
                if target == ReferencePickerTarget::Latex {
                    "references"
                } else {
                    "editor"
                },
            );
            edit_reference(&state_for_add, None);
        });
        empty_page.append(&add);

        let import = labeled_button("document-open-symbolic", &tr("Import BibTeX"));
        let state_for_import = state.clone();
        let dialog_for_import = dialog.downgrade();
        import.connect_clicked(move |_| {
            if let Some(dialog) = dialog_for_import.upgrade() {
                dialog.close();
            }
            show_page(
                &state_for_import,
                if target == ReferencePickerTarget::Latex {
                    "references"
                } else {
                    "editor"
                },
            );
            import_bibtex(state_for_import.clone());
        });
        empty_page.append(&import);
    }
    list_stack.add_named(&empty_page, Some("empty"));
    let list_stack_for_changes = list_stack.downgrade();
    filtered_model.connect_items_changed(move |model, _, _, _| {
        if let Some(list_stack) = list_stack_for_changes.upgrade() {
            list_stack.set_visible_child_name(if model.n_items() == 0 {
                "empty"
            } else {
                "results"
            });
        }
    });
    list_stack.set_visible_child_name(if filtered_model.n_items() == 0 {
        "empty"
    } else {
        "results"
    });
    dialog_content.append(&list_stack);

    let filter_for_search = filter.clone();
    let search_for_entry = search_term.clone();
    query.connect_search_changed(move |entry| {
        *search_for_entry.borrow_mut() = entry.text().trim().to_lowercase();
        filter_for_search.changed(gtk::FilterChange::Different);
    });
    dialog.connect_response(|dialog, _| dialog.close());
    dialog.present();
}

fn setup_reference_picker_list(
    list: &gtk::ListView,
    state: &Rc<State>,
    dialog: &gtk::Dialog,
    target: ReferencePickerTarget,
    insert_choice: Rc<Cell<LatexInsertChoice>>,
    style_selector: Option<gtk::DropDown>,
) {
    let factory = gtk::SignalListItemFactory::new();
    let state_for_setup = Rc::downgrade(state);
    let dialog_for_setup = dialog.downgrade();
    factory.connect_setup(move |_, object| {
        let Some(item) = object.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let button = gtk::Button::new();
        button.set_has_frame(false);
        button.set_halign(gtk::Align::Fill);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
        content.set_hexpand(true);
        let title_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let title = gtk::Label::new(None);
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.set_wrap(true);
        title.add_css_class("heading");
        title_row.append(&title);
        let key = gtk::Label::new(None);
        key.add_css_class("dim-label");
        key.set_valign(gtk::Align::Start);
        title_row.append(&key);
        content.append(&title_row);
        let authors = gtk::Label::new(None);
        authors.set_xalign(0.0);
        authors.set_hexpand(true);
        authors.set_wrap(true);
        authors.add_css_class("dim-label");
        content.append(&authors);
        let entry_type = gtk::Label::new(None);
        entry_type.set_xalign(0.0);
        entry_type.add_css_class("dim-label");
        content.append(&entry_type);
        button.set_child(Some(&content));
        item.set_child(Some(&button));

        let item_for_click = item.downgrade();
        let state_for_click = state_for_setup.clone();
        let dialog_for_click = dialog_for_setup.clone();
        let insert_choice = insert_choice.clone();
        let style_selector = style_selector.clone();
        button.connect_clicked(move |_| {
            let (Some(state), Some(item)) = (state_for_click.upgrade(), item_for_click.upgrade())
            else {
                return;
            };
            let Some(entry) = reference_picker_entry(&item) else {
                return;
            };
            let result = match target {
                ReferencePickerTarget::Latex => match insert_choice.get() {
                    LatexInsertChoice::Citation => insert_latex_citation(&state, &entry),
                    LatexInsertChoice::Bibliography => {
                        let style = style_selector
                            .as_ref()
                            .map(|selector| reference_style_from_index(selector.selected()))
                            .unwrap_or(bibtex::ReferenceStyle::Abnt);
                        insert_latex_bibliography_reference(&state, &entry, style)
                    }
                },
                ReferencePickerTarget::Bibtex => insert_bibtex_reference(&state, &entry),
            };
            if let Err(error) = result {
                show_toast(
                    &state,
                    &format!(
                        "{}: {error}",
                        tr(match target {
                            ReferencePickerTarget::Latex => {
                                "Could not add the reference to the document"
                            }
                            ReferencePickerTarget::Bibtex => {
                                "Could not add the reference to the BibTeX file"
                            }
                        })
                    ),
                );
                return;
            }
            if let Some(dialog) = dialog_for_click.upgrade() {
                dialog.close();
            }
            show_page(&state, "editor");
        });
    });
    factory.connect_bind(|_, object| {
        let Some(item) = object.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        bind_reference_picker_list_item(item);
    });
    list.set_factory(Some(&factory));
}

fn reference_picker_entry(item: &gtk::ListItem) -> Option<BibEntry> {
    let object = item.item()?.downcast::<glib::BoxedAnyObject>().ok()?;
    let entry = object.borrow::<BibEntry>().clone();
    Some(entry)
}

fn bind_reference_picker_list_item(item: &gtk::ListItem) {
    let Some(entry) = reference_picker_entry(item) else {
        return;
    };
    let Some(button) = item
        .child()
        .and_then(|child| child.downcast::<gtk::Button>().ok())
    else {
        return;
    };
    let Some(content) = button
        .child()
        .and_then(|child| child.downcast::<gtk::Box>().ok())
    else {
        return;
    };
    let Some(title_row) = content
        .first_child()
        .and_then(|child| child.downcast::<gtk::Box>().ok())
    else {
        return;
    };
    let Some(title) = title_row
        .first_child()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    else {
        return;
    };
    let Some(key) = title
        .next_sibling()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    else {
        return;
    };
    let Some(authors) = title_row
        .next_sibling()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    else {
        return;
    };
    let Some(entry_type) = authors
        .next_sibling()
        .and_then(|child| child.downcast::<gtk::Label>().ok())
    else {
        return;
    };

    let display_title = bibtex::display_bibtex_text(if entry.get("title").is_empty() {
        &entry.key
    } else {
        entry.get("title")
    });
    title.set_text(&display_title);
    key.set_text(&entry.key);
    let author_value = if entry.get("author").trim().is_empty() {
        entry.get("editor")
    } else {
        entry.get("author")
    };
    let author_text = bibtex::display_bibtex_names(author_value).join(" · ");
    authors.set_text(&author_text);
    authors.set_visible(!author_text.is_empty());
    let type_label = bibtex::reference_type_label(&entry.entry_type);
    entry_type.set_text(&tr("Type: %s").replacen("%s", &type_label, 1));
}

#[cfg(test)]
fn reference_picker_entry_matches(entry: &BibEntry, term: &str) -> bool {
    reference_picker_entry_matches_normalized(entry, &term.trim().to_lowercase())
}

fn reference_picker_entry_matches_normalized(entry: &BibEntry, term: &str) -> bool {
    bibtex::entry_matches_search_normalized(entry, term)
        || bibtex::reference_type_label(&entry.entry_type)
            .to_lowercase()
            .contains(term)
        || entry.entry_type.to_lowercase().contains(term)
}

#[cfg(test)]
mod tests {
    use super::reference_picker_entry_matches;
    use crate::bibtex::{self, BibEntry};

    #[test]
    fn reference_picker_search_matches_content_type_and_normalized_queries() {
        let mut entry = BibEntry::new("article", "Knuth1984");
        entry.set("title", "TeX: The Program");

        assert!(reference_picker_entry_matches(&entry, "  KNUTH1984  "));
        assert!(reference_picker_entry_matches(&entry, "program"));

        let type_label = bibtex::reference_type_label(&entry.entry_type).to_lowercase();
        assert!(reference_picker_entry_matches(&entry, &type_label));
        assert!(!reference_picker_entry_matches(&entry, "unrelated query"));
    }
}
