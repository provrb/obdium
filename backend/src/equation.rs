//! The equations of readings the user adds themselves, such as `(256A+B)/4`.

use evalexpr::{eval_number_with_context, ContextWithMutableVariables, DefaultNumericTypes, HashMapContext, Value};

/// Services that only read. Anything else can change something in the car:
/// 04 clears codes, 08 moves parts, 2E writes settings.
const READING_SERVICES: [&str; 8] = ["01", "02", "05", "06", "09", "1A", "21", "22"];

/// Whether a command the user typed for a repeated reading only reads.
pub fn only_reads(command: &str) -> bool {
    command.len() >= 4
        && command.bytes().all(|b| b.is_ascii_hexdigit())
        && READING_SERVICES.contains(&command[..2].to_uppercase().as_str())
}

/// Spells an equation out for evalexpr, which divides whole numbers as whole
/// numbers (`100/255` is 0) and needs every `*` written.
fn spelled_out(equation: &str) -> String {
    let chars: Vec<char> = equation.to_uppercase().chars().filter(|c| !c.is_whitespace()).collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts_value = c.is_ascii_alphanumeric() || c == '.' || c == '(';
        if starts_value && i > 0 && (chars[i - 1].is_ascii_alphanumeric() || matches!(chars[i - 1], '.' | ')')) {
            out.push('*');
        }
        if c.is_ascii_digit() || c == '.' {
            let from = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let number: String = chars[from..i].iter().collect();
            if number.starts_with('.') {
                out.push('0');
            }
            out.push_str(&number);
            if !number.contains('.') {
                out.push_str(".0");
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The equation's value for these data bytes: A is the first. None if it uses
/// a byte the car didn't send, divides by zero or isn't an equation.
pub fn evaluate(equation: &str, data: &[u8]) -> Option<f64> {
    let mut context: HashMapContext<DefaultNumericTypes> = HashMapContext::new();
    for (byte, name) in data.iter().zip('A'..='Z') {
        context.set_value(name.into(), Value::from_float(f64::from(*byte))).ok()?;
    }
    eval_number_with_context(&spelled_out(equation), &context)
        .ok()
        .filter(|value| value.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(equation: &str, data: &[u8]) -> Option<f64> {
        evaluate(equation, data).map(|v| (v * 1000.0).round() / 1000.0)
    }

    #[test]
    fn divides_whole_numbers_properly() {
        assert_eq!(value("100/255*A", &[255]), Some(100.0));
        assert_eq!(value("(9/5)*(A-40)+32", &[140]), Some(212.0));
        assert_eq!(value("A*1/2", &[5]), Some(2.5));
    }

    #[test]
    fn reads_equations_the_way_they_are_written_down() {
        assert_eq!(value("0.079(256A + B)", &[1, 0]), Some(20.224));
        assert_eq!(value("2/65536(256A+B)", &[128, 0]), Some(1.0));
        assert_eq!(value("(a-40)(b)", &[42, 3]), Some(6.0));
        assert_eq!(value("A(2^8) + B", &[1, 1]), Some(257.0));
        assert_eq!(value(".5A", &[4]), Some(2.0));
        assert_eq!(value("-A+10", &[4]), Some(6.0));
    }

    #[test]
    fn never_makes_a_value_up() {
        assert_eq!(value("256A+B", &[1]), None);
        assert_eq!(value("A/B", &[1, 0]), None);
        assert_eq!(value("(A+1", &[1]), None);
        assert_eq!(value("A+", &[1]), None);
        assert_eq!(value("", &[1]), None);
        assert_eq!(value("1.2.3A", &[1]), None);
    }

    #[test]
    fn every_formula_in_the_pid_list_can_be_pasted_in() {
        let data = [1; 26];
        for pid in crate::dicts::PID_INFOS {
            let plain = pid.formula.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase() || "+-*/^(). ".contains(c));
            if !pid.formula.is_empty() && plain && pid.formula.contains(['A', 'B']) {
                assert!(evaluate(pid.formula, &data).is_some(), "{} {}", pid.pid, pid.formula);
            }
        }
    }

    #[test]
    fn repeated_readings_only_read() {
        for command in ["010C", "221154", "2101", "020C00", "09 02".replace(' ', "").as_str()] {
            assert!(only_reads(command), "{command}");
        }
        for command in ["04", "0400", "1101", "14FF00", "2E1234", "3101", "0801", "ATZ1", "01", "\u{e9}10C"] {
            assert!(!only_reads(command), "{command}");
        }
    }
}
