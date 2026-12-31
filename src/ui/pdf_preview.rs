use gtk::prelude::*;
use std::cell::Cell;
#[cfg(feature = "poppler-preview")]
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

#[cfg(feature = "poppler-preview")]
mod poppler {
    use gtk::gio::prelude::FileExt;
    use gtk::glib::{self, translate::*};
    use std::ffi::{c_char, CString};
    use std::path::Path;

    #[repr(C)]
    pub struct Document {
        _private: [u8; 0],
    }
    #[repr(C)]
    pub struct Page {
        _private: [u8; 0],
    }

    #[link(name = "poppler-glib")]
    unsafe extern "C" {
        fn poppler_document_get_type() -> glib::ffi::GType;
        fn poppler_page_get_type() -> glib::ffi::GType;
        fn poppler_document_new_from_file(
            uri: *const c_char,
            password: *const c_char,
            error: *mut *mut glib::ffi::GError,
        ) -> *mut Document;
        fn poppler_document_get_n_pages(document: *mut Document) -> i32;
        fn poppler_document_get_page(document: *mut Document, index: i32) -> *mut Page;
        fn poppler_page_get_size(page: *mut Page, width: *mut f64, height: *mut f64);
        fn poppler_page_render(page: *mut Page, cairo: *mut gtk::cairo::ffi::cairo_t);
    }

    glib::wrapper! {
        pub struct PdfDocument(Object<Document>);
        match fn {
            type_ => || poppler_document_get_type(),
        }
    }

    glib::wrapper! {
        pub struct PdfPage(Object<Page>);
        match fn {
            type_ => || poppler_page_get_type(),
        }
    }

    impl PdfDocument {
        pub fn open(path: &Path) -> Result<Self, String> {
            let uri = gtk::gio::File::for_path(path).uri();
            let uri = CString::new(uri.as_str()).map_err(|error| error.to_string())?;
            let mut error = std::ptr::null_mut();
            let document = unsafe {
                poppler_document_new_from_file(uri.as_ptr(), std::ptr::null(), &mut error)
            };
            if document.is_null() {
                if error.is_null() {
                    return Err("Poppler could not open the PDF.".to_owned());
                }
                let error: glib::Error = unsafe { from_glib_full(error) };
                return Err(error.to_string());
            }
            Ok(unsafe { from_glib_full(document) })
        }

        pub fn page_count(&self) -> i32 {
            unsafe { poppler_document_get_n_pages(self.to_glib_none().0) }
        }

        pub fn page(&self, index: i32) -> Option<PdfPage> {
            let page = unsafe { poppler_document_get_page(self.to_glib_none().0, index) };
            (!page.is_null()).then(|| unsafe { from_glib_full(page) })
        }
    }

    impl PdfPage {
        pub fn size(&self) -> (f64, f64) {
            let (mut width, mut height) = (0.0, 0.0);
            unsafe { poppler_page_get_size(self.to_glib_none().0, &mut width, &mut height) };
            (width, height)
        }

        pub fn render(&self, context: &gtk::cairo::Context) {
            unsafe { poppler_page_render(self.to_glib_none().0, context.to_raw_none()) };
        }
    }
}

pub struct PdfPreview {
    root: gtk::Box,
    message: gtk::Label,
    page_label: gtk::Label,
    stack: gtk::Stack,
    #[cfg(feature = "poppler-preview")]
    drawing: gtk::DrawingArea,
    #[cfg(feature = "poppler-preview")]
    content: gtk::Box,
    #[cfg(feature = "poppler-preview")]
    scroll: gtk::ScrolledWindow,
    previous: gtk::Button,
    next: gtk::Button,
    #[cfg(feature = "poppler-preview")]
    document: Rc<RefCell<Option<poppler::PdfDocument>>>,
    #[cfg(feature = "poppler-preview")]
    page_sizes: Rc<RefCell<Vec<(f64, f64)>>>,
    #[cfg(feature = "poppler-preview")]
    page_layouts: Rc<RefCell<Vec<PageLayout>>>,
    #[cfg(feature = "poppler-preview")]
    zoom_factor: Rc<Cell<f64>>,
    page_index: Rc<Cell<i32>>,
    page_count: Rc<Cell<i32>>,
}

