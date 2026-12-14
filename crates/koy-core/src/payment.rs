//! Payment state machine. A payment only becomes `Paid` from a settlement that the
//! provider reported (signed webhook or authenticated lookup), never from a client.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaymentStatus {
    Created,
    Pending,
    Paid,
    Expired,
    Failed,
    ReconciliationRequired,
}

impl PaymentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "CREATED",
            Self::Pending => "PENDING",
            Self::Paid => "PAID",
            Self::Expired => "EXPIRED",
            Self::Failed => "FAILED",
            Self::ReconciliationRequired => "RECONCILIATION_REQUIRED",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Created, Self::Pending, Self::Paid, Self::Expired, Self::Failed, Self::ReconciliationRequired]
            .into_iter()
            .find(|v| v.as_str() == s)
    }
}

#[derive(Debug, Clone)]
pub struct Expected<'a> {
    pub status: PaymentStatus,
    pub amount_centavos: i64,
    /// `None` = the charge used the account linked to the API key.
    pub recipient: Option<&'a str>,
    pub expires_at: i64,
}

#[derive(Debug, Clone)]
pub struct Settlement<'a> {
    pub amount_centavos: i64,
    pub currency: &'a str,
    /// Outer `None`: this source does not report the recipient.
    pub recipient: Option<Option<&'a str>>,
    pub paid_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Accept { late: bool },
    /// Real money arrived but does not match; a human must look at it.
    Mismatch(&'static str),
    /// The charge was already settled by a different transaction (a CoDi QR can be
    /// paid several times until it expires).
    ExtraPayment,
}

/// Judges a settlement whose transaction id has not been seen before.
pub fn judge(expected: &Expected, got: &Settlement) -> Verdict {
    if expected.status == PaymentStatus::Paid {
        return Verdict::ExtraPayment;
    }
    if got.currency != "MXN" {
        return Verdict::Mismatch("currency");
    }
    if got.amount_centavos != expected.amount_centavos {
        return Verdict::Mismatch("amount");
    }
    if got.recipient.is_some_and(|r| r != expected.recipient) {
        return Verdict::Mismatch("recipient");
    }
    Verdict::Accept { late: got.paid_at > expected.expires_at }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expected(status: PaymentStatus) -> Expected<'static> {
        Expected { status, amount_centavos: 100, recipient: Some("acct"), expires_at: 1000 }
    }
    fn paid() -> Settlement<'static> {
        Settlement { amount_centavos: 100, currency: "MXN", recipient: Some(Some("acct")), paid_at: 900 }
    }

    #[test]
    fn exact_match_is_accepted() {
        assert_eq!(judge(&expected(PaymentStatus::Pending), &paid()), Verdict::Accept { late: false });
    }
    #[test]
    fn late_settlement_still_counts_because_money_moved() {
        let s = Settlement { paid_at: 1001, ..paid() };
        assert_eq!(judge(&expected(PaymentStatus::Expired), &s), Verdict::Accept { late: true });
    }
    #[test]
    fn any_mismatch_needs_a_human() {
        let e = expected(PaymentStatus::Pending);
        assert_eq!(judge(&e, &Settlement { amount_centavos: 99, ..paid() }), Verdict::Mismatch("amount"));
        assert_eq!(judge(&e, &Settlement { amount_centavos: 101, ..paid() }), Verdict::Mismatch("amount"));
        assert_eq!(judge(&e, &Settlement { currency: "USD", ..paid() }), Verdict::Mismatch("currency"));
        assert_eq!(judge(&e, &Settlement { recipient: Some(Some("other")), ..paid() }), Verdict::Mismatch("recipient"));
        assert_eq!(judge(&e, &Settlement { recipient: Some(None), ..paid() }), Verdict::Mismatch("recipient"));
    }
    #[test]
    fn second_payment_never_completes_twice() {
        assert_eq!(judge(&expected(PaymentStatus::Paid), &paid()), Verdict::ExtraPayment);
    }
}
