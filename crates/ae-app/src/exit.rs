//! Ending the application.

use std::num::NonZeroU8;
use std::process::{ExitCode, Termination};

use ae_ecs::prelude::*;

/// How an application ended. Return it from `main`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use = "return it from `main`, or the process reports success"]
pub enum AppExit {
    /// Everything went well.
    #[default]
    Success,
    /// Something went wrong; the process ends with this code.
    Error(NonZeroU8),
}

impl AppExit {
    /// An error with code 1.
    pub const ERROR: Self = Self::Error(NonZeroU8::MIN);
}

impl Termination for AppExit {
    fn report(self) -> ExitCode {
        match self {
            Self::Success => ExitCode::SUCCESS,
            Self::Error(code) => ExitCode::from(code.get()),
        }
    }
}

/// Lets a system end the application after the current tick.
#[derive(Resource, Debug, Default)]
pub struct ExitRequest(Option<AppExit>);

impl ExitRequest {
    /// Ends the application after this tick. An error is not replaced by a later request.
    pub fn exit(&mut self, exit: AppExit) {
        if !matches!(self.0, Some(AppExit::Error(_))) {
            self.0 = Some(exit);
        }
    }

    /// What was requested, if anything.
    pub fn requested(&self) -> Option<AppExit> {
        self.0
    }
}
