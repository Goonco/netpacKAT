use crate::lexer::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl ParseError {
    pub(crate) fn new(message: String, span: Span) -> Self {
        Self { message, span }
    }
}
