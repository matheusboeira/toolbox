/// Bundled code puts several generated statements on one original line; past this many, stop anyway.
const MAX_REPEATED_STEPS: u32 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Resume,
    Over,
    Into,
    Out,
}

impl Step {
    pub fn key(self) -> &'static str {
        match self {
            Self::Resume => "resume",
            Self::Over => "stepOver",
            Self::Into => "stepInto",
            Self::Out => "stepOut",
        }
    }

    pub fn method(self) -> String {
        format!("Debugger.{}", self.key())
    }

    /// F10 and F11 move by original line, so they may need several of the browser's steps.
    pub fn is_by_line(self) -> bool {
        matches!(self, Self::Over | Self::Into)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepStart {
    pub step: Step,
    pub source_url: String,
    pub line: u32,
    pub depth: usize,
    pub repeats: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PausedAt<'url> {
    pub source_url: &'url str,
    pub line: u32,
    pub depth: usize,
    pub has_hit_breakpoint: bool,
}

/// A pause on the line the step started from, in the same function, steps again.
pub fn should_step_again(start: &StepStart, paused_at: &PausedAt) -> bool {
    !paused_at.has_hit_breakpoint
        && start.repeats < MAX_REPEATED_STEPS
        && paused_at.source_url == start.source_url
        && paused_at.line == start.line
        && paused_at.depth == start.depth
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseReason {
    Breakpoint,
    Exception,
    Step,
    Pause,
}

const EXCEPTION_REASONS: &[&str] = &["exception", "promiseRejection", "assert"];

impl PauseReason {
    /// `last_step` is what the user last asked for; the browser itself only says `other` for most pauses.
    pub fn of(reason: &str, has_hit_breakpoint: bool, last_step: Option<Step>) -> Self {
        if has_hit_breakpoint {
            return Self::Breakpoint;
        }
        if EXCEPTION_REASONS.contains(&reason) {
            return Self::Exception;
        }
        match last_step {
            Some(step) if step != Step::Resume => Self::Step,
            _ => Self::Pause,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Breakpoint => "breakpoint",
            Self::Exception => "exception",
            Self::Step => "step",
            Self::Pause => "pause",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_again_only_on_the_same_line_and_depth() {
        let start = StepStart {
            step: Step::Over,
            source_url: "a.ts".to_owned(),
            line: 3,
            depth: 2,
            repeats: 0,
        };
        let paused_at = PausedAt {
            source_url: "a.ts",
            line: 3,
            depth: 2,
            has_hit_breakpoint: false,
        };

        assert!(should_step_again(&start, &paused_at));
        assert!(!should_step_again(
            &start,
            &PausedAt {
                line: 4,
                ..paused_at.clone()
            }
        ));
        assert!(!should_step_again(
            &start,
            &PausedAt {
                has_hit_breakpoint: true,
                ..paused_at.clone()
            }
        ));
        assert!(!should_step_again(
            &StepStart {
                repeats: MAX_REPEATED_STEPS,
                ..start
            },
            &paused_at
        ));
    }

    #[test]
    fn names_the_reason_of_a_pause() {
        assert_eq!(
            PauseReason::of("other", true, None),
            PauseReason::Breakpoint
        );
        assert_eq!(
            PauseReason::of("promiseRejection", false, None),
            PauseReason::Exception
        );
        assert_eq!(
            PauseReason::of("other", false, Some(Step::Over)),
            PauseReason::Step
        );
        assert_eq!(
            PauseReason::of("other", false, Some(Step::Resume)),
            PauseReason::Pause
        );
    }
}
