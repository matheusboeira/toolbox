use serde::{Deserialize, Serialize};

pub const BREAKPOINTS_KEY: &str = "toolbox.debugger.breakpoints";
pub const BREAKPOINTS_ACTIVE_KEY: &str = "toolbox.debugger.areBreakpointsActive";

/// What a breakpoint does besides pausing: a breakpoint has one rule at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Condition,
    LogMessage,
}

/// The breakpoint whose rule is being written, by its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleEditing {
    pub key: String,
    pub rule: Rule,
}

impl Rule {
    pub const ALL: [Rule; 2] = [Rule::Condition, Rule::LogMessage];

    pub fn key(self) -> &'static str {
        match self {
            Rule::Condition => "condition",
            Rule::LogMessage => "logMessage",
        }
    }
}

/// `line` counts from 0, in the original source. A breakpoint saved before it could be turned off has no `is_on`.
/// One with a `condition` pauses only when it is true; one with a `log_message` never pauses and logs instead.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Breakpoint {
    pub source_url: String,
    pub line: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_message: Option<String>,
}

impl Breakpoint {
    pub fn new(source_url: &str, line: u32) -> Self {
        Self {
            source_url: source_url.to_owned(),
            line,
            ..Self::default()
        }
    }

    pub fn is_on(&self) -> bool {
        self.is_on != Some(false)
    }

    pub fn has_rule(&self) -> bool {
        self.condition.is_some() || self.log_message.is_some()
    }

    pub fn key(&self) -> String {
        key_of(&self.source_url, self.line)
    }

    pub fn rule(&self) -> Option<Rule> {
        Rule::ALL
            .into_iter()
            .find(|rule| self.rule_text(*rule).is_some())
    }

    pub fn rule_text(&self, rule: Rule) -> Option<&str> {
        match rule {
            Rule::Condition => self.condition.as_deref(),
            Rule::LogMessage => self.log_message.as_deref(),
        }
    }

    /// The condition the browser evaluates, as its own tools build a logpoint: log, then answer false to keep running.
    pub fn browser_condition(&self) -> Option<String> {
        match &self.log_message {
            Some(message) => Some(format!("console.log({message}), false")),
            None => self.condition.clone(),
        }
    }
}

pub fn key_of(source_url: &str, line: u32) -> String {
    format!("{line}@{source_url}")
}

/// A breakpoint whose code starts on another line the browser already holds: V8 refuses a second one there, so it
/// joins that one instead of being sent.
pub fn lands_on_known(key: &str, landed_key: &str, is_known: impl Fn(&str) -> bool) -> bool {
    key != landed_key && is_known(landed_key)
}

/// Adds a breakpoint on the line, or takes away the one there.
pub fn toggled(list: &[Breakpoint], source_url: &str, line: u32) -> Vec<Breakpoint> {
    let key = key_of(source_url, line);
    if list.iter().any(|kept| kept.key() == key) {
        return list
            .iter()
            .filter(|kept| kept.key() != key)
            .cloned()
            .collect();
    }
    list.iter()
        .cloned()
        .chain([Breakpoint::new(source_url, line)])
        .collect()
}

pub fn switched(list: &[Breakpoint], key: &str, is_on: bool) -> Vec<Breakpoint> {
    list.iter()
        .map(|kept| Breakpoint {
            is_on: if kept.key() == key {
                Some(is_on)
            } else {
                kept.is_on
            },
            ..kept.clone()
        })
        .collect()
}

/// The browser may place a breakpoint on the next line that has code: the breakpoint moves there, and takes the
/// place of one already there.
pub fn moved(list: &[Breakpoint], key: &str, line: u32) -> Vec<Breakpoint> {
    let Some(asked) = list.iter().find(|kept| kept.key() == key) else {
        return list.to_vec();
    };
    let placed = Breakpoint {
        line,
        ..asked.clone()
    };
    let placed_key = placed.key();
    list.iter()
        .filter(|kept| kept.key() != key && kept.key() != placed_key)
        .cloned()
        .chain([placed])
        .collect()
}

/// Setting a rule replaces the other one; an empty text leaves the breakpoint plain.
pub fn with_rule(list: &[Breakpoint], key: &str, rule: Rule, text: &str) -> Vec<Breakpoint> {
    let text = text.trim();
    let kept_text = (!text.is_empty()).then(|| text.to_owned());
    list.iter()
        .map(|kept| {
            if kept.key() != key {
                return kept.clone();
            }
            Breakpoint {
                condition: kept_text.clone().filter(|_| rule == Rule::Condition),
                log_message: kept_text.clone().filter(|_| rule == Rule::LogMessage),
                ..kept.clone()
            }
        })
        .collect()
}

pub fn removed(list: &[Breakpoint], key: &str) -> Vec<Breakpoint> {
    list.iter()
        .filter(|kept| kept.key() != key)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_a_breakpoint_already_where_its_code_lands() {
        let known = |key: &str| key == "5@http://h/a.ts";

        assert!(lands_on_known("3@http://h/a.ts", "5@http://h/a.ts", known));
        assert!(!lands_on_known("5@http://h/a.ts", "5@http://h/a.ts", known));
        assert!(!lands_on_known("3@http://h/a.ts", "4@http://h/a.ts", known));
    }

    #[test]
    fn toggles_switches_and_moves_breakpoints() {
        let list = toggled(&[], "http://h/a.ts", 3);
        assert_eq!(list, vec![Breakpoint::new("http://h/a.ts", 3)]);
        assert!(toggled(&list, "http://h/a.ts", 3).is_empty());

        let off = switched(&list, "3@http://h/a.ts", false);
        assert!(!off[0].is_on());

        let moved_list = moved(&list, "3@http://h/a.ts", 5);
        assert_eq!(moved_list[0].line, 5);
        let both = toggled(&moved_list, "http://h/a.ts", 3);
        assert_eq!(moved(&both, "3@http://h/a.ts", 5).len(), 1);
    }

    #[test]
    fn sets_one_rule_at_a_time() {
        let list = vec![Breakpoint::new("u", 1), Breakpoint::new("u", 2)];

        let conditional = with_rule(&list, "1@u", Rule::Condition, " id === 3 ");
        assert_eq!(conditional[0].condition.as_deref(), Some("id === 3"));
        assert_eq!(conditional[1], list[1]);

        let logging = with_rule(&conditional, "1@u", Rule::LogMessage, "id");
        assert_eq!(logging[0].rule(), Some(Rule::LogMessage));
        assert_eq!(logging[0].condition, None);

        assert_eq!(
            with_rule(&logging, "1@u", Rule::LogMessage, " ")[0].rule(),
            None
        );
    }

    #[test]
    fn reads_the_web_ui_shape_and_builds_logpoints() {
        let stored =
            r#"[{"sourceUrl":"http://h/a.ts","line":2,"isOn":false,"logMessage":"'id', id"}]"#;

        let list: Vec<Breakpoint> = serde_json::from_str(stored).expect("the stored list");

        assert!(!list[0].is_on());
        assert_eq!(
            list[0].browser_condition().as_deref(),
            Some("console.log('id', id), false")
        );
        assert_eq!(
            serde_json::to_string(&Breakpoint::new("u", 1)).expect("json"),
            r#"{"sourceUrl":"u","line":1}"#
        );
    }
}
