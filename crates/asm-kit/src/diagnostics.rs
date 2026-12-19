//! Optional source provenance. The default assembler never allocates a source map.
use crate::{Arch, AsmError, Assembler, AssemblyResult, ResourceLimits, Span};
use alloc::{boxed::Box, vec, vec::Vec};

/// A location in a caller-owned input. Columns and offsets count bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    /// Identifier supplied to [DiagnosticSession::emit].
    pub source: u32,
    /// Original source range.
    pub span: Span,
    /// True for an invocation that generated the offending text.
    pub generated: bool,
}

/// A borrowed source line and the byte range to highlight within it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineContext<'a> {
    /// Original line without the LF or CRLF terminator.
    pub line: &'a str,
    /// Zero-based UTF-8 byte range relative to [Self::line].
    pub highlight: core::ops::Range<usize>,
}

impl Location {
    /// Borrow the original token or invocation from the matching source.
    ///
    /// Pass the unchanged buffer submitted under this ID. The session does
    /// not retain a copy to detect edits or ID reuse after reset.
    ///
    /// ```
    /// use asm_kit::{Arch, DiagnosticSession};
    /// let input = "nop\nwrongop";
    /// let mut session = DiagnosticSession::new(Arch::X86_64, 32);
    /// session.emit(7, input).unwrap();
    /// let errors = session.finish().unwrap_err();
    /// let location = errors[0].primary.unwrap();
    /// assert_eq!(location.excerpt(7, input), Some("wrongop"));
    /// assert_eq!(location.excerpt(8, input), None);
    /// ```
    pub fn excerpt(self, source: u32, text: &str) -> Option<&str> {
        if self.source != source {
            return None;
        }
        let start = self.span.offset;
        text.get(start..start.checked_add(self.span.len)?)
    }

    /// Borrow the original line and highlight without scanning earlier lines.
    /// Supply the unchanged input for this source ID. Invalid ranges return None.
    ///
    /// ```
    /// use asm_kit::{Arch, DiagnosticSession};
    /// let input = "nop\n  wrongop";
    /// let errors = DiagnosticSession::new(Arch::X86_64, 8).assemble(2, input).unwrap_err();
    /// let context = errors[0].primary.unwrap().line_context(2, input).unwrap();
    /// assert_eq!(context.line, "  wrongop");
    /// assert_eq!(&context.line[context.highlight], "wrongop");
    /// ```
    pub fn line_context(self, source: u32, text: &str) -> Option<LineContext<'_>> {
        if self.source != source || self.span.line == 0 {
            return None;
        }
        let col = self.span.col.checked_sub(1)? as usize;
        let start = self.span.offset.checked_sub(col)?;
        if start != 0 && text.as_bytes().get(start - 1) != Some(&b'\n') {
            return None;
        }
        let rest = text.get(start..)?;
        let line = match rest.split_once('\n') {
            Some((line, _)) => line.strip_suffix('\r').unwrap_or(line),
            None => rest,
        };
        let highlight = col..col.checked_add(self.span.len)?;
        line.get(highlight.clone())?;
        Some(LineContext { line, highlight })
    }
}

/// An owned error with optional source attribution. No source buffer is retained.
#[derive(Debug)]
pub struct Diagnostic {
    /// Original error category with corrected spans, or dummy spans if unavailable.
    pub error: AsmError,
    /// Original token or outer invocation.
    pub primary: Option<Location>,
    /// Earlier label or macro definition, when known.
    pub related: Option<Location>,
}