#[cfg(feature = "poppler-preview")]
#[derive(Clone, Copy)]
struct PageLayout {
    index: i32,
    top: f64,
    width: f64,
    height: f64,
    scale: f64,
}

#[cfg(feature = "poppler-preview")]
const PAGE_MARGIN: f64 = 12.0;
#[cfg(feature = "poppler-preview")]
const PAGE_GAP: f64 = 24.0;
const PDF_CONTENT_WIDTH: i32 = 420;
#[cfg(feature = "poppler-preview")]
const MIN_ZOOM: f64 = 0.5;
#[cfg(feature = "poppler-preview")]
const MAX_ZOOM: f64 = 3.0;
#[cfg(feature = "poppler-preview")]
const ZOOM_STEP: f64 = 0.1;

#[cfg(feature = "poppler-preview")]
fn update_zoom_controls(
    zoom_factor: &Cell<f64>,
    value: f64,
    zoom_label: &gtk::Label,
    zoom_out: &gtk::Button,
    zoom_in: &gtk::Button,
) {
    let value = value.clamp(MIN_ZOOM, MAX_ZOOM);
    zoom_factor.set(value);
    zoom_label.set_label(&format!("{}%", (value * 100.0).round() as i32));
    zoom_out.set_sensitive(value > MIN_ZOOM);
    zoom_in.set_sensitive(value < MAX_ZOOM);
}

#[cfg(feature = "poppler-preview")]
fn update_page_layouts(
    page_sizes: &[(f64, f64)],
    page_layouts: &RefCell<Vec<PageLayout>>,
    zoom: f64,
    content: &gtk::Box,
) {
    let (layouts, height) = page_layouts_for_zoom(page_sizes, zoom);
    *page_layouts.borrow_mut() = layouts;
    content.set_size_request(
        (PDF_CONTENT_WIDTH as f64 * zoom.max(1.0)).ceil() as i32,
        height,
    );
}

#[cfg(feature = "poppler-preview")]
fn update_visible_page(
    adjustment: &gtk::Adjustment,
    layouts: &[PageLayout],
    page_index: &Cell<i32>,
    page_count: i32,
    page_label: &gtk::Label,
    previous: &gtk::Button,
    next: &gtk::Button,
) {
    if page_count <= 0 {
        return;
    }

    let probe_y = adjustment.value() + adjustment.page_size() / 2.0;
    let visible_page = visible_page_layout(layouts, probe_y);
    if let Some(layout) = visible_page {
        let index = layout.index;
        page_index.set(index);
        page_label.set_label(&format!("{} / {page_count}", index + 1));
        previous.set_sensitive(index > 0);
        next.set_sensitive(index + 1 < page_count);
    }
}

#[cfg(feature = "poppler-preview")]
fn page_layouts_for_zoom(page_sizes: &[(f64, f64)], zoom: f64) -> (Vec<PageLayout>, i32) {
    let available_width = (PDF_CONTENT_WIDTH as f64 - 32.0).max(42.0);
    let mut top = PAGE_MARGIN;
    let layouts = page_sizes
        .iter()
        .enumerate()
        .map(|(index, (page_width, page_height))| {
            let (display_width, display_height, scale) = if page_width.is_finite()
                && page_height.is_finite()
                && *page_width > 0.0
                && *page_height > 0.0
            {
                let scale = (available_width / page_width).clamp(0.1, 1.0) * zoom;
                (page_width * scale, page_height * scale, scale)
            } else {
                (0.0, 0.0, 0.0)
            };
            let layout = PageLayout {
                index: index as i32,
                top,
                width: display_width,
                height: display_height,
                scale,
            };
            top += display_height + PAGE_GAP;
            layout
        })
        .collect();
    let content_height = (top - PAGE_GAP + PAGE_MARGIN).ceil().max(600.0) as i32;
    (layouts, content_height)
}

#[cfg(feature = "poppler-preview")]
fn visible_page_layout(layouts: &[PageLayout], probe_y: f64) -> Option<&PageLayout> {
    let first_candidate = first_layout_reaching_y(layouts, probe_y, PAGE_GAP / 2.0);
    layouts
        .iter()
        .skip(first_candidate)
        .find(|layout| {
            layout.height > 0.0 && probe_y <= layout.top + layout.height + PAGE_GAP / 2.0
        })
        .or_else(|| layouts.last())
}

