//! **The marks a walk's prose may carry, resolved against the report before the page is
//! written**: numbers read from the run, and links to lines of the model's source.
//!
//! Doug, 2026-12-17, asked for narrated tours of a simulation (the Chernobyl model
//! `VoidFeedback`). A narration quotes numbers — *reactivity crosses 1 $ at t = 73.78 s* —
//! and typed into the prose, a number goes stale the moment a parameter changes, with
//! nothing to notice. So a walk does not type them: it names how to read them from the run,
//! and the page is refused if any cannot be read.
//!
//! - `{{expression}}` is a number from the run, written with four significant figures, or
//!   `{{expression:.2}}` with two decimals. The expressions:
//!   - `first(VAR >= 1)` — the time of the first sample meeting the condition (`>=`, `>`,
//!     `<=`, `<`), and `first(VAR < 1, after EXPR)` the first at or after a time. A
//!     condition Rumoca turned into an event is sampled at the event itself, before and
//!     after, so the time is the event's, not the next output sample's.
//!   - `max(VAR)`, `min(VAR)`, and `tmax(VAR)`, `tmin(VAR)` for when; each takes
//!     `, from EXPR` and `, to EXPR` to look only between two times.
//!   - `at(VAR, EXPR)` — the value at the last sample at or before that time (after an
//!     event at that very time, the value after it).
//!   - `count(VAR)`, with the same `, from EXPR` and `, to EXPR` — how many samples it has
//!     from the first time up to, and not including, the second. `count(solver.h, …)` is
//!     how many steps the solver began there (2026-12-27).
//!   - `start`, `end` — the run's first and last sample times; and plain numbers.
//!   - `solver.h` and `solver.order` — the solver's step size and BDF order, read as
//!     variables sampled at each step's start, so `at(solver.order, t)` is the order of
//!     the step covering t, and `min(solver.h, from …)` the least step after a time.
//!   - `event(N)` — when Rumoca entered Event Mode for the Nth time, counted from 1;
//!     `event_count` — how many times it did (`MeEventRecord`, the run's `events`).
//!   - `param(NAME)` — a parameter's value as Flatten recorded its binding: a literal, or
//!     the literal of the variable it names (2026-12-23, for model walks). Needs no run. A
//!     binding that is an expression is refused rather than evaluated.
//!   - `+`, `-`, `*` and `/` between them, products first, and parentheses to group:
//!     `first(low.rho_dollars >= 1) - 0.1`.
//!   - `clock.behind` and `clock.missed`: in a realtime co-simulation, how many milliseconds
//!     the plant was behind the clock at the end of each pass, and the same for only the
//!     passes that got no command, so `count(clock.missed)` counts those (`plant_clock`).
//! - `[[src: text]]` links the one line of the source holding `text`; a click lights that
//!   line in the report's source panel. Text found on no line, or on more than one, is an
//!   error rather than a guess.
//! - `[[hrw://stage/Events/node/roots[0] | the words]]` links a place in the compile: a
//!   stage, or a node of one, which a click opens (2026-12-17: so a walk ties a feature of
//!   the run to the stage that produced it). The link must parse (`links::parse_hrw_link`)
//!   and its node be in the report's data, or the prose is refused.
//!
//! **What this does not check is the prose around the marks.** A sentence can still say
//! "rises" of a value that falls; the numbers it quotes are true, its words are Claude's.

use serde_json::Value;

/// The run a walk's numbers are read from: the report's `simulation` data
/// (`simulation_view::to_json`) — its sample times, and each series's values, `None`
/// where the value was not finite.
pub struct Run {
    times: Vec<f64>,
    series: Vec<(String, Vec<Option<f64>>)>,
    /// The solver's accepted steps (`diagnostics.steps`): when each started, and its size
    /// and BDF order. Empty when the backend reported none.
    step_starts: Vec<f64>,
    step_sizes: Vec<Option<f64>>,
    step_orders: Vec<Option<f64>>,
    /// How far the plant was behind the clock (`clock.line`), and the passes with no command
    /// (`clock.missed`): times and milliseconds. `None` when the run has no clock.
    behind: Option<Samples>,
    missed: Option<Samples>,
    /// When Rumoca entered Event Mode, in order (`events`).
    events: Vec<f64>,
    /// Whether this is a run at all: a model walk is checked against the compile alone,
    /// with an empty run ([`Run::empty`]) that holds only the parameters.
    simulated: bool,
    /// Flatten's variables (`with_parameters`), for `param(NAME)`.
    parameters: serde_json::Map<String, Value>,
}

/// Times, and a value at each.
type Samples = (Vec<f64>, Vec<Option<f64>>);

/// How far the plant was behind the clock, in milliseconds, at the end of each pass.
pub const CLOCK_BEHIND: &str = "clock.behind";
/// The same, for only the passes that got no command.
pub const CLOCK_MISSED: &str = "clock.missed";
/// The solver's step size, read as a variable sampled at each step's start.
pub const SOLVER_H: &str = "solver.h";
/// The solver's BDF order, the same way.
pub const SOLVER_ORDER: &str = "solver.order";

