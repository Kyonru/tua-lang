impl Deprecation {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deprecation {
    pub guidance: Option<String>,
}