#[cfg(feature = "poppler-preview")]
fn first_layout_reaching_y(layouts: &[PageLayout], y: f64, trailing_space: f64) -> usize {
    layouts.partition_point(|layout| layout.top + layout.height + trailing_space < y)
}

impl Default for PdfPreview {
    fn default() -> Self {
        Self::new()
    }
}

impl PdfPreview {
    pub fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("ovenbird-pdf-preview");
        let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        toolbar.set_margin_start(8);
        toolbar.set_margin_end(8);
        toolbar.set_margin_top(6);
        toolbar.set_margin_bottom(6);
        let previous = gtk::Button::from_icon_name("go-up-symbolic");
        previous.set_tooltip_text(Some(&tr("Previous page")));
        let page_label = gtk::Label::new(Some("PDF"));
        page_label.set_hexpand(true);
        let next = gtk::Button::from_icon_name("go-down-symbolic");
        next.set_tooltip_text(Some(&tr("Next page")));
        toolbar.append(&previous);
        toolbar.append(&page_label);
        toolbar.append(&next);
        #[cfg(feature = "poppler-preview")]
        let (zoom_factor, zoom_out, zoom_label, zoom_in) = {
            let zoom_out = gtk::Button::from_icon_name("zoom-out-symbolic");
            zoom_out.set_tooltip_text(Some(&tr("Zoom out")));
            let zoom_label = gtk::Label::new(Some("100%"));
            zoom_label.set_width_chars(5);
            zoom_label.set_xalign(0.5);
            let zoom_in = gtk::Button::from_icon_name("zoom-in-symbolic");
            zoom_in.set_tooltip_text(Some(&tr("Zoom in")));
            let separator = gtk::Separator::new(gtk::Orientation::Vertical);
            toolbar.append(&separator);
            toolbar.append(&zoom_out);
            toolbar.append(&zoom_label);
            toolbar.append(&zoom_in);
            (Rc::new(Cell::new(1.0)), zoom_out, zoom_label, zoom_in)
        };
        root.append(&toolbar);