impl Run {
    /// `None` when the report carries no successful run.
    pub fn from_report(simulation: &Value) -> Option<Self> {
        if simulation["simulated"] != true {
            return None;
        }
        let times = simulation["times"]
            .as_array()?
            .iter()
            .filter_map(Value::as_f64)
            .collect();
        let series = simulation["series"]
            .as_array()?
            .iter()
            .map(|s| {
                let values = s["values"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(Value::as_f64)
                    .collect();
                (s["name"].as_str().unwrap_or_default().to_owned(), values)
            })
            .collect();
        let steps = simulation["diagnostics"]["steps"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let field = |key: &str| steps.iter().map(|s| s[key].as_f64()).collect::<Vec<_>>();
        let clock = |key: &str| {
            let points = simulation["clock"][key].as_array()?;
            Some((
                points.iter().filter_map(|p| p[0].as_f64()).collect(),
                points.iter().map(|p| p[1].as_f64()).collect(),
            ))
        };
        Some(Self {
            behind: clock("line"),
            missed: clock("missed"),
            times,
            series,
            step_starts: field("start").into_iter().flatten().collect(),
            step_sizes: field("h"),
            step_orders: field("order"),
            events: simulation["events"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| e["time"].as_f64())
                .collect(),
            simulated: true,
            parameters: serde_json::Map::new(),
        })
    }

    /// **No run**: what a model walk is checked against when the report has none. A
    /// mark that reads the run says so; `param` still reads the compile.
    pub fn empty() -> Self {
        Self {
            times: Vec::new(),
            series: Vec::new(),
            step_starts: Vec::new(),
            step_sizes: Vec::new(),
            step_orders: Vec::new(),
            behind: None,
            missed: None,
            events: Vec::new(),
            simulated: false,
            parameters: serde_json::Map::new(),
        }
    }

    /// Whether this is a successful run, rather than [`Run::empty`].
    pub fn simulated(&self) -> bool {
        self.simulated
    }

    /// **The parameters `param(NAME)` reads**: Flatten's variables, from the stage's value
    /// in the report (`variables`, each with Rumoca's `binding`).
    pub fn with_parameters(mut self, flatten: &Value) -> Self {
        if let Some(variables) = flatten["variables"].as_object() {
            self.parameters = variables.clone();
        }
        self
    }

    /// **A parameter's value, as Rumoca recorded it**: the variable's binding in Flatten,
    /// when it is a literal number (`Literal` `Real`, `Integer`, or `Boolean` as 1 or 0),
    /// following a binding that names another variable (`soviet.kin.beta = soviet.beta`) to
    /// that one's. **Nothing is evaluated**: a binding that is an expression is refused,
    /// since computing it would be HRW's arithmetic standing in for Rumoca's.
    fn parameter(&self, name: &str) -> Result<f64, String> {
        let mut at = name.to_owned();
        for _ in 0..32 {
            let Some(variable) = self.parameters.get(&at) else {
                return Err(format!("param({name}): no variable `{at}` in Flatten"));
            };
            let binding = &variable["binding"];
            let literal = &binding["Literal"]["value"];
            if let Some(n) = literal["Real"]
                .as_f64()
                .or_else(|| literal["Integer"].as_f64())
            {
                return Ok(n);
            }
            if let Some(b) = literal["Boolean"].as_bool() {
                return Ok(f64::from(u8::from(b)));
            }
            match binding["VarRef"]["name"]["name"].as_str() {
                Some(next) => at = next.to_owned(),
                None if binding.is_null() => {
                    return Err(format!("param({name}): `{at}` has no binding in Flatten"));
                }
                None => {
                    return Err(format!(
                        "param({name}): `{at}`'s binding is an expression, not a number; \
                         quote its line with [[src: …]] instead"
                    ));
                }
            }
        }
        Err(format!(
            "param({name}): its bindings name each other in a ring"
        ))
    }

    /// A variable's sample times and samples, by its exact name: a trajectory, or the
    /// solver's [`SOLVER_H`] and [`SOLVER_ORDER`], sampled at each step's start.
    fn samples(&self, name: &str) -> Result<(&[f64], &[Option<f64>]), String> {
        if !self.simulated {
            return Err(format!("`{name}`: the report has no successful run"));
        }
        if name == CLOCK_BEHIND || name == CLOCK_MISSED {
            let clock = if name == CLOCK_BEHIND {
                &self.behind
            } else {
                &self.missed
            };
            return clock
                .as_ref()
                .map(|(times, values)| (times.as_slice(), values.as_slice()))
                .ok_or_else(|| {
                    format!("`{name}`: only a realtime co-simulation that kept the clock has one")
                });
        }
        if name == SOLVER_H || name == SOLVER_ORDER {
            if self.step_starts.is_empty() {
                return Err(format!(
                    "`{name}`: this run's backend reported no solver steps"
                ));
            }
            let values = if name == SOLVER_H {
                &self.step_sizes
            } else {
                &self.step_orders
            };
            return Ok((&self.step_starts, values));
        }
        Ok((&self.times, self.values(name)?))
    }

    /// A variable's samples, by its exact name.
    pub fn values(&self, name: &str) -> Result<&[Option<f64>], String> {
        self.series
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_slice())
            .ok_or_else(|| format!("no variable `{name}` in the run"))
    }

    pub fn has(&self, name: &str) -> bool {
        self.series.iter().any(|(n, _)| n == name)
    }

    pub fn span(&self) -> Option<(f64, f64)> {
        Some((*self.times.first()?, *self.times.last()?))
    }
}

// ---- Expressions ----

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Name(String),
    Compare(&'static str),
    Plus,
    Minus,
    Times,
    Divide,
    Open,
    Close,
    Comma,
}

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit()
            || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit))
        {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || chars[i] == '.'
                    || ((chars[i] == 'e' || chars[i] == 'E') && i > start)
                    || ((chars[i] == '-' || chars[i] == '+') && matches!(chars[i - 1], 'e' | 'E')))
            {
                i += 1;
            }
            let number: String = chars[start..i].iter().collect();
            out.push(Token::Number(
                number
                    .parse()
                    .map_err(|_| format!("`{number}` is not a number"))?,
            ));
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '.' | '[' | ']'))
            {
                i += 1;
            }
            out.push(Token::Name(chars[start..i].iter().collect()));
        } else {
            let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
            let (token, width) = match (c, two.as_str()) {
                (_, ">=") => (Token::Compare(">="), 2),
                (_, "<=") => (Token::Compare("<="), 2),
                ('>', _) => (Token::Compare(">"), 1),
                ('<', _) => (Token::Compare("<"), 1),
                ('+', _) => (Token::Plus, 1),
                ('-', _) => (Token::Minus, 1),
                ('*', _) => (Token::Times, 1),
                ('/', _) => (Token::Divide, 1),
                ('(', _) => (Token::Open, 1),
                (')', _) => (Token::Close, 1),
                (',', _) => (Token::Comma, 1),
                _ => return Err(format!("`{c}` is not part of an expression")),
            };
            out.push(token);
            i += width;
        }
    }
    Ok(out)
}

