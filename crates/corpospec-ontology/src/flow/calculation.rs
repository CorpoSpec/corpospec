//! Straight-line stack programs. No jumps, recursion, text evaluation or host calls.
use super::{Amount, Fact, FlowError, MAX_AMOUNT};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Calculation {
    pub calc: Vec<Instruction>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(untagged, deny_unknown_fields)]
pub enum Instruction {
    Literal { literal: u64 },
    Fact { fact: Fact },
    Balance { balance: String },
    Apply(Operator),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    Add,
    Sub,
    Mul,
    FloorDiv,
    CeilDiv,
    ExactDiv,
    Min,
    Max,
}

impl Operator {
    fn apply(self, left: u64, right: u64) -> Result<u64, FlowError> {
        use Operator::*;
        let value = match self {
            Add => left.checked_add(right),
            Sub => left.checked_sub(right),
            Mul => left.checked_mul(right),
            FloorDiv => left.checked_div(right),
            CeilDiv if right != 0 => Some(left.div_ceil(right)),
            ExactDiv if right != 0 && left.is_multiple_of(right) => Some(left / right),
            CeilDiv | ExactDiv => None,
            Min => Some(left.min(right)),
            Max => Some(left.max(right)),
        };
        value.filter(|v| *v <= MAX_AMOUNT).ok_or_else(|| {
            FlowError::Invalid(format!(
                "invalid {self:?} operands or result outside the integer range"
            ))
        })
    }
}

enum Token {
    Constant(u64),
    Stock(usize),
    Apply(Operator),
}

pub(crate) struct Expression(Vec<Token>);

impl Expression {
    pub(crate) fn compile(
        source: &Amount,
        indices: Option<&BTreeMap<&str, usize>>,
        resolve: &mut impl FnMut(&Fact) -> Result<u64, FlowError>,
    ) -> Result<Self, FlowError> {
        fn constant(n: u64) -> Result<Token, FlowError> {
            if n > MAX_AMOUNT {
                return Err(FlowError::Overflow("input".into()));
            }
            Ok(Token::Constant(n))
        }
        let mut code = Vec::new();
        match source {
            Amount::Literal(n) => code.push(constant(*n)?),
            Amount::Fact(f) => code.push(constant(resolve(f)?)?),
            Amount::Calculation(program) => {
                if !(1..=64).contains(&program.calc.len()) {
                    return Err(FlowError::Invalid(
                        "expected 1 to 64 calculation instructions".into(),
                    ));
                }
                for instruction in &program.calc {
                    code.push(match instruction {
                        Instruction::Literal { literal } => constant(*literal)?,
                        Instruction::Fact { fact } => constant(resolve(fact)?)?,
                        Instruction::Balance { balance } => {
                            let index =
                                indices
                                    .and_then(|m| m.get(balance.as_str()))
                                    .ok_or_else(|| {
                                        FlowError::Invalid(
                                            "balance requires a declared stock in a rule limit"
                                                .into(),
                                        )
                                    })?;
                            Token::Stock(*index)
                        }
                        Instruction::Apply(op) => Token::Apply(*op),
                    });
                }
            }
        }
        // Validate stack shape even on a branch that will never dispatch.
        let mut depth = 0;
        for token in &code {
            match token {
                Token::Apply(_) if depth < 2 => return Err(invalid_stack()),
                Token::Apply(_) => depth -= 1,
                _ => depth += 1,
            }
        }
        if depth != 1 {
            return Err(invalid_stack());
        }
        Ok(Self(code))
    }

    pub(crate) fn evaluate(&self, balances: &[u64]) -> Result<u64, FlowError> {
        if let [Token::Constant(n)] = self.0.as_slice() {
            return Ok(*n);
        }
        let mut stack = Vec::with_capacity(self.0.len());
        for token in &self.0 {
            match token {
                Token::Constant(n) => stack.push(*n),
                Token::Stock(i) => stack.push(balances[*i]),
                Token::Apply(op) => {
                    let right = stack.pop().ok_or_else(invalid_stack)?;
                    let left = stack.pop().ok_or_else(invalid_stack)?;
                    stack.push(op.apply(left, right)?);
                }
            }
        }
        match stack.as_slice() {
            [value] => Ok(*value),
            _ => Err(invalid_stack()),
        }
    }
}

fn invalid_stack() -> FlowError {
    FlowError::Invalid("check calculation operand count".into())
}
