impl Deprecation {
    pub(crate) fn markdown(&self) -> String {
        match self.guidance.as_deref() {
            Some(guidance) => format!("**Deprecated.** {guidance}"),
            None => "**Deprecated.**".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deprecation {
    pub guidance: Option<String>,
}
