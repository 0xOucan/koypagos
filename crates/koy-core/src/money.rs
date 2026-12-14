//! Money is integer centavos. Pey speaks decimal pesos, so conversion happens on
//! the decimal *text* at the boundary and never goes through a float.

#[derive(Debug, thiserror::Error, PartialEq)]
#[error("not an exact MXN amount: {0}")]
pub struct InvalidAmount(String);

/// `15001` -> `"150.01"`. The result is a valid JSON number.
pub fn centavos_to_pesos(centavos: i64) -> String {
    let sign = if centavos < 0 { "-" } else { "" };
    let abs = centavos.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

/// Parses a non-negative decimal (`150`, `150.5`, `0.01`, `150.000`).
/// Rejects sub-centavo precision, signs and exponents instead of rounding.
pub fn pesos_to_centavos(text: &str) -> Result<i64, InvalidAmount> {
    let err = || InvalidAmount(text.to_owned());
    let (whole, frac) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(frac) {
        return Err(err());
    }
    let (cents, rest) = frac.split_at(frac.len().min(2));
    if rest.bytes().any(|b| b != b'0') {
        return Err(err());
    }
    let cents: i64 = format!("{cents:0<2}").parse().map_err(|_| err())?;
    whole
        .parse::<i64>()
        .ok()
        .and_then(|w| w.checked_mul(100)?.checked_add(cents))
        .ok_or_else(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_every_centavo() {
        for c in 0..200_000 {
            assert_eq!(pesos_to_centavos(&centavos_to_pesos(c)), Ok(c));
        }
    }

    #[test]
    fn accepts_provider_shapes() {
        assert_eq!(pesos_to_centavos("150"), Ok(15_000));
        assert_eq!(pesos_to_centavos("150.5"), Ok(15_050));
        assert_eq!(pesos_to_centavos("0.01"), Ok(1));
        assert_eq!(pesos_to_centavos("1.1000"), Ok(110));
    }

    #[test]
    fn rejects_rather_than_rounds() {
        for bad in ["0.001", "-1", "1e3", "", ".5", "1,000", "NaN", "99999999999999999999"] {
            assert!(pesos_to_centavos(bad).is_err(), "{bad}");
        }
    }
}
