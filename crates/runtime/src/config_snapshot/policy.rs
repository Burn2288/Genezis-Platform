//! Compatibility wrapper over the one exhaustive S2 field classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldClass {
    Hot,
    Static,
    Fixed,
    Cas,
}
pub fn field_class(field: &str) -> Option<FieldClass> {
    use crate::effective_config::{Field, FieldClass as C};
    Field::from_name(field).map(|field| match field.classification() {
        C::Hot => FieldClass::Hot,
        C::Static => FieldClass::Static,
        C::Fixed => FieldClass::Fixed,
        C::Cas => FieldClass::Cas,
    })
}