/// A reader over the tokens, evaluating as it goes.
struct Reader<'a> {
    tokens: Vec<Token>,
    at: usize,
    run: &'a Run,
}

impl Reader<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        token
    }

    fn expect(&mut self, want: &Token, what: &str) -> Result<(), String> {
        match self.next() {
            Some(t) if &t == want => Ok(()),
            _ => Err(format!("expected {what}")),
        }
    }

    fn name(&mut self, what: &str) -> Result<String, String> {
        match self.next() {
            Some(Token::Name(n)) => Ok(n),
            _ => Err(format!("expected {what}")),
        }
    }

    /// `product (('+' | '-') product)*`
    fn expression(&mut self) -> Result<f64, String> {
        let mut value = self.product()?;
        loop {
            match self.peek() {
                Some(Token::Plus) => {
                    self.at += 1;
                    value += self.product()?;
                }
                Some(Token::Minus) => {
                    self.at += 1;
                    value -= self.product()?;
                }
                _ => return Ok(value),
            }
        }
    }

    /// `term (('*' | '/') term)*`: multiplication before addition, as usual.
    fn product(&mut self) -> Result<f64, String> {
        let mut value = self.term()?;
        loop {
            match self.peek() {
                Some(Token::Times) => {
                    self.at += 1;
                    value *= self.term()?;
                }
                Some(Token::Divide) => {
                    self.at += 1;
                    let by = self.term()?;
                    if by == 0.0 {
                        return Err("division by zero".to_owned());
                    }
                    value /= by;
                }
                _ => return Ok(value),
            }
        }
    }

    fn term(&mut self) -> Result<f64, String> {
        match self.next() {
            Some(Token::Number(n)) => Ok(n),
            Some(Token::Minus) => Ok(-self.term()?),
            Some(Token::Open) => {
                let value = self.expression()?;
                self.expect(&Token::Close, "`)`")?;
                Ok(value)
            }
            Some(Token::Name(name)) => match name.as_str() {
                "start" => Ok(self.run.span().ok_or("the run has no samples")?.0),
                "end" => Ok(self.run.span().ok_or("the run has no samples")?.1),
                "event_count" => Ok(self.run.events.len() as f64),
                "event" => {
                    self.expect(&Token::Open, "`(` after `event`")?;
                    let n = self.expression()?;
                    self.expect(&Token::Close, "`)`")?;
                    let count = self.run.events.len();
                    if n.fract() != 0.0 || n < 1.0 {
                        return Err(format!("event({n}): events are counted from 1"));
                    }
                    self.run
                        .events
                        .get(n as usize - 1)
                        .copied()
                        .ok_or_else(|| format!("event({n}): the run has {count} events"))
                }
                "first" | "max" | "min" | "tmax" | "tmin" | "at" | "count" => self.call(&name),
                "param" => {
                    self.expect(&Token::Open, "`(` after `param`")?;
                    let variable = self.name("a parameter")?;
                    self.expect(&Token::Close, "`)`")?;
                    self.run.parameter(&variable)
                }
                other => Err(format!(
                    "`{other}` is not a function: first, max, min, tmax, tmin, at, count, \
                     event, event_count, param, start, end"
                )),
            },
            _ => Err("expected a number or a function".to_owned()),
        }
    }

    /// Optional `, from EXPR`, `, to EXPR` and `, after EXPR`, then `)`.
    fn options(&mut self) -> Result<Options, String> {
        let mut options = Options::default();
        while self.peek() == Some(&Token::Comma) {
            self.at += 1;
            let word = self.name("`from`, `to` or `after`")?;
            let value = self.expression()?;
            match word.as_str() {
                "from" => options.from = Some(value),
                "to" => options.to = Some(value),
                "after" => options.after = Some(value),
                other => return Err(format!("`{other}`: expected `from`, `to` or `after`")),
            }
        }
        self.expect(&Token::Close, "`)`")?;
        Ok(options)
    }

    fn call(&mut self, function: &str) -> Result<f64, String> {
        self.expect(&Token::Open, &format!("`(` after `{function}`"))?;
        let variable = self.name("a variable")?;
        let (times, values) = self.run.samples(&variable)?;
        match function {
            "first" => {
                let Some(Token::Compare(op)) = self.next() else {
                    return Err("`first` needs a condition: first(VAR >= 1)".to_owned());
                };
                let bound = self.expression()?;
                let options = self.options()?;
                let after = options.after.unwrap_or(f64::NEG_INFINITY);
                let met = |v: f64| match op {
                    ">=" => v >= bound,
                    ">" => v > bound,
                    "<=" => v <= bound,
                    _ => v < bound,
                };
                times
                    .iter()
                    .zip(values)
                    .find(|(t, v)| **t >= after && v.is_some_and(met))
                    .map(|(t, _)| *t)
                    .ok_or_else(|| format!("`{variable}` is never {op} {bound}"))
            }
            "at" => {
                self.expect(&Token::Comma, "`,` and a time")?;
                let t = self.expression()?;
                self.expect(&Token::Close, "`)`")?;
                let i = times.partition_point(|x| *x <= t);
                let i = i
                    .checked_sub(1)
                    .ok_or_else(|| format!("t = {t} is before the run"))?;
                values[i].ok_or_else(|| format!("`{variable}` is not finite at t = {t}"))
            }
            "count" => {
                let options = self.options()?;
                let from = options.from.unwrap_or(f64::NEG_INFINITY);
                let to = options.to.unwrap_or(f64::INFINITY);
                Ok(times.iter().filter(|t| **t >= from && **t < to).count() as f64)
            }
            _ => {
                let options = self.options()?;
                let (from, to) = (
                    options.from.unwrap_or(f64::NEG_INFINITY),
                    options.to.unwrap_or(f64::INFINITY),
                );
                let mut best: Option<(f64, f64)> = None;
                for (t, v) in times.iter().zip(values) {
                    let Some(v) = *v else { continue };
                    if *t < from || *t > to {
                        continue;
                    }
                    let better = match function {
                        "max" | "tmax" => best.is_none_or(|b| v > b.1),
                        _ => best.is_none_or(|b| v < b.1),
                    };
                    if better {
                        best = Some((*t, v));
                    }
                }
                let (t, v) = best.ok_or_else(|| format!("`{variable}` has no samples there"))?;
                Ok(if function.starts_with('t') { t } else { v })
            }
        }
    }
}

