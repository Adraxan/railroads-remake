//! Condition / array-size expressions used in nif.xml (`cond`, `vercond`, `arr1`, `arg`).

use anyhow::{Result, bail};

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(i64),
    Ident(String),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Mul,
    Div,
    Add,
    Sub,
    Shl,
    Shr,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
    BitAnd,
    BitOr,
    And,
    Or,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(i64),
    Ident(String),
    Op(&'static str),
    LParen,
    RParen,
}

/// Dotted version literal `a.b.c.d` -> 0xAABBCCDD.
pub fn version_number(s: &str) -> Option<u32> {
    let parts: Vec<u32> = s.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let mut v = 0u32;
    for i in 0..4 {
        v = (v << 8) | parts.get(i).copied().unwrap_or(0);
    }
    Some(v)
}

const OPS: [&str; 18] = ["&&", "||", "==", "!=", "<=", ">=", "<<", ">>", "<", ">", "&", "|", "!", "+", "-", "*", "/", "%"];

fn lex(s: &str) -> Result<Vec<Tok>> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '(' {
            out.push(Tok::LParen);
            i += 1;
            continue;
        }
        if c == ')' {
            out.push(Tok::RParen);
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.') {
                i += 1;
            }
            let t = &s[start..i];
            let n = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                i64::from_str_radix(h, 16)?
            } else if t.contains('.') {
                match version_number(t) {
                    Some(v) => v as i64,
                    None => bail!("bad number {t:?} in {s:?}"),
                }
            } else {
                t.parse()?
            };
            out.push(Tok::Num(n));
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            // identifiers may contain spaces ("Has Normals", "User Version 2")
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b' ' || b[i] == b'?' || b[i] == b'\'') {
                i += 1;
            }
            out.push(Tok::Ident(s[start..i].trim().to_string()));
            continue;
        }
        match OPS.iter().find(|op| s[i..].starts_with(*op)) {
            Some(op) => {
                out.push(Tok::Op(op));
                i += op.len();
            }
            None => bail!("unexpected {c:?} in {s:?}"),
        }
    }
    Ok(out)
}

fn binop(t: &str) -> Option<(Op, u8)> {
    Some(match t {
        "*" => (Op::Mul, 10),
        "/" => (Op::Div, 10),
        "+" => (Op::Add, 9),
        "-" => (Op::Sub, 9),
        "<<" => (Op::Shl, 8),
        ">>" => (Op::Shr, 8),
        "<" => (Op::Lt, 7),
        ">" => (Op::Gt, 7),
        "<=" => (Op::Le, 7),
        ">=" => (Op::Ge, 7),
        "==" => (Op::Eq, 6),
        "!=" => (Op::Ne, 6),
        "&" => (Op::BitAnd, 5),
        "|" => (Op::BitOr, 4),
        "&&" => (Op::And, 3),
        "||" => (Op::Or, 2),
        _ => return None,
    })
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn primary(&mut self) -> Result<Expr> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        Ok(match t {
            Some(Tok::Num(n)) => Expr::Num(n),
            Some(Tok::Ident(s)) => Expr::Ident(s),
            Some(Tok::Op("!")) => Expr::Not(Box::new(self.primary()?)),
            Some(Tok::Op("-")) => Expr::Neg(Box::new(self.primary()?)),
            Some(Tok::LParen) => {
                let e = self.expr(0)?;
                if self.peek() != Some(&Tok::RParen) {
                    bail!("missing )");
                }
                self.pos += 1;
                e
            }
            t => bail!("unexpected token {t:?}"),
        })
    }
    fn expr(&mut self, min: u8) -> Result<Expr> {
        let mut lhs = self.primary()?;
        while let Some(Tok::Op(o)) = self.peek() {
            let Some((op, prec)) = binop(o) else { break };
            if prec < min {
                break;
            }
            self.pos += 1;
            let rhs = self.expr(prec + 1)?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }
}

pub fn parse(s: &str) -> Result<Expr> {
    let mut p = Parser { toks: lex(s)?, pos: 0 };
    let e = p.expr(0)?;
    if p.pos != p.toks.len() {
        bail!("trailing tokens in {s:?}");
    }
    Ok(e)
}

impl Expr {
    pub fn eval(&self, look: &mut dyn FnMut(&str) -> Result<i64>) -> Result<i64> {
        Ok(match self {
            Expr::Num(n) => *n,
            Expr::Ident(s) => look(s)?,
            Expr::Not(e) => (e.eval(look)? == 0) as i64,
            Expr::Neg(e) => -e.eval(look)?,
            Expr::Bin(op, a, b) => {
                let x = a.eval(look)?;
                // short-circuit so type tests on absent fields are not evaluated
                match op {
                    Op::And if x == 0 => return Ok(0),
                    Op::Or if x != 0 => return Ok(1),
                    _ => {}
                }
                let y = b.eval(look)?;
                match op {
                    Op::Mul => x * y,
                    Op::Div => {
                        if y == 0 {
                            bail!("division by zero")
                        }
                        x / y
                    }
                    Op::Add => x + y,
                    Op::Sub => x - y,
                    Op::Shl => x << y,
                    Op::Shr => x >> y,
                    Op::Lt => (x < y) as i64,
                    Op::Gt => (x > y) as i64,
                    Op::Le => (x <= y) as i64,
                    Op::Ge => (x >= y) as i64,
                    Op::Eq => (x == y) as i64,
                    Op::Ne => (x != y) as i64,
                    Op::BitAnd => x & y,
                    Op::BitOr => x | y,
                    Op::And => (y != 0) as i64,
                    Op::Or => (y != 0) as i64,
                }
            }
        })
    }

    /// Plain identifier, if the expression is just a name.
    pub fn ident(&self) -> Option<&str> {
        match self {
            Expr::Ident(s) => Some(s),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_schema_expressions() {
        let mut look = |s: &str| -> Result<i64> {
            Ok(match s {
                "Has Normals" => 1,
                "Extra Vectors Flags" => 16,
                "Version" => 0x14000004,
                "Num UV Sets" => 65,
                _ => bail!("unknown {s}"),
            })
        };
        let e = parse("(Has Normals) && (Extra Vectors Flags & 16)").unwrap();
        assert_eq!(e.eval(&mut look).unwrap(), 1);
        assert_eq!(parse("Version >= 10.0.1.0").unwrap().eval(&mut look).unwrap(), 1);
        assert_eq!(parse("(Num UV Sets & 63)").unwrap().eval(&mut look).unwrap(), 1);
        assert_eq!(version_number("20.0.0.4"), Some(0x14000004));
    }
}
