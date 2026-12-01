use std::fmt;

/// A one-based line and column in a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    /// The one-based line number.
    pub line: usize,
    /// The one-based column number, counted in characters.
    pub column: usize,
}

impl Position {
    /// Creates a position from a one-based line and column.
    #[must_use]
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// A compilation error.
///
/// An error carries the position of the offending text, a message, and an
/// optional suggestion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// The position of the offending text.
    pub position: Position,
    /// What went wrong.
    pub message: String,
    /// An optional repair suggestion.
    pub suggestion: Option<String>,
}

impl Error {
    /// Creates an error at `position`.
    #[must_use]
    pub fn new(position: Position, message: impl Into<String>) -> Self {
        Self {
            position,
            message: message.into(),
            suggestion: None,
        }
    }

    /// Adds a repair suggestion.
    #[must_use]
    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.position, self.message)?;

        if let Some(suggestion) = &self.suggestion {
            write!(f, " ({suggestion})")?;
        }

        Ok(())
    }
}

impl std::error::Error for Error {}

impl From<InvalidAliasName> for Error {
    fn from(error: InvalidAliasName) -> Self {
        Self::new(
            Position::new(1, 1),
            format!("`{}` is not a valid alias name", error.name),
        )
    }
}

/// The reason why a name cannot be used as an alias.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{name}` cannot be used as an alias: {reason}")]
pub struct InvalidAliasName {
    /// The rejected name.
    pub name: String,
    /// Why the name is rejected.
    pub reason: &'static str,
}