#[derive(Default)]
struct Options {
    from: Option<f64>,
    to: Option<f64>,
    after: Option<f64>,
}

/// **Whether a text's marks read the run**: any `{{…}}` other than numbers and `param(…)`,
/// which reads the compile. The window starts a run for a walk that reads one, and must not
/// for a model walk that only quotes parameters (2026-12-23: it waited for ever for a run).
pub fn reads_the_run(text: &str) -> bool {
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            return false;
        };
        let expression = after[..end].split(':').next().unwrap_or_default();
        // Take each `param(…)` out; anything else with a letter in it is a run's.
        let mut left = expression.to_owned();
        while let Some(at) = left.find("param(") {
            match left[at..].find(')') {
                Some(close) => left.replace_range(at..at + close + 1, ""),
                None => break,
            }
        }
        if names_something(&left) {
            return true;
        }
        rest = &after[end + 2..];
    }
    false
}

/// Whether an expression names something (a variable, a function), letters outside a
/// number: `1e-3`'s `e` is part of the number, so `{{1e-3}}` reads no run (sweep,
/// 2026-12-23: it started one).
fn names_something(expression: &str) -> bool {
    let chars: Vec<char> = expression.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            // A number: digits and a point, then an exponent if one follows.
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                let mut k = i + 1;
                if k < chars.len() && (chars[k] == '+' || chars[k] == '-') {
                    k += 1;
                }
                if k < chars.len() && chars[k].is_ascii_digit() {
                    i = k;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
            }
            continue;
        }
        if c.is_alphabetic() {
            return true;
        }
        i += 1;
    }
    false
}

/// The value of an expression over the run.
pub fn evaluate(expression: &str, run: &Run) -> Result<f64, String> {
    let mut reader = Reader {
        tokens: tokens(expression)?,
        at: 0,
        run,
    };
    let value = reader.expression()?;
    if reader.at < reader.tokens.len() {
        return Err("more after the expression than it can read".to_owned());
    }
    Ok(value)
}

/// A number as prose shows it: four significant figures with trailing zeros dropped, or
/// `decimals` places when the mark asks.
fn written(value: f64, decimals: Option<usize>) -> String {
    if let Some(d) = decimals {
        return format!("{value:.d$}");
    }
    if value == 0.0 || !value.is_finite() {
        return value.to_string();
    }
    let places = (3 - value.abs().log10().floor() as i64).max(0) as usize;
    let text = format!("{value:.places$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// Private-use characters around a source link's number while the prose is escaped.
const OPEN: char = '\u{E000}';
const CLOSE: char = '\u{E001}';

/// **A walk's prose as the page shows it**: numbers read from the run, source links found,
/// then `crate::compile_report::prose_html`. Every mark that cannot be resolved is named in
/// the error, so a page is never written with a guess in it.
pub fn render(
    text: &str,
    run: Option<&Run>,
    source: Option<&[String]>,
    places: Option<Places<'_>>,
) -> Result<String, Vec<String>> {
    let (marked, links) = resolve(text, run, source, places)?;
    let mut html = crate::compile_report::prose_html(&marked);
    for (i, found) in links.iter().enumerate() {
        let escape = crate::compile_report::escape_html;
        let link = match found {
            Link::Source { line, wanted } => format!(
                "<a class=\"walk-src\" href=\"#\" data-line=\"{line}\" title=\"line {line} of the source\"><code>{}</code></a>",
                escape(wanted)
            ),
            Link::Place { url, text, place } => format!(
                "<a class=\"walk-place\" href=\"#\" data-stage=\"{}\" data-path=\"{}\" title=\"{}\">{}</a>",
                escape(&place.stage),
                escape(&serde_json::to_string(&place.path).unwrap_or_default()),
                escape(url),
                crate::compile_report::inline_marks(&escape(text))
            ),
            // The page holds no absolute path: the extension finds the file under the
            // repository (`open-file`, base `repo`), as Parse's Summary's links do.
            Link::Code {
                text, path, line, ..
            } => format!(
                "<a class=\"walk-code\" href=\"#\" data-file=\"{}\" data-line=\"{}\" title=\"{}\">{}</a>",
                escape(path),
                line.map_or_else(String::new, |n| n.to_string()),
                escape(&match line {
                    Some(n) => format!("{path}, line {n}"),
                    None => path.clone(),
                }),
                crate::compile_report::inline_marks(&escape(text))
            ),
            // By its path from hrw/, and opened by the extension (`open-page`).
            Link::Page { url, text } => format!(
                "<a class=\"walk-page\" href=\"#\" data-page=\"{}\" title=\"{}\">{}</a>",
                escape(url.strip_prefix("hrw://page/").unwrap_or(url)),
                escape(url),
                crate::compile_report::inline_marks(&escape(text))
            ),
            // Armed by the extension (`arm-breakpoint`), under the repository.
            Link::Breakpoint {
                text, path, line, ..
            } => format!(
                "<a class=\"walk-break\" href=\"#\" data-file=\"{}\" data-line=\"{line}\" title=\"Arm a breakpoint at {}, line {line}\">\u{23fa} {}</a>",
                escape(path),
                escape(path),
                crate::compile_report::inline_marks(&escape(text))
            ),
        };
        html = html.replace(&format!("{OPEN}{i}{CLOSE}"), &link);
    }
    Ok(html)
}

/// **A place in the compile a walk's prose links to**: a stage, by the report's key
/// (`"events"`), and a path in its value as the page spells it (empty for the whole
/// stage).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub stage: String,
    pub path: Vec<String>,
}

/// **Where a link in a walk's prose leads**: a place in the compile, or a place in the
/// code (Doug, 2026-12-24: a stage walk pairs what the window shows with the Rumoca code
/// that produced it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Place(Place),
    /// `hrw://src/<file>#<symbol>`: a file under the repository, by its path from the
    /// repository's root, and the line the symbol is defined on (`bridge::resolve_source`).
    Code {
        path: String,
        line: Option<usize>,
    },
    /// `hrw://breakpoint/src/<file>#<symbol>`: a breakpoint at that line of a Rust or C++ file,
    /// armed when clicked (`docs/ideas.md` #103).
    Breakpoint {
        path: String,
        line: usize,
    },
    /// `hrw://page/<path>#<scenario>/<moment>`: a page of recorded runs, opened in a VS
    /// Code tab at that moment (`bridge::resolve_page`).
    Page,
}

