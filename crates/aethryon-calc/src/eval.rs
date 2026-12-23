//! Arithmetic with precedence, parentheses and percent.
//! `200 + 10%` is 220, as on a desk calculator; elsewhere `x%` is `x / 100`.

const DEPTH: u32 = 64;

struct Parser<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    depth: u32,
}

type Value = Result<(f64, bool), &'static str>;

impl Parser<'_> {
    fn peek(&mut self) -> Option<char> {
        while self.chars.next_if(|c| c.is_whitespace()).is_some() {}
        self.chars.peek().copied()
    }

    fn take(&mut self, options: &[char]) -> Option<char> {
        let c = self.peek().filter(|c| options.contains(c))?;
        self.chars.next();
        Some(c)
    }

    fn expression(&mut self) -> Result<f64, &'static str> {
        let (first, percent) = self.term()?;
        let mut total = if percent { first / 100.0 } else { first };
        while let Some(op) = self.take(&['+', '-']) {
            let (mut v, percent) = self.term()?;
            if percent {
                v = total * v / 100.0;
            }
            total += if op == '+' { v } else { -v };
        }
        Ok(total)
    }

    fn term(&mut self) -> Value {
        let (mut value, mut percent) = self.factor()?;
        while let Some(op) = self.take(&['*', '×', '/', '÷']) {
            if percent {
                value /= 100.0;
                percent = false;
            }
            let (mut v, p) = self.factor()?;
            if p {
                v /= 100.0;
            }
            if matches!(op, '*' | '×') {
                value *= v;
            } else if v == 0.0 {
                return Err("cannot divide by zero");
            } else {
                value /= v;
            }
        }
        Ok((value, percent))
    }

    fn factor(&mut self) -> Value {
        self.depth += 1;
        if self.depth > DEPTH {
            return Err("too deeply nested");
        }
        let result = if self.take(&['-']).is_some() {
            self.factor().map(|(v, p)| (-v, p))
        } else if self.take(&['(']).is_some() {
            let v = self.expression()?;
            self.take(&[')']).ok_or("missing )")?;
            Ok((v, self.take(&['%']).is_some()))
        } else {
            self.peek();
            let mut digits = String::new();
            while let Some(c) = self.chars.next_if(|c| c.is_ascii_digit() || *c == '.') {
                digits.push(c);
            }
            let v: f64 = digits.parse().map_err(|_| "expected a number")?;
            Ok((v, self.take(&['%']).is_some()))
        };
        self.depth -= 1;
        result
    }
}

pub fn evaluate(text: &str) -> Result<f64, &'static str> {
    let mut p = Parser {
        chars: text.chars().peekable(),
        depth: 0,
    };
    let value = p.expression()?;
    if p.peek().is_some() {
        return Err("unexpected character");
    }
    if value.is_finite() {
        Ok(value)
    } else {
        Err("result is too large")
    }
}

/// Up to 12 significant digits, hiding binary rounding noise.
pub fn show(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let magnitude = value.abs().log10().floor() as i32;
    if !(-9..15).contains(&magnitude) {
        return format!("{value:e}");
    }
    let decimals = (11 - magnitude).max(0) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precedence_percent_and_errors() {
        for (input, want) in [
            ("2+3*4", "14"),
            ("(2+3)*4", "20"),
            ("0.1+0.2", "0.3"),
            ("-3+10", "7"),
            ("200+10%", "220"),
            ("200-10%", "180"),
            ("200*10%", "20"),
            ("50%", "0.5"),
            ("10 ÷ 4 × 2", "5"),
            ("1/3", "0.333333333333"),
        ] {
            assert_eq!(evaluate(input).map(show), Ok(want.to_string()), "{input}");
        }
        for bad in ["", "1/0", "2+", "(1", "1..2", "abc", "1 2"] {
            assert!(evaluate(bad).is_err(), "{bad:?}");
        }
        assert!(evaluate(&"(".repeat(10_000)).is_err());
    }
}
