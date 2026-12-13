const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

pub fn position_between(before: Option<&str>, after: Option<&str>) -> String {
    let after = after.filter(|value| !value.is_empty()).map(str::as_bytes);
    midpoint(before.unwrap_or_default().as_bytes(), after)
}

fn midpoint(before: &[u8], after: Option<&[u8]>) -> String {
    if let Some(after) = after {
        let shared = after
            .iter()
            .enumerate()
            .take_while(|(index, digit)| before.get(*index).copied().unwrap_or(b'0') == **digit)
            .count();
        if shared > 0 {
            let prefix = String::from_utf8_lossy(&after[..shared]);
            let rest = (shared < after.len()).then(|| &after[shared..]);
            return format!(
                "{prefix}{}",
                midpoint(before.get(shared..).unwrap_or_default(), rest)
            );
        }
    }
    let low = before.first().map_or(0, |digit| index_of(*digit));
    let high = after
        .and_then(|after| after.first())
        .map_or(DIGITS.len(), |digit| index_of(*digit));
    if high - low > 1 {
        return char::from(DIGITS[(low + high).div_ceil(2)]).to_string();
    }
    if let Some(after) = after.filter(|after| after.len() > 1) {
        return char::from(after[0]).to_string();
    }
    format!(
        "{}{}",
        char::from(DIGITS[low]),
        midpoint(before.get(1..).unwrap_or_default(), None)
    )
}

fn index_of(digit: u8) -> usize {
    DIGITS
        .iter()
        .position(|candidate| *candidate == digit)
        .unwrap_or(0)
}
