use std::collections::{HashMap, HashSet};

use gpui::Context;
use serde_json::{Value, json};

use crate::{
    network_requests::{bodies_to_read, viewed_requests},
    page::DebuggerPage,
    protocol::Reply,
};

/// Bodies are asked of the browser all at once, so a pass asks for at most this many.
const MAX_BODIES_PER_PASS: usize = 100;

/// Response bodies read for searching, by request id. Each is asked of the browser once; one it no longer has, or
/// gives as bytes, counts as empty.
#[derive(Default)]
pub struct BodySearch {
    pub is_on: bool,
    pub bodies: HashMap<String, String>,
    /// The same bodies lowercased once, so a search does not lowercase them again on every frame.
    lowered: HashMap<String, String>,
    asked: HashSet<String>,
    waiting: usize,
}

impl BodySearch {
    pub fn clear(&mut self) {
        self.bodies.clear();
        self.lowered.clear();
        self.asked.clear();
        self.waiting = 0;
    }

    pub fn searched(&self) -> Option<&HashMap<String, String>> {
        self.is_on.then_some(&self.lowered)
    }
}

impl DebuggerPage {
    pub(crate) fn toggle_body_search(&mut self, cx: &mut Context<Self>) {
        self.network.body_search.is_on = !self.network.body_search.is_on;
        self.reset_network_list(cx);
    }

    /// The next pass starts once the last one has all its answers.
    pub(crate) fn read_missing_bodies(&mut self, cx: &mut Context<Self>) {
        let search = &self.network.body_search;
        let has_text = !self.network.filter_text(cx).trim().is_empty();
        if !search.is_on || search.waiting > 0 || !has_text {
            return;
        }
        let viewed = viewed_requests(&self.network.requests, &self.network.view());
        let asking: Vec<String> = bodies_to_read(&viewed, |id| search.asked.contains(id))
            .into_iter()
            .take(MAX_BODIES_PER_PASS)
            .map(|request| request.request_id.clone())
            .collect();
        for request_id in &asking {
            self.network.body_search.asked.insert(request_id.clone());
            self.call_in_tab(
                Reply::SearchBody {
                    request_id: request_id.clone(),
                },
                "Network.getResponseBody",
                json!({ "requestId": request_id }),
            );
        }
        self.network.body_search.waiting = asking.len();
    }

    pub(crate) fn search_body_replied(
        &mut self,
        request_id: String,
        result: Option<&Value>,
        cx: &mut Context<Self>,
    ) {
        let body = result
            .filter(|result| result["base64Encoded"] != true)
            .and_then(|result| result["body"].as_str())
            .unwrap_or_default();
        let search = &mut self.network.body_search;
        search
            .lowered
            .insert(request_id.clone(), body.to_lowercase());
        search.bodies.insert(request_id, body.to_owned());
        search.waiting = search.waiting.saturating_sub(1);
        if search.waiting == 0 {
            self.reset_network_list(cx);
        }
    }
}