/// What finds a link's target, or says why there is none: the report's data and the
/// repository, behind a function so this module needs neither
/// (`compile_report::check_walk` supplies it).
pub type Places<'a> = &'a dyn Fn(&str) -> Result<Target, String>;

/// A link found in a walk's prose.
enum Link {
    /// `[[src: text]]`: the one source line holding `text`, counted from 1.
    Source { line: usize, wanted: String },
    /// `[[hrw://… | text]]`: a stage, or a node of one.
    Place {
        url: String,
        text: String,
        place: Place,
    },
    /// `[[hrw://src/… | text]]`: a place in the code.
    Code {
        url: String,
        text: String,
        path: String,
        line: Option<usize>,
    },
    /// `[[hrw://breakpoint/src/… | text]]`: a breakpoint to arm there.
    Breakpoint {
        url: String,
        text: String,
        path: String,
        line: usize,
    },
    /// `[[hrw://page/… | text]]`: a moment on one of HRW's pages of recorded runs.
    Page { url: String, text: String },
}

/// **The same prose as Markdown, for HRW's window**, which draws Markdown notes: the numbers
/// are resolved exactly as for the page, and a source link becomes
/// `` [`text`](hrw://source/LINE) ``, the link that lights that line in the window's source
/// panel. The rest of the prose is Markdown already (`**bold**`, `` `code` ``, lists).
pub fn render_markdown(
    text: &str,
    run: Option<&Run>,
    source: Option<&[String]>,
    places: Option<Places<'_>>,
) -> Result<String, Vec<String>> {
    let (mut markdown, links) = resolve(text, run, source, places)?;
    for (i, found) in links.iter().enumerate() {
        let link = match found {
            Link::Source { line, wanted } => {
                // A code span holding a backtick needs a longer fence, and spaces inside.
                let code = if wanted.contains('`') {
                    format!("`` {wanted} ``")
                } else {
                    format!("`{wanted}`")
                };
                format!("[{code}](hrw://source/{line})")
            }
            // The window follows the link itself (`links::parse_hrw_link`): a place, or
            // the code opened in VS Code (`links::carry_outside`).
            Link::Place { url, text, .. }
            | Link::Code { url, text, .. }
            | Link::Page { url, text } => {
                format!("[{text}]({url})")
            }
            Link::Breakpoint { url, text, .. } => format!("[\u{23fa} {text}]({url})"),
        };
        markdown = markdown.replace(&format!("{OPEN}{i}{CLOSE}"), &link);
    }
    Ok(markdown)
}

/// **A figure's caption** (`crate::figure`): plain words whose only marks are numbers. A
/// link is refused, since a film's words change as it plays and nothing in them can be
/// clicked.
pub fn numbers(text: &str, run: &Run) -> Result<String, Vec<String>> {
    if text.contains("[[") {
        return Err(vec![
            "a figure's caption has no links: put them in the stop's text".to_owned(),
        ]);
    }
    resolve(text, Some(run), None, None).map(|(plain, _)| plain)
}

