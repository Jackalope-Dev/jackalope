//! A normalized snapshot's elements as one short text line each, which costs
//! an agent a fraction of the JSON, and what counts as worth listing.

use serde_json::Value;

/// A role as lines show it: no platform prefix and no spaces.
pub(crate) fn role(raw: &str) -> String {
    let raw = raw.strip_prefix("AX").unwrap_or(raw);
    raw.chars().filter(|c| !c.is_whitespace()).collect()
}

const CONTROLS: &[&str] = &[
    "button",
    "pushbutton",
    "togglebutton",
    "menubutton",
    "popupbutton",
    "splitbutton",
    "radiobutton",
    "checkbox",
    "combobox",
    "edit",
    "entry",
    "textfield",
    "textarea",
    "searchfield",
    "passwordtext",
    "password",
    "link",
    "hyperlink",
    "menuitem",
    "tab",
    "tabitem",
    "pagetab",
    "listitem",
    "treeitem",
    "dataitem",
    "slider",
    "spinner",
    "spinbutton",
    "incrementor",
    "disclosuretriangle",
];

/// Containers that say nothing an agent acts on or reads.
const STRUCTURE: &[&str] = &[
    "pane",
    "panel",
    "group",
    "window",
    "frame",
    "application",
    "custom",
    "filler",
    "section",
    "titlebar",
    "scrollbar",
    "scrollarea",
    "scrollpane",
    "thumb",
    "separator",
    "splitter",
    "splitgroup",
    "layoutarea",
    "layoutitem",
    "toolbar",
    "menubar",
    "statusbar",
    "list",
    "tree",
    "table",
    "grid",
    "outline",
    "tabgroup",
    "pagetablist",
    "header",
    "unknown",
];

fn text<'a>(element: &'a Value, key: &str) -> &'a str {
    element[key].as_str().unwrap_or_default().trim()
}

fn has(element: &Value, key: &str) -> bool {
    element[key]
        .as_array()
        .is_some_and(|items| !items.is_empty())
}

fn focused(element: &Value) -> bool {
    element["states"]
        .as_array()
        .is_some_and(|states| states.iter().any(|state| state == "focused"))
}

/// Whether the default view lists an element: a control, the focused element,
/// or named content outside bare containers.
pub(crate) fn listed(element: &Value) -> bool {
    let role = role(text(element, "role")).to_lowercase();
    if has(element, "actions") || focused(element) || CONTROLS.contains(&role.as_str()) {
        return true;
    }
    !STRUCTURE.contains(&role.as_str())
        && (!text(element, "name").is_empty() || !text(element, "value").is_empty())
}

fn short(value: &str, limit: usize) -> String {
    let flat: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(limit)
        .collect();
    if value.chars().count() > limit {
        format!("{flat}\u{2026}")
    } else {
        flat
    }
}

/// `e12 Button "Save" = value [focused] @x,y,w,h`. The value, states and
/// bounds appear only when present and, for bounds, asked for.
pub(crate) fn line(element: &Value, bounds: bool) -> String {
    let name = match text(element, "name") {
        "" => text(element, "description"),
        name => name,
    };
    let mut line = format!(
        "{} {} \"{}\"",
        text(element, "ref"),
        role(text(element, "role")),
        short(name, 120).replace('"', "'")
    );
    let value = text(element, "value");
    if !value.is_empty() && value != name {
        line.push_str(&format!(" = {}", short(value, 200)));
    }
    let states: Vec<&str> = element["states"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !states.is_empty() {
        line.push_str(&format!(" [{}]", states.join(",")));
    }
    if bounds {
        if let Some(rect) = element["bounds"].as_array() {
            let parts: Vec<String> = rect.iter().map(Value::to_string).collect();
            line.push_str(&format!(" @{}", parts.join(",")));
        }
    }
    line
}

/// The lines of a normalized snapshot: those worth listing, or every element
/// with `all`.
pub(crate) fn lines(snapshot: &Value, all: bool, bounds: bool) -> Vec<String> {
    snapshot["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|element| all || listed(element))
        .map(|element| line(element, bounds))
        .collect()
}
