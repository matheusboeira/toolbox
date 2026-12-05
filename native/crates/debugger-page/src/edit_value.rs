use gpui::{Context, Entity, Window};
use gpui_component::{
    WindowExt as _,
    input::{InputEvent, InputState},
    notification::{Notification, NotificationType},
};
use serde_json::{Value, json};
use toolbox_i18n::t;

use crate::{page::DebuggerPage, protocol::Reply, variables::Owner};

/// The browser changes only these scope kinds in place.
const EDITABLE_SCOPE_KINDS: [&str; 3] = ["local", "closure", "catch"];
const SET_PROPERTY: &str = "function (name, value) { this[name] = value; }";

/// The value being changed, told apart by its row's path.
#[derive(Clone, Debug)]
pub struct ValueEditing {
    pub path: String,
    pub name: String,
    pub owner: Owner,
}

/// An edit sent to the browser, with the frame it was evaluated in.
pub struct EditRequest {
    pub editing: ValueEditing,
    pub call_frame_id: String,
}

pub fn is_editable_scope(kind: &str) -> bool {
    EDITABLE_SCOPE_KINDS.contains(&kind)
}

/// Parentheses make `{ id: 1 }` an object instead of a block; the line break keeps a trailing `//` comment inside.
fn as_expression(text: &str) -> String {
    format!("({text}\n)")
}

/// How an evaluated value is handed back to the browser as an argument.
fn call_argument(remote: &Value) -> Value {
    if let Some(unserializable) = remote.get("unserializableValue") {
        return json!({ "unserializableValue": unserializable });
    }
    if let Some(object_id) = remote.get("objectId") {
        return json!({ "objectId": object_id });
    }
    match remote.get("value") {
        Some(value) => json!({ "value": value }),
        None => json!({}),
    }
}

pub fn exception_message(result: &Value) -> Option<String> {
    let details = result.get("exceptionDetails")?;
    let message = details["exception"]["description"]
        .as_str()
        .or_else(|| details["text"].as_str())
        .unwrap_or_default();
    Some(message.to_owned())
}

/// Objects show a summary like `Array(3)`, which is no expression, so they start empty.
pub fn initial_edit_text(value: &str, is_object: bool) -> &str {
    if is_object { "" } else { value }
}

impl DebuggerPage {
    pub(crate) fn start_value_editing(
        &mut self,
        editing: ValueEditing,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.value_input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        self.inspection.value_editing = Some(editing);
        cx.notify();
    }

    /// Enter applies the text and keeps the field until the browser takes it; leaving the field drops it.
    pub(crate) fn value_input_changed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::PressEnter { .. } => {
                let text = input.read(cx).value().to_string();
                self.evaluate_edit(&text);
            }
            InputEvent::Blur => {
                self.inspection.value_editing = None;
                cx.notify();
            }
            _ => {}
        }
    }

    /// The text is evaluated where the code is paused, so it may use the variables in scope there.
    fn evaluate_edit(&mut self, text: &str) {
        let (Some(editing), Some(frame)) =
            (self.inspection.value_editing.clone(), self.selected_frame())
        else {
            return;
        };
        let call_frame_id = frame.call_frame_id.clone();
        self.call_in_tab(
            Reply::EditEvaluated(EditRequest {
                editing,
                call_frame_id: call_frame_id.clone(),
            }),
            "Debugger.evaluateOnCallFrame",
            json!({
                "callFrameId": call_frame_id,
                "expression": as_expression(text),
                "silent": true,
            }),
        );
    }

    pub(crate) fn edit_evaluated(
        &mut self,
        request: EditRequest,
        result: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(message) = exception_message(result) {
            notify_edit_failure(message, window, cx);
            return;
        }
        let EditRequest {
            editing,
            call_frame_id,
        } = request;
        let new_value = call_argument(&result["result"]);
        let (method, params) = match &editing.owner {
            Owner::Scope { number } => (
                "Debugger.setVariableValue",
                json!({
                    "callFrameId": call_frame_id,
                    "scopeNumber": number,
                    "variableName": editing.name,
                    "newValue": new_value,
                }),
            ),
            Owner::Object { object_id } => (
                "Runtime.callFunctionOn",
                json!({
                    "objectId": object_id,
                    "functionDeclaration": SET_PROPERTY,
                    "arguments": [{ "value": editing.name }, new_value],
                    "silent": true,
                }),
            ),
        };
        self.call_in_tab(Reply::Edited { editing }, method, params);
    }

    pub(crate) fn edited(
        &mut self,
        editing: &ValueEditing,
        result: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(message) = exception_message(result) {
            notify_edit_failure(message, window, cx);
            return;
        }
        if self
            .inspection
            .value_editing
            .as_ref()
            .is_some_and(|shown| shown.path == editing.path)
        {
            self.inspection.value_editing = None;
        }
        self.reload_inspection();
        cx.notify();
    }

    /// A changed value may show up in any object or watch on screen, so all of them are read again. Their old object
    /// ids still hold for this pause, and the rows keep showing the old values until the new ones arrive.
    fn reload_inspection(&mut self) {
        let loaded: Vec<(String, String)> =
            self.inspection.loaded_objects.clone().into_iter().collect();
        for (path, object_id) in loaded {
            self.request_children(&path, &object_id);
        }
        let Some(call_frame_id) = self
            .selected_frame()
            .map(|frame| frame.call_frame_id.clone())
        else {
            return;
        };
        for expression in self.watches.clone() {
            self.evaluate_watch(&expression, &call_frame_id);
        }
    }
}

fn notify_edit_failure(message: String, window: &mut Window, cx: &mut Context<DebuggerPage>) {
    let note = Notification::new()
        .with_type(NotificationType::Error)
        .title(t("debugger.variables.editFailed"))
        .message(message);
    window.push_notification(note, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_values_back_as_the_browser_expects() {
        assert_eq!(
            call_argument(&json!({ "type": "number", "unserializableValue": "NaN" })),
            json!({ "unserializableValue": "NaN" })
        );
        assert_eq!(
            call_argument(&json!({ "type": "object", "objectId": "7" })),
            json!({ "objectId": "7" })
        );
        assert_eq!(
            call_argument(&json!({ "type": "string", "value": "ana" })),
            json!({ "value": "ana" })
        );
        assert_eq!(call_argument(&json!({ "type": "undefined" })), json!({}));
    }

    #[test]
    fn reads_the_failure_of_an_evaluation() {
        let thrown = json!({ "exceptionDetails": {
            "text": "Uncaught",
            "exception": { "description": "ReferenceError: nope is not defined" },
        } });

        assert_eq!(
            exception_message(&thrown).as_deref(),
            Some("ReferenceError: nope is not defined")
        );
        assert_eq!(exception_message(&json!({ "result": {} })), None);
    }

    #[test]
    fn wraps_text_so_objects_and_comments_evaluate() {
        assert_eq!(as_expression("{ id: 1 } // x"), "({ id: 1 } // x\n)");
        assert_eq!(initial_edit_text("Array(3)", true), "");
        assert_eq!(initial_edit_text("42", false), "42");
    }
}
