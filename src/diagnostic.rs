use std::ops::Range;

pub type Span = Range<usize>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag {
    pub code: &'static str,
    pub span: Span,
    pub message: String,
}

impl Diag {
    pub fn new(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Self {
            code,
            span,
            message: message.into(),
        }
    }

    pub fn render(&self, path: &str, source: &str) -> String {
        let mut start = self.span.start.min(source.len());
        while !source.is_char_boundary(start) {
            start -= 1;
        }
        let prefix = &source[..start];
        let line = prefix
            .bytes()
            .enumerate()
            .filter(|&(i, c)| {
                c == b'\r' || (c == b'\n' && (i == 0 || prefix.as_bytes()[i - 1] != b'\r'))
            })
            .count()
            + 1;
        let base = prefix.rfind(['\r', '\n']).map_or(0, |i| i + 1);
        let col = source[base..start].chars().count() + 1;
        let end = source[start..]
            .find(['\r', '\n'])
            .map_or(source.len(), |i| start + i);
        let underline = source[start..end]
            .char_indices()
            .take_while(|(i, _)| start + i < self.span.end)
            .count()
            .max(1);
        format!(
            "{path}:{line}:{col}: error[{}]: {}\n  {}\n  {}{}",
            self.code,
            self.message,
            &source[base..end],
            " ".repeat(col - 1),
            "^".repeat(underline)
        )
    }
}