/// The marks of `text` resolved: numbers written in, and each link swapped for a
/// numbered placeholder (`OPEN` n `CLOSE`) with what it found. Every mark that cannot be
/// resolved is in the error.
fn resolve(
    text: &str,
    run: Option<&Run>,
    source: Option<&[String]>,
    places: Option<Places<'_>>,
) -> Result<(String, Vec<Link>), Vec<String>> {
    let mut problems = Vec::new();
    // Numbers first: they become plain text.
    let mut plain = String::new();
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        plain.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let Some(close) = after.find("}}") else {
            problems.push("a `{{` is never closed".to_owned());
            rest = "";
            break;
        };
        let mark = &after[..close];
        let (expression, decimals) = match mark.rsplit_once(":.") {
            Some((e, d)) => match d.trim().parse::<usize>() {
                Ok(d) => (e, Some(d)),
                // Refused, not read as no decimals: the walk asked for something it
                // did not get (sweep, 2026-12-23).
                Err(_) => {
                    problems.push(format!(
                        "`{{{{{mark}}}}}`: the decimals after `:.` must be a whole number"
                    ));
                    plain.push_str(mark);
                    rest = &after[close + 2..];
                    continue;
                }
            },
            None => (mark, None),
        };
        match run {
            None => problems.push(format!("`{{{{{mark}}}}}`: the report has no run to read")),
            Some(run) => match evaluate(expression, run) {
                Ok(v) => plain.push_str(&written(v, decimals)),
                Err(e) => problems.push(format!("`{{{{{mark}}}}}`: {e}")),
            },
        }
        rest = &after[close + 2..];
    }
    plain.push_str(rest);

    // Source links: swapped for numbered placeholders that survive escaping.
    let mut links: Vec<Link> = Vec::new();
    let mut marked = String::new();
    let mut rest = plain.as_str();
    while let Some(open) = rest.find("[[src:") {
        marked.push_str(&rest[..open]);
        let after = &rest[open + 6..];
        let Some(close) = after.find("]]") else {
            problems.push("a `[[src:` is never closed".to_owned());
            rest = "";
            break;
        };
        let wanted = after[..close].trim();
        let lines: Vec<usize> = source
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter(|(_, line)| line.contains(wanted))
            .map(|(i, _)| i + 1)
            .collect();
        match lines[..] {
            [line] => {
                marked.push(OPEN);
                marked.push_str(&links.len().to_string());
                marked.push(CLOSE);
                links.push(Link::Source {
                    line,
                    wanted: wanted.to_owned(),
                });
            }
            _ if source.is_none() => {
                problems.push(format!("`[[src: {wanted}]]`: the report has no source"))
            }
            [] => problems.push(format!("`[[src: {wanted}]]`: on no line of the source")),
            _ => problems.push(format!(
                "`[[src: {wanted}]]`: on {} lines ({lines:?}), so which is meant is a guess",
                lines.len()
            )),
        }
        rest = &after[close + 2..];
    }
    marked.push_str(rest);

    // Links into the compile: `[[hrw://… | text]]`, checked by `places`.
    let mut placed = String::new();
    let mut rest = marked.as_str();
    while let Some(open) = rest.find("[[hrw://") {
        placed.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let Some(close) = after.find("]]") else {
            problems.push("a `[[hrw://` is never closed".to_owned());
            rest = "";
            break;
        };
        let inside = &after[..close];
        rest = &after[close + 2..];
        let Some((url, text)) = inside.split_once('|') else {
            problems.push(format!(
                "`[[{inside}]]`: a link is `[[hrw://… | the words to click]]`"
            ));
            continue;
        };
        let (url, text) = (url.trim(), text.trim());
        let found = match places {
            None => Err("the report has nothing to link to".to_owned()),
            Some(places) => places(url),
        };
        match found {
            Ok(target) => {
                placed.push(OPEN);
                placed.push_str(&links.len().to_string());
                placed.push(CLOSE);
                let (url, text) = (url.to_owned(), text.to_owned());
                links.push(match target {
                    Target::Place(place) => Link::Place { url, text, place },
                    Target::Page => Link::Page { url, text },
                    Target::Code { path, line } => Link::Code {
                        url,
                        text,
                        path,
                        line,
                    },
                    Target::Breakpoint { path, line } => Link::Breakpoint {
                        url,
                        text,
                        path,
                        line,
                    },
                });
            }
            Err(e) => problems.push(format!("`[[{url} | …]]`: {e}")),
        }
    }
    placed.push_str(rest);
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok((placed, links))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A run whose `p` rises through 1 at an event at t = 2 (sampled twice, before and
    /// after, as Rumoca samples an event) and falls back below 1 at t = 3.
    fn run() -> Run {
        Run::from_report(&json!({
            "simulated": true,
            "times":  [0.0, 1.0, 2.0, 2.0, 2.5, 3.0, 3.0, 4.0],
            "series": [
                { "name": "low.p", "values": [0.2, 0.6, 0.999, 1.0, 1.4, 1.0, 0.999, 0.5] },
                { "name": "q", "values": [0.0, null, 1.0, 1.0, 2.0, 3.0, 3.0, 4.0] },
            ],
        }))
        .expect("a run")
    }

    #[test]
    fn expressions_read_the_run() {
        let r = run();
        let e = |x: &str| evaluate(x, &r).unwrap();
        assert_eq!(e("first(low.p >= 1)"), 2.0, "the event's own time");
        assert_eq!(e("first(low.p < 1, after first(low.p >= 1) + 0.1)"), 3.0);
        assert_eq!(e("max(low.p)"), 1.4);
        assert_eq!(e("tmax(low.p)"), 2.5);
        assert_eq!(e("min(low.p, from 1, to 3)"), 0.6);
        assert_eq!(e("at(low.p, 2)"), 1.0, "after the event at that time");
        assert_eq!(e("at(low.p, 2.4)"), 1.0);
        assert_eq!(e("end - start"), 4.0);
        assert_eq!(e("first(low.p >= 1) - 0.5"), 1.5);
        assert_eq!(e("1 + max(low.p) * 10 / 2"), 8.0, "products first");
        assert_eq!(e("(1 + max(low.p)) * 10"), 24.0, "unless grouped");
        assert_eq!(e("max(q)"), 4.0, "a sample that is not finite is skipped");
    }

    /// Every way an expression can fail is an error, never a nearby number.
    #[test]
    fn an_expression_that_cannot_be_read_is_refused() {
        let r = run();
        for (expression, says) in [
            ("first(nope >= 1)", "no variable `nope`"),
            ("first(low.p >= 9)", "never >= 9"),
            ("first(low.p)", "needs a condition"),
            ("at(low.p, -1)", "before the run"),
            ("at(q, 1)", "not finite"),
            ("max(low.p, from 9)", "no samples there"),
            ("mean(low.p)", "not a function"),
            ("max(low.p) 3", "more after"),
            ("max(low.p, by 3)", "expected `from`"),
            ("max(low.p) / 0", "division by zero"),
        ] {
            let error = evaluate(expression, &r).unwrap_err();
            assert!(error.contains(says), "{expression}: {error}");
        }
    }

    #[test]
    fn numbers_are_written_to_four_figures_or_as_asked() {
        assert_eq!(written(73.782_696, None), "73.78");
        assert_eq!(written(23.569, None), "23.57");
        assert_eq!(written(0.0225, None), "0.0225");
        assert_eq!(written(1.0, None), "1");
        assert_eq!(written(688.71, None), "688.7");
        assert_eq!(written(12_345.6, None), "12346");
        assert_eq!(written(73.782_696, Some(1)), "73.8");
    }

    /// The marks become numbers and links; the rest is `prose_html`, escaped.
    #[test]
    fn prose_carries_numbers_and_source_links() {
        let source = vec![
            "model M".to_owned(),
            "  der(c) = beta / Lambda * n - lambda * c;".to_owned(),
            "  x = a < b;".to_owned(),
        ];
        let html = render(
            "It crosses at t = {{first(low.p >= 1)}} s, peaking at {{max(low.p):.2}}.\n\n\
             See [[src: der(c) = beta]] and [[src: a < b]].",
            Some(&run()),
            Some(&source),
            None,
        )
        .unwrap();
        assert!(html.contains("t = 2 s, peaking at 1.40."), "{html}");
        assert!(html.contains("data-line=\"2\""), "{html}");
        assert!(html.contains("<code>a &lt; b</code>"), "escaped: {html}");
        assert!(
            html.starts_with("<p>") && html.matches("<p>").count() == 2,
            "{html}"
        );
    }

    /// The window's form: the same numbers, and a source link that HRW's window follows.
    #[test]
    fn markdown_prose_links_to_the_windows_source_panel() {
        let source = vec!["model M".to_owned(), "  x = `odd`;".to_owned()];
        let markdown = render_markdown(
            "**Peak** {{max(low.p):.2}} at [[src: model M]], see [[src: `odd`]].",
            Some(&run()),
            Some(&source),
            None,
        )
        .unwrap();
        assert_eq!(
            markdown,
            "**Peak** 1.40 at [`model M`](hrw://source/1), see [`` `odd` ``](hrw://source/2)."
        );
        let problems = render_markdown("[[src: nowhere]]", Some(&run()), Some(&source), None);
        assert!(problems.is_err(), "a failed mark refuses the markdown too");
    }

    /// A `param` mark reads the compile, so a text with only those needs no run; any other
    /// function, or `start`/`end`, does.
    #[test]
    fn only_a_mark_on_the_run_needs_a_run() {
        assert!(!reads_the_run(
            "beta is {{param(core.beta):.4}} and {{2 * 3}}"
        ));
        assert!(!reads_the_run("no marks at all, [[src: x = 1]]"));
        assert!(reads_the_run("{{param(k)}} then {{first(h <= 0)}}"));
        assert!(reads_the_run("{{end - param(t_button)}}"));
        assert!(reads_the_run("{{event_count}}"));
        // A number's exponent is not a name (sweep, 2026-12-23).
        assert!(!reads_the_run("{{1e-3 * 2.5E+2}} and {{.5e3}}"));
        assert!(
            reads_the_run("{{2e}}"),
            "an `e` with no exponent after it is a name"
        );
    }

    /// Every mark that cannot be resolved is named, all at once.
    #[test]
    fn a_mark_that_cannot_be_resolved_refuses_the_prose() {
        let source = vec!["a = 1;".to_owned(), "b = a;".to_owned()];
        let problems = render(
            "{{first(zz > 0)}} [[src: a]] [[src: nowhere]] {{max(low.p)",
            Some(&run()),
            Some(&source),
            None,
        )
        .unwrap_err();
        let all = problems.join("\n");
        assert!(all.contains("no variable `zz`"), "{all}");
        assert!(all.contains("on 2 lines"), "two lines hold `a`: {all}");
        assert!(all.contains("on no line"), "{all}");
        assert!(all.contains("never closed"), "{all}");
        // Decimals that are not a number are refused, not read as none.
        let decimals = render("{{1:.two}}", Some(&run()), None, None).unwrap_err();
        assert!(decimals.join("\n").contains("whole number"), "{decimals:?}");
        let none = render("{{end}}", None, None, None).unwrap_err();
        assert!(none[0].contains("no run"), "{none:?}");
    }

    /// How far a realtime plant was behind the clock is read by name, and so is the count of
    /// passes that got no command; a run without a clock says so rather than reading zero.
    #[test]
    fn the_plants_clock_is_read_by_name() {
        let mut data = json!({
            "simulated": true,
            "times": [0.1, 0.2, 0.3],
            "series": [ { "name": "x", "values": [0.0, 1.0, 2.0] } ],
            "clock": { "line": [[0.1, 0.0], [0.2, 1.5], [0.3, 4.0]], "missed": [[0.2, 1.5]] },
        });
        let timed = Run::from_report(&data).expect("a run");
        assert_eq!(evaluate("max(clock.behind)", &timed), Ok(4.0));
        assert_eq!(evaluate("at(clock.behind, 0.2)", &timed), Ok(1.5));
        assert_eq!(evaluate("count(clock.missed)", &timed), Ok(1.0));
        data["clock"] = serde_json::Value::Null;
        let untimed = Run::from_report(&data).expect("a run");
        let error = evaluate("count(clock.missed)", &untimed).unwrap_err();
        assert!(error.contains("only a realtime"), "{error}");
    }

    /// A run with solver steps and events, as the page carries them: steps start at 0,
    /// 1, 2 and 2.5 (the last a restart at an event inside the step before), and events at
    /// 2 and 2.5.
    fn solved() -> Run {
        Run::from_report(&json!({
            "simulated": true,
            "times": [0.0, 1.0, 2.0, 3.0],
            "series": [ { "name": "x", "values": [0.0, 1.0, 2.0, 3.0] } ],
            "diagnostics": { "steps": [
                { "start": 0.0, "t": 1.0, "h": 1.0, "order": 1 },
                { "start": 1.0, "t": 2.0, "h": 1.0, "order": 3 },
                { "start": 2.0, "t": 3.0, "h": 1.0, "order": 4 },
                { "start": 2.5, "t": 2.5001, "h": 0.0001, "order": 1 },
            ] },
            "events": [ { "time": 2.0 }, { "time": 2.5 } ],
        }))
        .expect("a run")
    }

    /// **The solver's steps read as variables, and Rumoca's events by number**: the order
    /// at a time is the order of the step covering it, the least step is the restart's,
    /// and `event(N)` counts from 1. A run with no steps says so rather than reading zero.
    #[test]
    fn the_solver_and_the_events_can_be_read() {
        let r = solved();
        let e = |x: &str| evaluate(x, &r).unwrap();
        assert_eq!(e("at(solver.order, 1.5)"), 3.0);
        assert_eq!(
            e("at(solver.order, event(2))"),
            1.0,
            "the restart at the event"
        );
        assert_eq!(e("max(solver.order)"), 4.0);
        assert_eq!(e("min(solver.h, from event(1))"), 0.0001);
        assert_eq!(e("tmin(solver.h)"), 2.5);
        assert_eq!(e("first(solver.order <= 1, after 0.5)"), 2.5);
        assert_eq!(e("event(1) + event_count"), 4.0);
        // Steps are counted by when they begin, and two spans that meet share none.
        let (all, first, rest) = (
            e("count(solver.h)"),
            e("count(solver.h, to 2)"),
            e("count(solver.h, from 2)"),
        );
        assert!(first > 0.0 && rest > 0.0, "{first} and {rest}");
        assert_eq!(first + rest, all);
        for (expression, says) in [
            ("event(3)", "has 2 events"),
            ("event(0)", "counted from 1"),
            ("event(1.5)", "counted from 1"),
        ] {
            let error = evaluate(expression, &r).unwrap_err();
            assert!(error.contains(says), "{expression}: {error}");
        }
        let error = evaluate("max(solver.h)", &run()).unwrap_err();
        assert!(error.contains("no solver steps"), "{error}");
    }

    /// **A link into the compile is checked, and drawn in each form**: on the page, an
    /// anchor carrying the stage and the path; in the window, the `hrw://` link itself.
    /// A link the report cannot place, or written without its words, refuses the prose.
    #[test]
    fn a_link_into_the_compile_is_checked_and_drawn() {
        let places = |url: &str| match url {
            "hrw://stage/Events/node/roots[0]" => Ok(Target::Place(Place {
                stage: "events".to_owned(),
                path: vec!["roots".to_owned(), "0".to_owned()],
            })),
            "hrw://page/x.html#frozen/late" => Ok(Target::Page),
            "hrw://src/crates/x/src/lib.rs#parse" => Ok(Target::Code {
                path: "crates/x/src/lib.rs".to_owned(),
                line: Some(12),
            }),
            _ => Err("no such place".to_owned()),
        };
        let text = "The root [[hrw://stage/Events/node/roots[0] | **h <= 0**]] fired.";
        let html = render(text, None, None, Some(&places)).unwrap();
        assert!(
            html.contains(
                "<a class=\"walk-place\" href=\"#\" data-stage=\"events\" \
                 data-path=\"[&quot;roots&quot;,&quot;0&quot;]\""
            ),
            "{html}"
        );
        assert!(
            html.contains("><strong>h &lt;= 0</strong></a> fired."),
            "{html}"
        );
        let markdown = render_markdown(text, None, None, Some(&places)).unwrap();
        assert_eq!(
            markdown,
            "The root [**h <= 0**](hrw://stage/Events/node/roots[0]) fired."
        );
        // A link into the code: an anchor naming the file under the repository and its
        // line on the page, and the `hrw://src` link itself in the window.
        let page = "See [[hrw://page/x.html#frozen/late | the moment]].";
        assert_eq!(
            render_markdown(page, None, None, Some(&places)).unwrap(),
            "See [the moment](hrw://page/x.html#frozen/late)."
        );
        let html = render(page, None, None, Some(&places)).unwrap();
        assert!(
            html.contains("<a class=\"walk-page\" href=\"#\" data-page=\"x.html#frozen/late\""),
            "{html}"
        );
        let code = "Parsed by [[hrw://src/crates/x/src/lib.rs#parse | `parse`]].";
        let html = render(code, None, None, Some(&places)).unwrap();
        assert!(
            html.contains(
                "<a class=\"walk-code\" href=\"#\" data-file=\"crates/x/src/lib.rs\" \
                 data-line=\"12\""
            ),
            "{html}"
        );
        let markdown = render_markdown(code, None, None, Some(&places)).unwrap();
        assert_eq!(
            markdown,
            "Parsed by [`parse`](hrw://src/crates/x/src/lib.rs#parse)."
        );
        let all = render(
            "[[hrw://stage/Dae/node/x | x]] [[hrw://stage/Events]] [[hrw://x | y",
            None,
            None,
            Some(&places),
        )
        .unwrap_err()
        .join("\n");
        assert!(
            all.contains("`[[hrw://stage/Dae/node/x | …]]`: no such place"),
            "{all}"
        );
        assert!(all.contains("the words to click"), "{all}");
        assert!(all.contains("never closed"), "{all}");
    }
}