        let stack = gtk::Stack::builder().hexpand(true).vexpand(true).build();
        let message = gtk::Label::new(Some(&tr("The compiled PDF will appear here")));
        message.set_wrap(true);
        message.add_css_class("dim-label");
        stack.add_named(&message, Some("empty"));
        #[cfg(not(feature = "poppler-preview"))]
        let drawing = gtk::DrawingArea::builder()
            .content_width(PDF_CONTENT_WIDTH)
            .content_height(600)
            .hexpand(true)
            .halign(gtk::Align::Center)
            .build();
        #[cfg(not(feature = "poppler-preview"))]
        drawing.add_css_class("ovenbird-pdf-canvas");
        #[cfg(not(feature = "poppler-preview"))]
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Automatic)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .child(&drawing)
            .build();
        #[cfg(not(feature = "poppler-preview"))]
        stack.add_named(&scroll, Some("pdf"));
        #[cfg(feature = "poppler-preview")]
        let (content, scroll, drawing) = {
            let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
            content.set_size_request(PDF_CONTENT_WIDTH, 600);
            let scroll = gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Automatic)
                .vscrollbar_policy(gtk::PolicyType::Automatic)
                .vexpand(true)
                .child(&content)
                .build();
            scroll.add_css_class("ovenbird-pdf-canvas");
            let drawing = gtk::DrawingArea::builder()
                .hexpand(true)
                .vexpand(true)
                .can_target(false)
                .build();
            // Keep the drawing area viewport-sized even for very long documents.
            let overlay = gtk::Overlay::new();
            overlay.set_child(Some(&scroll));
            overlay.add_overlay(&drawing);
            overlay.set_clip_overlay(&drawing, true);
            stack.add_named(&overlay, Some("pdf"));
            (content, scroll, drawing)
        };
        stack.set_visible_child_name("empty");
        root.append(&stack);

        let page_index = Rc::new(Cell::new(0));
        let page_count = Rc::new(Cell::new(0));
        #[cfg(feature = "poppler-preview")]
        let document: Rc<RefCell<Option<poppler::PdfDocument>>> = Rc::new(RefCell::new(None));
        #[cfg(feature = "poppler-preview")]
        let page_sizes = Rc::new(RefCell::new(Vec::new()));
        #[cfg(feature = "poppler-preview")]
        let page_layouts = Rc::new(RefCell::new(Vec::new()));

        #[cfg(feature = "poppler-preview")]
        {
            let document = document.clone();
            let page_layouts = page_layouts.clone();
            let horizontal = scroll.hadjustment().downgrade();
            let vertical = scroll.vadjustment().downgrade();
            drawing.set_draw_func(move |_, context, _, _| {
                let document = document.borrow();
                let Some(document) = document.as_ref() else {
                    return;
                };
                let (Some(horizontal), Some(vertical)) = (horizontal.upgrade(), vertical.upgrade())
                else {
                    return;
                };
                let clip_top = vertical.value();
                let clip_bottom = clip_top + vertical.page_size();
                let _ = context.save();
                context.rectangle(0.0, 0.0, horizontal.page_size(), vertical.page_size());
                context.clip();
                let page_layouts = page_layouts.borrow();
                let first_visible = first_layout_reaching_y(&page_layouts, clip_top, 0.0);
                for layout in page_layouts.iter().skip(first_visible).copied() {
                    if layout.top > clip_bottom {
                        break;
                    }
                    if layout.height <= 0.0 || layout.top + layout.height < clip_top {
                        continue;
                    }
                    let left = (horizontal.upper() - layout.width) / 2.0 - horizontal.value();
                    let top = layout.top - clip_top;
                    let Some(page) = document.page(layout.index) else {
                        continue;
                    };
                    let _ = context.save();
                    context.set_source_rgb(1.0, 1.0, 1.0);
                    context.rectangle(left, top, layout.width, layout.height);
                    let _ = context.fill();
                    context.rectangle(left, top, layout.width, layout.height);
                    context.clip();
                    context.translate(left, top);
                    context.scale(layout.scale, layout.scale);
                    page.render(context);
                    let _ = context.restore();
                }
                let _ = context.restore();
            });
        }

        #[cfg(feature = "poppler-preview")]
        {
            for (button, step) in [(&zoom_out, -ZOOM_STEP), (&zoom_in, ZOOM_STEP)] {
                let zoom_factor = zoom_factor.clone();
                let zoom_label = zoom_label.downgrade();
                let zoom_out = zoom_out.downgrade();
                let zoom_in = zoom_in.downgrade();
                let content = content.downgrade();
                let drawing = drawing.downgrade();
                let page_sizes = page_sizes.clone();
                let page_layouts = page_layouts.clone();
                button.connect_clicked(move |_| {
                    let (Some(label), Some(out), Some(inside), Some(content), Some(drawing)) = (
                        zoom_label.upgrade(),
                        zoom_out.upgrade(),
                        zoom_in.upgrade(),
                        content.upgrade(),
                        drawing.upgrade(),
                    ) else {
                        return;
                    };
                    update_zoom_controls(
                        &zoom_factor,
                        zoom_factor.get() + step,
                        &label,
                        &out,
                        &inside,
                    );
                    update_page_layouts(
                        &page_sizes.borrow(),
                        &page_layouts,
                        zoom_factor.get(),
                        &content,
                    );
                    drawing.queue_draw();
                });
            }
        }

        #[cfg(feature = "poppler-preview")]
        {
            let value_adjustment = scroll.vadjustment();
            let page_index_value = page_index.clone();
            let page_count_value = page_count.clone();
            let page_layouts_value = page_layouts.clone();
            let page_label_value = page_label.clone();
            let previous_value = previous.clone();
            let next_value = next.clone();
            let drawing_value = drawing.downgrade();
            value_adjustment.connect_value_changed(move |adjustment| {
                if let Some(drawing) = drawing_value.upgrade() {
                    drawing.queue_draw();
                }
                update_visible_page(
                    adjustment,
                    &page_layouts_value.borrow(),
                    &page_index_value,
                    page_count_value.get(),
                    &page_label_value,
                    &previous_value,
                    &next_value,
                );
            });

            let page_index_changed = page_index.clone();
            let page_count_changed = page_count.clone();
            let page_layouts_changed = page_layouts.clone();
            let page_label_changed = page_label.clone();
            let previous_changed = previous.clone();
            let next_changed = next.clone();
            let drawing_changed = drawing.downgrade();
            value_adjustment.connect_changed(move |adjustment| {
                if let Some(drawing) = drawing_changed.upgrade() {
                    drawing.queue_draw();
                }
                update_visible_page(
                    adjustment,
                    &page_layouts_changed.borrow(),
                    &page_index_changed,
                    page_count_changed.get(),
                    &page_label_changed,
                    &previous_changed,
                    &next_changed,
                );
            });

            let horizontal = scroll.hadjustment();
            let drawing_value = drawing.downgrade();
            horizontal.connect_value_changed(move |_| {
                if let Some(drawing) = drawing_value.upgrade() {
                    drawing.queue_draw();
                }
            });
            let drawing_changed = drawing.downgrade();
            horizontal.connect_changed(move |_| {
                if let Some(drawing) = drawing_changed.upgrade() {
                    drawing.queue_draw();
                }
            });

            let page_layouts_prev = page_layouts.clone();
            let page_index_prev = page_index.clone();
            let previous_adjustment = scroll.vadjustment().downgrade();
            previous.connect_clicked(move |_| {
                let index = (page_index_prev.get() - 1).max(0) as usize;
                if let Some(layout) = page_layouts_prev.borrow().get(index) {
                    if let Some(adjustment) = previous_adjustment.upgrade() {
                        adjustment.set_value((layout.top - PAGE_MARGIN).max(0.0));
                    }
                }
            });

            let page_layouts_next = page_layouts.clone();
            let page_index_next = page_index.clone();
            let page_count_next = page_count.clone();
            let next_adjustment = scroll.vadjustment().downgrade();
            next.connect_clicked(move |_| {
                let index = (page_index_next.get() + 1).min(page_count_next.get() - 1) as usize;
                if let Some(layout) = page_layouts_next.borrow().get(index) {
                    if let Some(adjustment) = next_adjustment.upgrade() {
                        adjustment.set_value((layout.top - PAGE_MARGIN).max(0.0));
                    }
                }
            });
        }

        #[cfg(not(feature = "poppler-preview"))]
        {
            let page_label_prev = page_label.clone();
            let page_index_prev = page_index.clone();
            let page_count_prev = page_count.clone();
            let drawing_prev = drawing.clone();
            let next_prev = next.clone();
            previous.connect_clicked(move |button| {
                let index = (page_index_prev.get() - 1).max(0);
                page_index_prev.set(index);
                page_label_prev.set_label(&format!("{} / {}", index + 1, page_count_prev.get()));
                button.set_sensitive(index > 0);
                next_prev.set_sensitive(index + 1 < page_count_prev.get());
                drawing_prev.queue_draw();
            });
            let page_label_next = page_label.clone();
            let page_index_next = page_index.clone();
            let page_count_next = page_count.clone();
            let drawing_next = drawing.clone();
            let previous_next = previous.clone();
            next.connect_clicked(move |button| {
                let index = (page_index_next.get() + 1).min(page_count_next.get() - 1);
                page_index_next.set(index);
                page_label_next.set_label(&format!("{} / {}", index + 1, page_count_next.get()));
                previous_next.set_sensitive(index > 0);
                button.set_sensitive(index + 1 < page_count_next.get());
                drawing_next.queue_draw();
            });
        }
        previous.set_sensitive(false);
        next.set_sensitive(false);

        Self {
            root,
            message,
            page_label,
            stack,
            #[cfg(feature = "poppler-preview")]
            drawing,
            #[cfg(feature = "poppler-preview")]
            content,
            #[cfg(feature = "poppler-preview")]
            scroll,
            previous,
            next,
            #[cfg(feature = "poppler-preview")]
            document,
            #[cfg(feature = "poppler-preview")]
            page_sizes,
            #[cfg(feature = "poppler-preview")]
            page_layouts,
            #[cfg(feature = "poppler-preview")]
            zoom_factor,
            page_index,
            page_count,
        }
    }

    pub fn widget(&self) -> &gtk::Box {
        &self.root
    }

    pub fn set_message(&self, message: &str) {
        #[cfg(feature = "poppler-preview")]
        self.document.borrow_mut().take();
        #[cfg(feature = "poppler-preview")]
        self.page_sizes.borrow_mut().clear();
        #[cfg(feature = "poppler-preview")]
        self.page_layouts.borrow_mut().clear();
        self.page_index.set(0);
        self.page_count.set(0);
        self.message.set_label(message);
        self.page_label.set_label("PDF");
        self.previous.set_sensitive(false);
        self.next.set_sensitive(false);
        self.stack.set_visible_child_name("empty");
    }

    pub fn open(&self, path: &Path) -> Result<(), String> {
        #[cfg(feature = "poppler-preview")]
        {
            let document = poppler::PdfDocument::open(path)?;
            let count = document.page_count();
            if count <= 0 {
                return Err(tr("The PDF has no pages."));
            }
            let page_sizes: Vec<_> = (0..count)
                .map(|index| {
                    document
                        .page(index)
                        .map(|page| page.size())
                        .unwrap_or((0.0, 0.0))
                })
                .collect();
            *self.document.borrow_mut() = Some(document);
            *self.page_sizes.borrow_mut() = page_sizes;
            update_page_layouts(
                &self.page_sizes.borrow(),
                &self.page_layouts,
                self.zoom_factor.get(),
                &self.content,
            );
            self.page_index.set(0);
            self.page_count.set(count);
            self.page_label.set_label(&format!("1 / {count}"));
            self.previous.set_sensitive(false);
            self.next.set_sensitive(count > 1);
            self.stack.set_visible_child_name("pdf");
            self.scroll.vadjustment().set_value(0.0);
            self.drawing.queue_draw();
            Ok(())
        }

        #[cfg(not(feature = "poppler-preview"))]
        {
            let uri = gtk::gio::File::for_path(path).uri();
            gtk::gio::AppInfo::launch_default_for_uri(&uri, None::<&gtk::gio::AppLaunchContext>)
                .map_err(|error| error.to_string())?;
            self.set_message(&tr("PDF opened in the default viewer"));
            Ok(())
        }
    }
}

