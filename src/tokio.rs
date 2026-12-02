use crate::HookConfig;
use cel::Context;
use vetis::{
    Request, Response, VetisFutureResult,
    hook::{Hook, HookConfig as _, HookPhase},
    matcher::Matcher,
};

/// Encode path
pub struct EncodeHook {
    matcher: Option<Box<dyn Matcher>>,
    config: HookConfig,
}

unsafe impl Send for EncodeHook {}
unsafe impl Sync for EncodeHook {}

impl EncodeHook {
    /// Create a new encode hook with provided configuration
    ///
    /// # Arguments
    ///
    /// * `config` - The encode hook configuration
    ///
    /// # Returns
    ///
    /// * `EncodeHook` - The encode hook
    pub fn new(config: HookConfig) -> EncodeHook {
        EncodeHook { matcher: None, config }
    }

    /// Return reference to the hook configuration
    pub fn config(&self) -> &HookConfig {
        &self.config
    }

    /// Return mutable reference to the hook configuration
    pub fn config_mut(&mut self) -> &mut HookConfig {
        &mut self.config
    }
}

impl Hook for EncodeHook {
    fn init<'a>(&'a mut self) -> VetisFutureResult<'a, ()> {
        Box::pin(async move {
            let matcher = self
                .config
                .matcher()
                .map(|matcher_config| matcher_config.boxed_matcher());
            self.matcher = matcher;
            Ok(())
        })
    }

    fn has_matches(&self, context: &Context) -> bool {
        if let Some(matcher) = &self.matcher { matcher.is_match(context) } else { true }
    }

    fn phase(&self) -> HookPhase {
        HookPhase::PostContent
    }

    fn matcher_mut(&mut self) -> Option<&mut Box<dyn Matcher>> {
        self.matcher
            .as_mut()
    }

    fn handle<'a>(
        &'a self,
        request: Request,
        _response: Option<Response>,
    ) -> VetisFutureResult<'a, (Request, Option<Response>)> {
        let future = async move { Ok((request, Some(Response::builder().empty()))) };
        Box::pin(future)
    }
}
