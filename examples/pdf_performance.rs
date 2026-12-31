#[cfg(feature = "poppler-preview")]
fn main() {
    use gtk::prelude::*;
    use ovenbird_core::pdf_preview::PdfPreview;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    fn find_scroll(widget: &gtk::Widget) -> Option<gtk::ScrolledWindow> {
        if let Some(scroll) = widget.downcast_ref::<gtk::ScrolledWindow>() {
            return Some(scroll.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(scroll) = find_scroll(&widget) {
                return Some(scroll);
            }
            child = widget.next_sibling();
        }
        None
    }

    let path = std::env::args_os().nth(1).expect("Pass a PDF path");
    gtk::init().expect("A graphical session is required");
    let preview = PdfPreview::new();
    let start = Instant::now();
    preview
        .open(std::path::Path::new(&path))
        .expect("Could not open PDF");
    println!("open: {:.2} ms", start.elapsed().as_secs_f64() * 1000.0);
    let scroll = find_scroll(&preview.widget().clone().upcast()).expect("Missing PDF scroll area");
    let window = gtk::Window::new();
    window.set_title(Some("Ovenbird PDF performance"));
    window.set_default_size(600, 800);
    window.set_child(Some(preview.widget()));
    window.present();

    let main_loop = gtk::glib::MainLoop::new(None, false);
    let steps = Rc::new(Cell::new(0));
    let loop_for_scroll = main_loop.clone();
    let adjustment = scroll.vadjustment();
    let started = Instant::now();
    gtk::glib::timeout_add_local(Duration::from_millis(16), move || {
        let step = steps.get() + 1;
        steps.set(step);
        let distance = (adjustment.upper() - adjustment.page_size()).max(0.0);
        adjustment.set_value(distance * f64::from(step) / 120.0);
        if step == 120 {
            println!("scroll: {:.2} ms", started.elapsed().as_secs_f64() * 1000.0);
            loop_for_scroll.quit();
            gtk::glib::ControlFlow::Break
        } else {
            gtk::glib::ControlFlow::Continue
        }
    });
    main_loop.run();
    window.close();
}

#[cfg(not(feature = "poppler-preview"))]
fn main() {
    eprintln!("Enable the poppler-preview feature to run this example.");
}