#[cfg(all(test, feature = "poppler-preview"))]
mod tests {
    use super::{first_layout_reaching_y, page_layouts_for_zoom, visible_page_layout, PAGE_GAP};

    #[test]
    fn page_layouts_preserve_sizes_spacing_and_minimum_content_height() {
        let (layouts, content_height) =
            page_layouts_for_zoom(&[(612.0, 792.0), (306.0, 396.0)], 1.0);

        assert_eq!(layouts.len(), 2);
        assert_eq!(layouts[0].top, 12.0);
        assert_eq!(layouts[0].width, 388.0);
        assert!((layouts[0].height - 502.117_647_058_823_54).abs() < 0.001);
        assert!((layouts[1].top - (layouts[0].top + layouts[0].height + PAGE_GAP)).abs() < 0.001);
        assert_eq!(layouts[1].width, 306.0);
        assert_eq!(layouts[1].height, 396.0);
        assert_eq!(content_height, 947);

        let (_, empty_content_height) = page_layouts_for_zoom(&[], 1.0);
        assert_eq!(empty_content_height, 600);
    }

    #[test]
    fn binary_page_lookup_matches_linear_lookup_across_gaps_and_invalid_pages() {
        let (layouts, _) = page_layouts_for_zoom(
            &[(612.0, 792.0), (0.0, 0.0), (306.0, 396.0), (612.0, 792.0)],
            1.0,
        );

        for probe_y in (-10..=2_000).step_by(7).map(f64::from) {
            let expected = layouts
                .iter()
                .find(|layout| {
                    layout.height > 0.0 && probe_y <= layout.top + layout.height + PAGE_GAP / 2.0
                })
                .or_else(|| layouts.last())
                .map(|layout| layout.index);
            let actual = visible_page_layout(&layouts, probe_y).map(|layout| layout.index);
            assert_eq!(actual, expected, "probe_y={probe_y}");

            let expected_first_intersecting = layouts
                .iter()
                .position(|layout| layout.top + layout.height >= probe_y)
                .unwrap_or(layouts.len());
            assert_eq!(
                first_layout_reaching_y(&layouts, probe_y, 0.0),
                expected_first_intersecting,
                "clip_top={probe_y}"
            );
        }
    }
}

fn tr(message: &str) -> String {
    crate::i18n::gettext(message)
}
