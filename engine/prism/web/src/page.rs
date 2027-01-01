//! Finds and changes elements of the page.

use std::hash::{DefaultHasher, Hash, Hasher};

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Document, Element, FocusOptions, HtmlElement, HtmlInputElement, HtmlSelectElement, NodeList,
    Window,
};

pub fn window() -> Window {
    web_sys::window().expect("the game runs on a page")
}

pub fn document() -> Document {
    window().document().expect("a window has a document")
}

/// An element of a type. `None` if there is none that fits the selector.
pub fn find<T: JsCast>(selector: &str) -> Option<T> {
    let found = document().query_selector(selector).ok()??;
    found.dyn_into().ok()
}

/// As `find`, within another element.
pub fn find_in<T: JsCast>(root: &Element, selector: &str) -> Option<T> {
    root.query_selector(selector).ok()??.dyn_into().ok()
}

pub fn all<T: JsCast>(selector: &str) -> Vec<T> {
    listed(document().query_selector_all(selector))
}

/// As `all`, within another element.
pub fn all_in<T: JsCast>(root: &Element, selector: &str) -> Vec<T> {
    listed(root.query_selector_all(selector))
}

fn listed<T: JsCast>(found: Result<NodeList, JsValue>) -> Vec<T> {
    let Ok(found) = found else {
        return Vec::new();
    };
    (0..found.length())
        .filter_map(|at| found.item(at)?.dyn_into().ok())
        .collect()
}

/// Leaves the element alone if it has the text already.
pub fn write(selector: &str, text: &str) {
    if let Some(element) = find(selector) {
        write_to(&element, text);
    }
}

pub fn write_to(element: &Element, text: &str) {
    if element.text_content().as_deref() != Some(text) {
        element.set_text_content(Some(text));
    }
}

pub fn write_html(selector: &str, html: &str) {
    if let Some(element) = find::<Element>(selector) {
        element.set_inner_html(html);
    }
}

/// The same, but leaves what is there if it would not change, so that buttons in it keep the
/// focus and clicks.
pub fn refresh_html(selector: &str, html: &str) {
    const STAMP: &str = "data-stamp";
    let Some(element) = find::<Element>(selector) else {
        return;
    };
    let mut hasher = DefaultHasher::new();
    html.hash(&mut hasher);
    let stamp = hasher.finish().to_string();
    if element.get_attribute(STAMP).as_ref() != Some(&stamp) {
        element.set_inner_html(html);
        set_attribute(&element, STAMP, &stamp);
    }
}

pub fn focus(selector: &str) {
    if let Some(element) = find::<HtmlElement>(selector) {
        focus_on(&element);
    }
}

/// Only fails for what cannot have the focus.
pub fn focus_on(element: &HtmlElement) {
    let _ = element.focus();
}

/// Without moving the page.
pub fn focus_quietly(element: &HtmlElement) {
    let options = FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
}

pub fn set_class(element: &Element, class: &str, is_on: bool) {
    // Only fails for names with spaces.
    let _ = element.class_list().toggle_with_force(class, is_on);
}

pub fn set_attribute(element: &Element, name: &str, value: &str) {
    if element.get_attribute(name).as_deref() != Some(value) {
        // Only fails for names that are not allowed.
        let _ = element.set_attribute(name, value);
    }
}

pub fn set_hidden(selector: &str, is_hidden: bool) {
    if let Some(element) = find::<HtmlElement>(selector) {
        element.set_hidden(is_hidden);
    }
}

/// For buttons, fields and lists of choices.
pub fn set_disabled(selector: &str, is_disabled: bool) {
    if let Some(control) = find::<Element>(selector) {
        // Only fails for names that are not allowed.
        let _ = control.toggle_attribute_with_force("disabled", is_disabled);
    }
}

/// What a field or a list of choices is set to. Empty if there is none.
pub fn value(selector: &str) -> String {
    let element = find::<Element>(selector);
    element.as_ref().map(value_of).unwrap_or_default()
}

pub fn value_of(element: &Element) -> String {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        String::new()
    }
}

pub fn set_value(selector: &str, value: &str) {
    if let Some(element) = find::<Element>(selector) {
        set_value_of(&element, value);
    }
}

pub fn set_value_of(element: &Element, value: &str) {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.set_value(value);
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.set_value(value);
    }
}

/// The number in a field, or NaN if it has none.
pub fn number(selector: &str) -> f64 {
    find::<Element>(selector).map_or(f64::NAN, |it| number_of(&it))
}

pub fn number_of(element: &Element) -> f64 {
    let input = element.dyn_ref::<HtmlInputElement>();
    input.map_or(f64::NAN, HtmlInputElement::value_as_number)
}

/// Whether the player ticked a box.
pub fn is_ticked(selector: &str) -> bool {
    find::<Element>(selector).is_some_and(|it| is_checked(&it))
}

pub fn is_checked(element: &Element) -> bool {
    let input = element.dyn_ref::<HtmlInputElement>();
    input.is_some_and(HtmlInputElement::checked)
}

/// Whether an element that holds the focus or was clicked is in one that fits.
pub fn closest<T: JsCast>(element: &Element, selector: &str) -> Option<T> {
    element.closest(selector).ok()??.dyn_into().ok()
}
