//! Types that several aggregates and views share.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A shop category.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
)]
pub enum Category {
    /// Dog food, toys and beds.
    #[default]
    Dog,
    /// Cat food, toys and litter.
    Cat,
    /// Aquariums and fish food.
    Fish,
    /// Cages, seed and toys.
    Bird,
    /// Rabbits, guinea pigs, hamsters.
    SmallPets,
}

impl Category {
    /// Every category, in shop order.
    pub const ALL: [Category; 5] = [
        Category::Dog,
        Category::Cat,
        Category::Fish,
        Category::Bird,
        Category::SmallPets,
    ];

    /// The URL slug (`small-pets`).
    #[must_use]
    pub fn slug(self) -> &'static str {
        match self {
            Category::Dog => "dog",
            Category::Cat => "cat",
            Category::Fish => "fish",
            Category::Bird => "bird",
            Category::SmallPets => "small-pets",
        }
    }

    /// The label (`Small pets`).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Category::Dog => "Dog",
            Category::Cat => "Cat",
            Category::Fish => "Fish",
            Category::Bird => "Bird",
            Category::SmallPets => "Small pets",
        }
    }

    /// The category for a slug.
    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.slug() == slug)
    }
}

/// One line of a cart or an order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Line {
    /// Product SKU.
    pub sku: String,
    /// Product name when it was reserved.
    pub name: String,
    /// Unit price in cents when it was reserved.
    pub unit_cents: u64,
    /// Quantity.
    pub qty: u32,
}

impl Line {
    /// `unit_cents * qty`.
    #[must_use]
    pub fn total_cents(&self) -> u64 {
        self.unit_cents.saturating_mul(u64::from(self.qty))
    }
}

/// One line per SKU, in first-seen order, with the quantities of repeated SKUs summed. The first
/// line of a SKU keeps its name and price. Processes use it so a product gets one command per order.
#[must_use]
pub fn lines_by_sku(lines: &[Line]) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::with_capacity(lines.len());
    for line in lines {
        match out.iter_mut().find(|l| l.sku == line.sku) {
            Some(kept) => kept.qty = kept.qty.saturating_add(line.qty),
            None => out.push(line.clone()),
        }
    }
    out
}

/// How an order reaches the customer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Delivery {
    /// Free over $49, otherwise $5.99. Three to five days.
    #[default]
    Standard,
    /// $12.00, next day.
    Express,
    /// Free, from the YVR-1 store.
    Pickup,
}

/// Orders at or above this subtotal ship free with standard delivery.
pub const FREE_SHIPPING_CENTS: u64 = 4_900;

impl Delivery {
    /// Shipping for a subtotal.
    #[must_use]
    pub fn shipping_cents(self, subtotal_cents: u64) -> u64 {
        match self {
            Delivery::Standard if subtotal_cents >= FREE_SHIPPING_CENTS => 0,
            Delivery::Standard => 599,
            Delivery::Express => 1_200,
            Delivery::Pickup => 0,
        }
    }

    /// The label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Delivery::Standard => "Standard",
            Delivery::Express => "Express",
            Delivery::Pickup => "Pick up at YVR-1",
        }
    }
}

/// `$1,284.50` from cents.
#[must_use]
pub fn money(cents: u64) -> String {
    let whole = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("${grouped}.{:02}", cents % 100)
}

/// `1284.50` from cents, for a price field. No currency sign and no grouping.
#[must_use]
pub fn dollar_input(cents: u64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// Cents from a dollar amount such as `12.50`, `12.5` or `12`.
///
/// More than two decimal places, a sign, or any other character is not a price.
#[must_use]
pub fn cents_from_dollars(text: &str) -> Option<u64> {
    let text = text.trim();
    if text.is_empty() || text.starts_with(['+', '-']) {
        return None;
    }
    let (whole, frac) = match text.split_once('.') {
        Some((whole, frac)) => (whole, frac),
        None => (text, ""),
    };
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || frac.len() > 2
        || !frac.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let dollars: u64 = whole.parse().ok()?;
    let cents: u64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<u64>().ok()?.checked_mul(10)?,
        2 => frac.parse().ok()?,
        _ => return None,
    };
    dollars.checked_mul(100)?.checked_add(cents)
}

/// One day in milliseconds.
pub const DAY_MS: i64 = 86_400_000;

/// `2026-12-05` for a time in ms since the Unix epoch (UTC).
#[must_use]
pub fn day_of(ms: i64) -> String {
    let days = ms.div_euclid(DAY_MS);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since the epoch for a `YYYY-MM-DD` date, if it is one.
#[must_use]
pub fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some()
        || !(1..=12).contains(&m)
        || !(1..=31).contains(&d)
        || !(2000..=2100).contains(&y)
    {
        return None;
    }
    let days = days_from_civil(y, m, d);
    (civil_from_days(days) == (y, m, d)).then_some(days)
}

