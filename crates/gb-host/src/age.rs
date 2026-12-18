const SECS_PER_MINUTE: u64 = 60;
const SECS_PER_HOUR: u64 = 60 * SECS_PER_MINUTE;
const SECS_PER_DAY: u64 = 24 * SECS_PER_HOUR;
const JUST_NOW: &str = "just now";

pub fn age_text(saved_at: u64, now: u64) -> String {
    let elapsed = now.saturating_sub(saved_at);
    if elapsed < SECS_PER_MINUTE {
        JUST_NOW.to_owned()
    } else if elapsed < SECS_PER_HOUR {
        format!("{} min ago", elapsed / SECS_PER_MINUTE)
    } else if elapsed < SECS_PER_DAY {
        format!("{} h ago", elapsed / SECS_PER_HOUR)
    } else {
        let days = elapsed / SECS_PER_DAY;
        let unit = if days == 1 { "day" } else { "days" };
        format!("{days} {unit} ago")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVED_AT: u64 = 1_700_000_000;

    #[test]
    fn age_is_shown_in_the_largest_whole_unit() {
        assert_eq!(age_text(SAVED_AT, SAVED_AT + 59), "just now");
        assert_eq!(age_text(SAVED_AT, SAVED_AT + 180), "3 min ago");
        assert_eq!(age_text(SAVED_AT, SAVED_AT + 2 * SECS_PER_HOUR), "2 h ago");
        assert_eq!(age_text(SAVED_AT, SAVED_AT + SECS_PER_DAY), "1 day ago");
        assert_eq!(
            age_text(SAVED_AT, SAVED_AT + 2 * SECS_PER_DAY),
            "2 days ago"
        );
        assert_eq!(age_text(SAVED_AT, SAVED_AT - 500), "just now");
    }
}
