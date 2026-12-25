//! The conditions of `conditions.toml` and the rules that name them.

use super::template::{Source, substitute_raw};

/// What a comparison does with its two sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Equals,
    Contains,
    StartsWith,
    EndsWith,
    Greater,
    Less,
}

/// One side of a comparison.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    pub text: String,
    /// Whether placeholders in it are replaced.
    pub parse: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    Permission(Side),
    Compare {
        op: Op,
        input: Side,
        value: Side,
        ignore_case: bool,
        or_equal: bool,
    },
}

impl Condition {
    pub fn holds(&self, source: &mut dyn Source) -> bool {
        match self {
            Condition::Permission(node) => {
                let node = node.read(source);
                source.permitted(&node)
            }
            Condition::Compare {
                op,
                input,
                value,
                ignore_case,
                or_equal,
            } => {
                let mut input = input.read(source);
                let mut value = value.read(source);
                if *ignore_case {
                    input = input.to_lowercase();
                    value = value.to_lowercase();
                }
                compare(*op, &input, &value, *or_equal)
            }
        }
    }
}

impl Side {
    fn read(&self, source: &mut dyn Source) -> String {
        if self.parse {
            substitute_raw(&self.text, source)
        } else {
            self.text.clone()
        }
    }
}

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

fn compare(op: Op, input: &str, value: &str, or_equal: bool) -> bool {
    let numbers = || number(input).zip(number(value));
    match op {
        Op::Equals => input == value,
        Op::Contains => input.contains(value),
        Op::StartsWith => input.starts_with(value),
        Op::EndsWith => input.ends_with(value),
        Op::Greater => numbers().is_some_and(|(a, b)| a > b || (or_equal && a >= b)),
        Op::Less => numbers().is_some_and(|(a, b)| a < b || (or_equal && a <= b)),
    }
}

/// A condition an element asks for, possibly the other way round (`!name`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    /// `None` for a name no condition has: it never holds, so a typo hides instead of
    /// showing to everyone.
    pub condition: Option<usize>,
    pub negated: bool,
}

/// All of them have to hold; none at all always holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules(pub Vec<Rule>);

impl Rules {
    pub fn hold(&self, conditions: &[Condition], source: &mut dyn Source) -> bool {
        self.0.iter().all(|rule| {
            rule.condition
                .and_then(|i| conditions.get(i))
                .is_some_and(|c| c.holds(source) != rule.negated)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::template::tests::Fixed;

    fn side(text: &str) -> Side {
        Side {
            text: text.into(),
            parse: true,
        }
    }

    fn check(op: Op, input: &str, value: &str, ignore_case: bool, or_equal: bool) -> bool {
        let condition = Condition::Compare {
            op,
            input: side(input),
            value: side(value),
            ignore_case,
            or_equal,
        };
        condition.holds(&mut Fixed::new(&[("player_health", "6")]))
    }

    #[test]
    fn compares_texts_and_numbers() {
        assert!(check(Op::Less, "%player_health%", "10", false, false));
        assert!(!check(Op::Greater, "%player_health%", "10", false, false));
        assert!(!check(Op::Greater, "6", "6", false, false));
        assert!(check(Op::Greater, "6", "6", false, true));
        assert!(!check(Op::Less, "many", "6", false, true));
        assert!(check(Op::Equals, "Creative", "creative", true, false));
        assert!(!check(Op::Equals, "Creative", "creative", false, false));
        assert!(check(Op::Contains, "the_nether", "nether", false, false));
        assert!(check(
            Op::StartsWith,
            "survival_one",
            "survival_",
            false,
            false
        ));
        assert!(check(Op::EndsWith, "survival_one", "_one", false, false));
    }

    #[test]
    fn a_rule_can_be_negated_and_an_unknown_one_never_holds() {
        let conditions = [Condition::Permission(side("staff"))];
        let rules = |condition, negated| Rules(vec![Rule { condition, negated }]);
        let mut source = Fixed::new(&[]);
        source.permissions = vec!["staff".into()];
        assert!(rules(Some(0), false).hold(&conditions, &mut source));
        assert!(!rules(Some(0), true).hold(&conditions, &mut source));
        assert!(!rules(None, false).hold(&conditions, &mut source));
        assert!(!rules(None, true).hold(&conditions, &mut source));
        assert!(Rules::default().hold(&conditions, &mut source));
    }
}
