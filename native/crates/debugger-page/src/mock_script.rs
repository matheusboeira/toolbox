use std::time::{Duration, Instant};

use rquickjs::{Context, Ctx, Function, Promise, Runtime};
use serde::Deserialize;
use serde_json::{Map, Value};
use toolbox_i18n::t;

pub const SCRIPT_PARAMETERS: [&str; 6] = [
    "method",
    "url",
    "requestHeaders",
    "requestBody",
    "responseHeaders",
    "responseBody",
];
const SCRIPT_TIME_LIMIT: Duration = Duration::from_secs(2);
const SCRIPT_MEMORY_LIMIT: usize = 64 * 1024 * 1024;

/// Built with `AsyncFunction` as the web UI builds it, so a syntax error in the user's code is caught like any other.
const RUNNER: &str = r#"
async (input, parameters, script) => {
  try {
    const AsyncFunction = (async () => undefined).constructor;
    const run = new AsyncFunction(...parameters, script);
    const result = await run(...parameters.map((name) => input[name]));
    if (typeof result === 'string') return { body: result };
    return { body: result === undefined ? '' : JSON.stringify(result) };
  } catch (error) {
    return { error: error instanceof Error ? `${error.name}: ${error.message}` : String(error) };
  }
}
"#;

/// What a script gets: a request and, when the rule calls the API, its real response.
pub struct ScriptCall<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub request_headers: &'a [(String, String)],
    pub request_body: Option<&'a str>,
    pub response_headers: &'a [(String, String)],
    pub response_body: Option<&'a str>,
}

impl ScriptCall<'_> {
    /// A body that is JSON arrives parsed, any other text as it is, and none as `undefined`.
    fn input(&self) -> Value {
        let mut input = Map::new();
        input.insert("method".into(), self.method.into());
        input.insert("url".into(), self.url.into());
        input.insert("requestHeaders".into(), header_record(self.request_headers));
        input.insert(
            "responseHeaders".into(),
            header_record(self.response_headers),
        );
        let bodies = [
            ("requestBody", self.request_body),
            ("responseBody", self.response_body),
        ];
        for (name, body) in bodies {
            if let Some(value) = parsed_body(body) {
                input.insert(name.into(), value);
            }
        }
        Value::Object(input)
    }
}

fn header_record(headers: &[(String, String)]) -> Value {
    headers
        .iter()
        .map(|(name, value)| (name.clone(), Value::from(value.as_str())))
        .collect::<Map<_, _>>()
        .into()
}

fn parsed_body(text: Option<&str>) -> Option<Value> {
    let text = text.filter(|text| !text.is_empty())?;
    Some(serde_json::from_str(text).unwrap_or_else(|_| text.into()))
}

#[derive(Deserialize)]
struct Outcome {
    body: Option<String>,
    error: Option<String>,
}

/// The user's own code, run in the app, never in the page: what it returns becomes the body, as JSON unless it is
/// text. `Err` holds the error the script made, as `Name: message`.
/// shortcut: the engine has no `URL`, `fetch` or timers, add them as globals if users reach for them.
pub fn run_mock_script(script: &str, call: &ScriptCall) -> Result<String, String> {
    let runtime = Runtime::new().map_err(|error| error.to_string())?;
    runtime.set_memory_limit(SCRIPT_MEMORY_LIMIT);
    let deadline = Instant::now() + SCRIPT_TIME_LIMIT;
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() > deadline)));
    let context = Context::full(&runtime).map_err(|error| error.to_string())?;
    context.with(|ctx| {
        let outcome = run_in(&ctx, script, call).map_err(|_| caught_message(&ctx))?;
        match outcome {
            Outcome {
                error: Some(error), ..
            } => Err(error),
            Outcome { body, .. } => Ok(body.unwrap_or_default()),
        }
    })
}

fn run_in(ctx: &Ctx, script: &str, call: &ScriptCall) -> rquickjs::Result<Outcome> {
    let runner: Function = ctx.eval(RUNNER)?;
    let input = ctx.json_parse(call.input().to_string())?;
    let promise: Promise = runner.call((input, SCRIPT_PARAMETERS.to_vec(), script))?;
    let outcome: rquickjs::Value = promise.finish()?;
    let text = ctx
        .json_stringify(outcome)?
        .map(|text| text.to_string())
        .transpose()?
        .unwrap_or_default();
    serde_json::from_str(&text).map_err(|_| rquickjs::Error::Unknown)
}

/// What stopped the engine itself: the time or memory limit, or a promise that never settles.
fn caught_message(ctx: &Ctx) -> String {
    let caught = ctx.catch();
    let Some(exception) = caught.as_exception() else {
        return t("debugger.mocks.scriptUnfinished");
    };
    let name: Option<String> = exception.get("name").ok();
    let message = exception.message().unwrap_or_default();
    format!("{}: {message}", name.unwrap_or_else(|| "Error".to_owned()))
}

/// The first line of the function the user writes the body of, shown above the editor.
pub fn script_header() -> String {
    format!("async ({{ {} }}) => {{", SCRIPT_PARAMETERS.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call<'a>(response_body: Option<&'a str>) -> ScriptCall<'a> {
        ScriptCall {
            method: "GET",
            url: "http://localhost/api/user?id=7",
            request_headers: &[],
            request_body: None,
            response_headers: &[],
            response_body,
        }
    }

    #[test]
    fn turns_what_the_script_returns_into_the_body_reading_the_real_response_and_the_request() {
        let script = "return { ...responseBody, items: responseBody.items.slice(0, 1), id: url.split('id=')[1] };";
        let body = run_mock_script(script, &call(Some(r#"{"name":"real","items":[1,2,3]}"#)));

        assert_eq!(
            body.as_deref(),
            Ok(r#"{"name":"real","items":[1],"id":"7"}"#)
        );
    }

    #[test]
    fn sends_a_returned_text_as_it_is_and_nothing_for_no_return() {
        assert_eq!(
            run_mock_script("return 'plain';", &call(None)).as_deref(),
            Ok("plain")
        );
        assert_eq!(
            run_mock_script("await Promise.resolve();", &call(None)).as_deref(),
            Ok("")
        );
        assert_eq!(
            run_mock_script("return typeof responseBody;", &call(None)).as_deref(),
            Ok("undefined")
        );
        assert_eq!(
            run_mock_script("return responseBody;", &call(Some("<html>"))).as_deref(),
            Ok("<html>")
        );
    }

    #[test]
    fn gives_the_error_the_script_made() {
        let missing = run_mock_script("return responseBody.missing.value;", &call(Some("{}")));
        let broken = run_mock_script("return {", &call(None));

        assert!(missing.is_err_and(|error| error.starts_with("TypeError: ")));
        assert!(broken.is_err_and(|error| error.starts_with("SyntaxError: ")));
    }

    #[test]
    fn stops_a_script_that_never_ends() {
        let endless = run_mock_script("while (true) {}", &call(None));
        let unsettled = run_mock_script("await new Promise(() => {});", &call(None));

        assert!(endless.is_err());
        assert!(unsettled.is_err());
    }
}
