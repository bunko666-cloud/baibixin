//! 白鼻心 (baibixin) 0.1.0 — Taiwan-native data masking, deterministic de-identification
//! (pseudonymization), generalization and rule-as-data JSONB redaction.
//! All public functions are IMMUTABLE + PARALLEL SAFE pure functions.

use pgrx::prelude::*;

mod crypto;
mod mask;

::pgrx::pg_module_magic!(name, version);

fn fail(msg: String) -> ! {
    ereport!(
        ERROR,
        PgSqlErrorCode::ERRCODE_INVALID_PARAMETER_VALUE,
        format!("baibixin: {msg}")
    );
}

fn ok<T>(r: Result<T, mask::ParamError>) -> T {
    match r {
        Ok(v) => v,
        Err(mask::ParamError(m)) => fail(m),
    }
}

// ---------------- Layer 1
#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_tw_id(val: &str) -> String {
    mask::mask_tw_id(val)
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_tw_name(val: &str) -> String {
    mask::mask_tw_name(val)
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_tw_phone(val: &str) -> String {
    mask::mask_tw_phone(val)
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_tw_address(val: &str, keep_level: default!(&str, "'district'")) -> String {
    ok(mask::mask_tw_address(val, keep_level))
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_email(val: &str) -> String {
    mask::mask_email(val)
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_card(val: &str) -> String {
    mask::mask_card(val)
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_bank_account(val: &str) -> String {
    mask::mask_bank_account(val)
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_tw_plate(val: &str) -> String {
    mask::mask_tw_plate(val)
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_tw_carrier(val: &str) -> String {
    mask::mask_tw_carrier(val)
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_tw_tax_id(val: &str) -> String {
    mask::mask_tw_tax_id(val)
}

// ---------------- Layer 2
#[pg_extern(immutable, parallel_safe)]
fn baibixin_pseudonym(val: &str, secret_key: &str, prefix: default!(&str, "'PSEUDO_'")) -> String {
    ok(mask::pseudonym(val, secret_key, prefix))
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_generalize_date(
    val: pgrx::datetime::Date,
    granularity: default!(&str, "'month'"),
) -> pgrx::datetime::Date {
    use pgrx::datetime::Date;
    if val.is_infinity() || val.is_neg_infinity() {
        ok(mask::generalize_date(2000, 1, granularity));
        return val;
    }
    let (y, m) = ok(mask::generalize_date(val.year(), val.month(), granularity));
    match Date::new(y, m, 1) {
        Ok(d) => d,
        Err(_) => fail(format!("generalized date {y}-{m:02}-01 is out of range")),
    }
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_generalize_num(val: f64, bucket_size: f64) -> String {
    ok(mask::generalize_num(val, bucket_size))
}

#[pg_extern(immutable, parallel_safe)]
fn baibixin_noise_num(val: f64, scale: f64, secret_key: &str, record_id: &str) -> f64 {
    ok(mask::noise_num(val, scale, secret_key, record_id))
}

// ---------------- Layer 3
#[pg_extern(immutable, parallel_safe)]
fn baibixin_mask_jsonb(
    doc: Option<pgrx::JsonB>,
    rules: Option<pgrx::JsonB>,
    secret_key: default!(Option<&str>, "NULL"),
) -> Option<pgrx::JsonB> {
    let doc = doc?;
    let rules = match rules {
        Some(r) => r,
        None => return None,
    };
    let out = ok(mask::mask_jsonb(&doc.0, &rules.0, secret_key));
    Some(pgrx::JsonB(out))
}

#[cfg(feature = "pg_test")]
#[pg_schema]
mod tests {
    use pgrx::prelude::*;

    #[pg_test]
    fn test_hello_baibixin() {}
}

#[cfg(test)]
pub mod pg_test {
    pub fn setup(_options: Vec<&str>) {}

    #[must_use]
    pub fn postgresql_conf_options() -> Vec<&'static str> {
        vec![]
    }
}