// Howard Hinnant's civil calendar algorithms.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// An email address in the one form that the event log and the credential store both use:
/// trimmed and in lower case.
///
/// The only way to get one is [`Email::parse`] (or `FromStr`, `TryFrom`, or deserializing,
/// which call it), so holding an `Email` means the text was checked. Parse where the text
/// arrives, then pass the `Email` on: a raw string cannot reach a lookup or a stored row.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Email(String);

/// The text is not a plausible email address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not an email address")]
pub struct InvalidEmail;

impl Email {
    /// Trims and lower-cases `text`. `Err` unless it is plausible: no whitespace inside, exactly
    /// one `@`, text before it, and a dotted domain after it.
    pub fn parse(text: &str) -> Result<Self, InvalidEmail> {
        let email = text.trim().to_ascii_lowercase();
        if email.chars().any(char::is_whitespace) {
            return Err(InvalidEmail);
        }
        let (user, domain) = email.split_once('@').ok_or(InvalidEmail)?;
        let dotted = domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.');
        if user.is_empty() || domain.contains('@') || !dotted {
            return Err(InvalidEmail);
        }
        Ok(Self(email))
    }

    /// The address as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Email {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for Email {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::str::FromStr for Email {
    type Err = InvalidEmail;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl TryFrom<String> for Email {
    type Error = InvalidEmail;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<Email> for String {
    fn from(email: Email) -> Self {
        email.0
    }
}

impl JsonSchema for Email {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Email".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "string", "format": "email" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_by_sku_sums_repeats_in_first_seen_order() {
        let line = |sku: &str, qty| Line {
            sku: sku.into(),
            name: sku.into(),
            unit_cents: 100,
            qty,
        };
        let grouped = lines_by_sku(&[line("A", 2), line("B", 1), line("A", 3)]);
        assert_eq!(grouped, vec![line("A", 5), line("B", 1)]);
        assert_eq!(lines_by_sku(&[]), Vec::<Line>::new());
    }

    #[test]
    fn days_round_trip() {
        assert_eq!(day_of(0), "1970-01-01");
        assert_eq!(day_of(1_764_892_800_000), "2025-12-05");
        let days = parse_day("2026-12-05").expect("a date");
        assert_eq!(day_of(days * DAY_MS), "2026-12-05");
        assert_eq!(parse_day("2026-02-30"), None);
        assert_eq!(parse_day("soon"), None);
    }

    #[test]
    fn money_groups_thousands() {
        assert_eq!(money(128_450), "$1,284.50");
        assert_eq!(money(5), "$0.05");
        assert_eq!(dollar_input(1_250), "12.50");
        assert_eq!(cents_from_dollars("12.50"), Some(1_250));
        assert_eq!(cents_from_dollars("12.5"), Some(1_250));
        assert_eq!(cents_from_dollars("12"), Some(1_200));
        assert_eq!(cents_from_dollars("0"), Some(0));
        assert_eq!(cents_from_dollars("12.999"), None);
        assert_eq!(cents_from_dollars("-1.00"), None);
        assert_eq!(cents_from_dollars("free"), None);
    }

    #[test]
    fn emails_are_trimmed_and_lower_case() {
        let parse = |text: &str| Email::parse(text).map(String::from);
        assert_eq!(parse("maya@example.com").as_deref(), Ok("maya@example.com"));
        assert_eq!(
            parse("  Maya@Example.COM \n").as_deref(),
            Ok("maya@example.com")
        );
        assert_eq!(
            "Maya@Example.com"
                .parse::<Email>()
                .map(String::from)
                .as_deref(),
            Ok("maya@example.com")
        );
    }

    #[test]
    fn implausible_emails_are_refused() {
        for bad in [
            "",
            "maya@example",
            "maya example.com",
            "maya @example.com",
            "maya@exa\tmple.com",
            "maya.example.com",
            "maya@@example.com",
            "maya@one@example.com",
            "@example.com",
            "maya@.example.com",
            "maya@example.com.",
        ] {
            assert_eq!(Email::parse(bad), Err(InvalidEmail), "{bad:?}");
        }
    }

    #[test]
    fn emails_are_plain_strings_in_json_and_checked_on_the_way_in() {
        let email = Email::parse("Maya@Example.com").expect("an email");
        assert_eq!(
            serde_json::to_value(&email).expect("json"),
            serde_json::json!("maya@example.com")
        );
        let read: Email =
            serde_json::from_value(serde_json::json!(" Maya@Example.com ")).expect("an email");
        assert_eq!(read, email);
        assert!(serde_json::from_value::<Email>(serde_json::json!("maya")).is_err());
        let schema = serde_json::to_value(schemars::schema_for!(Email)).expect("schema");
        assert_eq!(schema["format"], "email");
    }
}
