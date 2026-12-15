//! The spec of a text question ([`Text`]), built by the call sites.

/// A text question.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Text {
    pub question: String,
    /// Prefilled value (editable).
    pub default: String,
    /// Muted hint shown while the value is empty.
    pub placeholder: String,
    /// Whether Enter accepts an empty value.
    pub allow_empty: bool,
    /// Muted help lines under the input.
    pub help: Vec<String>,
    /// Amber warning lines under the input (above the help).
    pub warn: Vec<String>,
    /// Esc answers an empty value (`[Esc] Skip`) instead of cancelling.
    pub esc_skip: bool,
    /// Footer command; `{}` is replaced by the value. `None` = app command.
    pub command: Option<String>,
}

impl Text {
    /// A question that rejects an empty answer.
    pub fn new(question: impl Into<String>) -> Self {
        Self {
            question: question.into(),
            ..<Self as Default>::default()
        }
    }
    /// Set the prefilled value.
    pub fn default(mut self, v: impl Into<String>) -> Self {
        self.default = v.into();
        self
    }
    /// Set the placeholder.
    pub fn placeholder(mut self, v: impl Into<String>) -> Self {
        self.placeholder = v.into();
        self
    }
    /// Accept an empty answer.
    pub fn allow_empty(mut self, on: bool) -> Self {
        self.allow_empty = on;
        self
    }
    /// Add a help line.
    pub fn help(mut self, line: impl Into<String>) -> Self {
        self.help.push(line.into());
        self
    }
    /// Add a warning line.
    pub fn warn(mut self, line: impl Into<String>) -> Self {
        self.warn.push(line.into());
        self
    }
    /// Esc answers an empty value.
    pub fn esc_skip(mut self) -> Self {
        self.esc_skip = true;
        self
    }
    /// Footer command template (`{}` = the value).
    pub fn command(mut self, template: impl Into<String>) -> Self {
        self.command = Some(template.into());
        self
    }
}