impl core::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if let Some(site) = self.primary {
            write!(f, "source {}:", site.source)?;
        }
        match (&self.error, self.related) {
            (AsmError::DuplicateLabel { label, span, .. }, Some(_)) => {
                write!(f, "{span}: duplicate label '{label}'")?;
            }
            _ => write!(f, "{}", self.error)?,
        }
        if self.primary.is_some_and(|site| site.generated) {
            f.write_str(" (generated here)")?;
        }
        if let Some(site) = self.related {
            write!(f, " (definition at source {}:{})", site.source, site.span)?;
        }
        Ok(())
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Diagnostic {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Assemble several named buffers and keep up to a caller-selected number of line mappings.
///
/// ```
/// use asm_kit::{Arch, DiagnosticSession};
/// let mut session = DiagnosticSession::new(Arch::X86_64, 100);
/// session.emit(7, ".rept 2\nnop\n.endr\nwrongop").unwrap();
/// let errors = session.finish().unwrap_err();
/// let location = errors[0].primary.unwrap();
/// assert_eq!((location.source, location.span.line), (7, 4));
/// ```
pub struct DiagnosticSession {
    asm: Assembler,
    last: Option<u32>,
    limit: usize,
}

impl DiagnosticSession {
    /// Start a session. Zero disables locations without suppressing errors.
    pub fn new(arch: Arch, max_lines: usize) -> Self {
        let limit = max_lines.min(u32::MAX as usize);
        let mut asm = Assembler::new(arch);
        asm.preprocessor.trace = Some(Trace::with_limit(limit));
        Self {
            asm,
            last: None,
            limit,
        }
    }

    /// Submit the last input and finish this image in one call.
    ///
    /// An immediate submission error stops processing. Otherwise this returns
    /// the image or deferred diagnostics from all submissions in order.
    ///
    /// ```
    /// use asm_kit::{Arch, DiagnosticSession};
    /// let input = ".rept 2\nnop\n.endr\nwrongop";
    /// let errors = DiagnosticSession::new(Arch::X86_64, 100)
    ///     .assemble(7, input).unwrap_err();
    /// let location = errors[0].primary.unwrap();
    /// assert_eq!((location.source, location.span.line), (7, 4));
    /// assert_eq!(location.excerpt(7, input), Some("wrongop"));
    /// ```
    pub fn assemble(mut self, source: u32, text: &str) -> Result<AssemblyResult, Vec<Diagnostic>> {
        self.emit(source, text)?;
        self.finish()
    }

    /// Set the base address for this image.
    pub fn base_address(&mut self, address: u64) -> &mut Self {
        self.asm.base_address(address);
        self
    }

    /// Set assembly limits independently of the mapping budget.
    pub fn limits(&mut self, limits: ResourceLimits) -> &mut Self {
        self.asm.limits(limits);
        self
    }

    /// Submit an input. Use strictly increasing IDs until reset.
    /// Always check [Self::finish] for deferred errors.
    pub fn emit(&mut self, source: u32, text: &str) -> Result<(), Vec<Diagnostic>> {
        if self.last.is_some_and(|last| source <= last) {
            return Err(vec![Diagnostic {
                error: AsmError::Syntax {
                    msg: "source IDs must increase".into(),
                    span: Span::dummy(),
                },
                primary: None,
                related: None,
            }]);
        }
        self.last = Some(source);
        self.asm.preprocessor.trace.as_mut().unwrap().source = source;
        self.asm
            .emit(text)
            .map(|_| ())
            .map_err(|error| self.asm.preprocessor.trace.as_ref().unwrap().report(error))
    }

    /// Forget all submissions, definitions and source locations. Preserve limits.
    pub fn reset(&mut self) {
        self.last = None;
        self.asm.reset();
        self.asm.preprocessor.trace = Some(Trace::with_limit(self.limit));
    }

    /// Resolve the image, returning each deferred error individually.
    pub fn finish(mut self) -> Result<AssemblyResult, Vec<Diagnostic>> {
        let trace = self.asm.preprocessor.trace.take().unwrap();
        self.asm.finish().map_err(|error| trace.report(error))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Row {
    pub(crate) location: Option<Location>,
    pub(crate) definition: Option<Location>,
}

#[derive(Debug, Default)]
pub(crate) struct Trace {
    source: u32,
    limit: usize,
    // At most the remaining budget of input lines plus the session's output rows.
    input: Vec<(usize, usize)>,
    rows: Vec<Row>,
    start: usize,
    pub(crate) current: Row,
}

impl Trace {
    fn with_limit(limit: usize) -> Box<Self> {
        Box::new(Self {
            limit,
            ..Self::default()
        })
    }

    pub(crate) fn begin(&mut self, text: &str, plain: bool) {
        self.start = self.rows.len();
        self.current = Row::default();
        self.input.clear();
        let mut offset = 0;
        for (i, s) in text
            .split_inclusive('\n')
            .take(self.limit - self.start)
            .enumerate()
        {
            let location = Location {
                source: self.source,
                span: Span::new(
                    i as u32 + 1,
                    1,
                    offset,
                    s.trim_end_matches(['\r', '\n']).len(),
                ),
                generated: false,
            };
            if plain {
                self.rows.push(Row {
                    location: Some(location),
                    definition: None,
                });
            } else {
                self.input.push((offset, location.span.len));
            }
            offset += s.len();
        }
    }

    pub(crate) fn select(&mut self, index: usize) {
        self.current = Row {
            location: self.input.get(index).map(|&(offset, len)| Location {
                source: self.source,
                span: Span::new(index as u32 + 1, 1, offset, len),
                generated: false,
            }),
            definition: None,
        };
    }

    pub(crate) fn record(&mut self) {
        if self.rows.len() < self.limit {
            self.rows.push(self.current);
        }
    }

    // Only the private session sees these one-based row handles. Offsets remain
    // local to the lexer buffer. Translate handles before returning any error.
    pub(crate) fn tag(&self, span: &mut Span) {
        if span.line != 0 {
            span.line = span
                .line
                .checked_add(self.start as u32)
                .filter(|&n| n as usize <= self.rows.len())
                .unwrap_or(0);
        }
    }

    pub(crate) fn tag_error(&self, error: &mut AsmError) {
        if let Some(span) = primary_span(error) {
            self.tag(span);
        }
    }

    pub(crate) fn directive_error(&mut self, error: &mut AsmError) {
        if let Some(span) = primary_span(error) {
            if self.rows.len() < self.limit {
                self.record();
                let len = self.current.location.map_or(0, |loc| loc.span.len);
                *span = Span::new(self.rows.len() as u32, 1, 0, len);
            } else {
                *span = Span::dummy();
            }
        }
    }

    fn resolve(&self, span: &mut Span) -> Row {
        let mut row = span
            .line
            .checked_sub(1)
            .and_then(|i| self.rows.get(i as usize))
            .copied()
            .unwrap_or_default();
        if let Some(loc) = &mut row.location {
            if !loc.generated {
                let col = span.col.saturating_sub(1) as usize;
                if col > loc.span.len {
                    row.location = None;
                } else {
                    loc.span.offset += col;
                    loc.span.col = span.col;
                    loc.span.len = span.len.min(loc.span.len - col);
                }
            }
        }
        *span = row.location.map_or_else(Span::dummy, |l| l.span);
        row
    }

    fn report(&self, error: AsmError) -> Vec<Diagnostic> {
        let errors = match error {
            AsmError::Multiple { errors } => errors,
            other => vec![other],
        };
        errors
            .into_iter()
            .map(|mut error| {
                let row = primary_span(&mut error)
                    .map(|s| self.resolve(s))
                    .unwrap_or_default();
                let related = match &mut error {
                    AsmError::DuplicateLabel { first_span, .. } => {
                        self.resolve(first_span).location
                    }
                    _ => row.definition,
                };
                Diagnostic {
                    error,
                    primary: row.location,
                    related,
                }
            })
            .collect()
    }
}

fn primary_span(error: &mut AsmError) -> Option<&mut Span> {
    match error {
        AsmError::UnknownMnemonic { span, .. }
        | AsmError::InvalidOperands { span, .. }
        | AsmError::ImmediateOverflow { span, .. }
        | AsmError::UndefinedLabel { span, .. }
        | AsmError::DuplicateLabel { span, .. }
        | AsmError::BranchOutOfRange { span, .. }
        | AsmError::MisalignedBranchTarget { span, .. }
        | AsmError::Syntax { span, .. } => Some(span),
        AsmError::RelaxationLimit { .. }
        | AsmError::ResourceLimitExceeded { .. }
        | AsmError::Multiple { .. } => None,
    }
}
