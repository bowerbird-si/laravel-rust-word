use crate::docx::{MAX, invalid, literal};
use std::io;
/// An ordered Formula atom, e.g. `Atom::Identifier("x".into())`.
#[derive(Clone, Debug)]
pub enum Atom {
    /// Variable name.
    Identifier(String),
    /// Literal operator.
    Operator(String),
    /// Number in display form.
    Number(String),
    /// Numerator and denominator.
    Fraction(String, String),
    /// Base and exponent. The Word writer rejects this expression.
    Power(String, String),
}
fn run(x: &mut String, text: &str) -> io::Result<()> {
    x.push_str("<m:r><m:t>");
    literal(x, text)?;
    x.push_str("</m:t></m:r>");
    Ok(())
}
pub(crate) fn write(x: &mut String, atoms: &[Atom]) -> io::Result<()> {
    if atoms.is_empty() {
        return Ok(());
    }
    x.push_str(
        r#"<m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath>"#,
    );
    for a in atoms {
        match a {
            Atom::Identifier(s) | Atom::Operator(s) | Atom::Number(s) => run(x, s)?,
            Atom::Fraction(n, d) => {
                x.push_str("<m:f><m:num>");
                run(x, n)?;
                x.push_str("</m:num><m:den>");
                run(x, d)?;
                x.push_str("</m:den></m:f>")
            }
            Atom::Power(..) => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "Word superscript expression",
                ));
            }
        }
        if x.len() > MAX {
            return Err(invalid("formula limit"));
        }
    }
    x.push_str("</m:oMath></m:oMathPara>");
    Ok(())
}
