pub struct Answer {
    text: String,
    is_error: bool,
}

impl Answer {
    pub fn new(text: String, is_error: bool) -> Self {
        Self { text, is_error }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[track_caller]
    pub fn assert_ok(&self) -> &Self {
        assert!(
            !self.is_error,
            "the Tool answered with an error: {}",
            self.text
        );
        self
    }

    #[track_caller]
    pub fn assert_error(&self) -> &Self {
        assert!(
            self.is_error,
            "the Tool answered with no error: {}",
            self.text
        );
        self
    }

    #[track_caller]
    pub fn assert_text(&self, expected: impl AsRef<str>) -> &Self {
        assert_eq!(self.text, expected.as_ref());
        self
    }

    #[track_caller]
    pub fn assert_text_contains(&self, part: impl AsRef<str>) -> &Self {
        let part = part.as_ref();
        assert!(
            self.text.contains(part),
            "the answer does not contain {part:?}:\n{}",
            self.text
        );
        self
    }

    #[track_caller]
    pub fn assert_text_missing(&self, part: impl AsRef<str>) -> &Self {
        let part = part.as_ref();
        assert!(
            !self.text.contains(part),
            "the answer contains {part:?}:\n{}",
            self.text
        );
        self
    }

    #[track_caller]
    pub fn assert_text_starts_with(&self, part: impl AsRef<str>) -> &Self {
        let part = part.as_ref();
        assert!(
            self.text.starts_with(part),
            "the answer does not start with {part:?}:\n{}",
            self.text
        );
        self
    }

    #[track_caller]
    pub fn assert_text_ends_with(&self, part: impl AsRef<str>) -> &Self {
        let part = part.as_ref();
        assert!(
            self.text.ends_with(part),
            "the answer does not end with {part:?}:\n{}",
            self.text
        );
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(text: &str) -> Answer {
        Answer::new(text.to_owned(), false)
    }

    #[test]
    fn passes_every_check_that_matches_the_answer() {
        ok("Hello Taylor")
            .assert_ok()
            .assert_text("Hello Taylor")
            .assert_text_contains("lo Ta")
            .assert_text_missing("Bye")
            .assert_text_starts_with("Hello")
            .assert_text_ends_with("Taylor");
        Answer::new("No such page.".to_owned(), true).assert_error();
    }

    #[test]
    #[should_panic(expected = "the Tool answered with an error: No such page.")]
    fn fails_assert_ok_on_an_error_answer() {
        Answer::new("No such page.".to_owned(), true).assert_ok();
    }

    #[test]
    #[should_panic(expected = "the Tool answered with no error: Hello")]
    fn fails_assert_error_on_a_normal_answer() {
        ok("Hello").assert_error();
    }

    #[test]
    #[should_panic(expected = "Hello")]
    fn fails_assert_text_on_another_text() {
        ok("Hello").assert_text("Bye");
    }

    #[test]
    #[should_panic(expected = "the answer does not contain \"Bye\"")]
    fn fails_assert_text_contains_when_the_part_is_missing() {
        ok("Hello").assert_text_contains("Bye");
    }

    #[test]
    #[should_panic(expected = "the answer contains \"ell\"")]
    fn fails_assert_text_missing_when_the_part_is_there() {
        ok("Hello").assert_text_missing("ell");
    }

    #[test]
    #[should_panic(expected = "the answer does not start with \"ello\"")]
    fn fails_assert_text_starts_with_on_another_start() {
        ok("Hello").assert_text_starts_with("ello");
    }

    #[test]
    #[should_panic(expected = "the answer does not end with \"Hell\"")]
    fn fails_assert_text_ends_with_on_another_end() {
        ok("Hello").assert_text_ends_with("Hell");
    }
}
