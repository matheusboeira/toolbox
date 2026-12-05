use std::collections::{HashMap, HashSet};

use gpui::Context;
use serde_json::{Value, json};
use toolbox_storage::AppStore as _;

use crate::{
    edit_value::ValueEditing,
    open_files::Place,
    page::{DebuggerPage, Frame},
    protocol::Reply,
    value_hover::HoveredValue,
    variables::{
        Variable, VariableTree, WATCHES_KEY, child_path, variable_of, variables_of, with_watch,
    },
};

const GLOBAL_SCOPE: &str = "global";
pub const CLOSED_SECTIONS_KEY: &str = "toolbox.debugger.closedSections";

/// A scope of a call frame; the global one is left out, as in the web UI, since it holds the whole page.
#[derive(Clone, Debug)]
pub struct ScopeRef {
    pub number: usize,
    pub kind: String,
    pub object_id: Option<String>,
}

/// What is looked at in the current pause. It starts over on every pause and frame change, since the browser's
/// object ids last only as long as the pause.
#[derive(Default)]
pub struct Inspection {
    pub frame_index: usize,
    /// By row path: the browser hands out a new object id each time a parent is read again.
    pub children: HashMap<String, Vec<Variable>>,
    /// The object each loaded path was read from; its id stays valid for the whole pause.
    pub loaded_objects: HashMap<String, String>,
    pub open_paths: HashSet<String>,
    pub watch_values: HashMap<String, Variable>,
    pub value_editing: Option<ValueEditing>,
    pub hovered: Option<HoveredValue>,
}

impl Inspection {
    pub fn tree(&self) -> VariableTree<'_> {
        VariableTree {
            open_paths: &self.open_paths,
            children: &self.children,
        }
    }
}

pub fn scope_path(index: usize) -> String {
    child_path("scope", &index.to_string())
}

pub fn scopes_of(call_frame: &Value) -> Vec<ScopeRef> {
    let chain = call_frame["scopeChain"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    chain
        .iter()
        .enumerate()
        .filter(|(_, scope)| scope["type"] != GLOBAL_SCOPE)
        .map(|(number, scope)| ScopeRef {
            number,
            kind: scope["type"].as_str().unwrap_or_default().to_owned(),
            object_id: scope["object"]["objectId"].as_str().map(str::to_owned),
        })
        .collect()
}

impl DebuggerPage {
    pub(crate) fn selected_frame(&self) -> Option<&Frame> {
        self.frames.as_ref()?.get(self.inspection.frame_index)
    }

    /// Asks for the selected frame's scopes and the watched values in it.
    pub(crate) fn inspect_frame(&mut self) {
        let Some(frame) = self.selected_frame().cloned() else {
            return;
        };
        for (index, scope) in frame.scopes.iter().enumerate() {
            if let Some(object_id) = &scope.object_id {
                self.load_children(&scope_path(index), object_id);
            }
        }
        for expression in self.watches.clone() {
            self.evaluate_watch(&expression, &frame.call_frame_id);
        }
    }

    fn load_children(&mut self, path: &str, object_id: &str) {
        if self.inspection.loaded_objects.contains_key(path) {
            return;
        }
        self.request_children(path, object_id);
    }

    pub(crate) fn request_children(&mut self, path: &str, object_id: &str) {
        self.inspection
            .loaded_objects
            .insert(path.to_owned(), object_id.to_owned());
        self.call_in_tab(
            Reply::Children {
                path: path.to_owned(),
            },
            "Runtime.getProperties",
            json!({ "objectId": object_id, "ownProperties": true }),
        );
    }

    /// Getters may run, but anything that changes the page fails instead, as the browser's own hover does.
    pub(crate) fn evaluate_watch(&mut self, expression: &str, call_frame_id: &str) {
        self.call_in_tab(
            Reply::Watch {
                expression: expression.to_owned(),
                call_frame_id: call_frame_id.to_owned(),
            },
            "Debugger.evaluateOnCallFrame",
            json!({
                "callFrameId": call_frame_id,
                "expression": expression,
                "silent": true,
                "throwOnSideEffect": true,
            }),
        );
    }

    pub(crate) fn children_loaded(&mut self, path: String, result: &Value) {
        self.inspection.children.insert(path, variables_of(result));
    }

    /// An answer for a frame no longer selected is dropped.
    pub(crate) fn watch_evaluated(
        &mut self,
        expression: String,
        call_frame_id: &str,
        result: &Value,
    ) {
        if self
            .selected_frame()
            .map(|frame| frame.call_frame_id.as_str())
            != Some(call_frame_id)
        {
            return;
        }
        if result.get("exceptionDetails").is_some() {
            self.inspection.watch_values.remove(&expression);
            return;
        }
        let value = variable_of(&expression, &result["result"]);
        self.inspection.watch_values.insert(expression, value);
    }

    pub(crate) fn select_frame(&mut self, index: usize, cx: &mut Context<Self>) {
        self.inspection = Inspection {
            frame_index: index,
            ..Inspection::default()
        };
        if let Some(frame) = self.selected_frame() {
            let place = Place {
                url: frame.source_url.clone(),
                line: Some(frame.line),
            };
            self.open_files = self.open_files.follow(place);
        }
        self.inspect_frame();
        cx.notify();
    }

    pub(crate) fn toggle_variable(&mut self, path: &str, object_id: &str, cx: &mut Context<Self>) {
        if !self.inspection.open_paths.remove(path) {
            self.inspection.open_paths.insert(path.to_owned());
            self.load_children(path, object_id);
        }
        cx.notify();
    }

    pub(crate) fn add_watch(&mut self, text: &str, cx: &mut Context<Self>) {
        let watches = with_watch(&self.watches, text);
        if watches.len() == self.watches.len() {
            return;
        }
        self.save_watches(watches, cx);
        let call_frame_id = self
            .selected_frame()
            .map(|frame| frame.call_frame_id.clone());
        if let (Some(call_frame_id), Some(expression)) =
            (call_frame_id, self.watches.last().cloned())
        {
            self.evaluate_watch(&expression, &call_frame_id);
        }
    }

    pub(crate) fn remove_watch(&mut self, expression: &str, cx: &mut Context<Self>) {
        let watches = self
            .watches
            .iter()
            .filter(|known| *known != expression)
            .cloned()
            .collect();
        self.save_watches(watches, cx);
    }

    fn save_watches(&mut self, watches: Vec<String>, cx: &mut Context<Self>) {
        self.watches = watches;
        let _ = cx.store_mut().set(WATCHES_KEY, &self.watches);
        cx.notify();
    }

    pub(crate) fn toggle_section(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.closed_sections.remove(id) {
            self.closed_sections.insert(id.to_owned());
        }
        let closed: Vec<&String> = self.closed_sections.iter().collect();
        let _ = cx.store_mut().set(CLOSED_SECTIONS_KEY, &closed);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_the_global_scope_out() {
        let call_frame = json!({ "scopeChain": [
            { "type": "local", "object": { "objectId": "1" } },
            { "type": "global", "object": { "objectId": "2" } },
        ] });

        let scopes = scopes_of(&call_frame);

        assert_eq!(scopes.len(), 1);
        assert_eq!(
            (scopes[0].kind.as_str(), scopes[0].object_id.as_deref()),
            ("local", Some("1"))
        );
    }
}
