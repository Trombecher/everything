use everything::knowledge::{InvalidKnowledgeError, InvalidObjectError, InvalidPropertyError};
use everything::model::Object;
use serde::{Deserialize, Serialize};

use super::{JsonAtom, JsonObject};

/// The JSON response of a knowledge validation.
///
/// The statement count is the number of statements in the validated knowledge,
/// independent of whether the validation succeeded. An invalid knowledge also
/// carries the complete diagnostic tree of the first problem that was found.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JsonValidationResponse {
    Valid {
        statement_count: u64,
    },
    Invalid {
        statement_count: u64,
        error: JsonInvalidKnowledgeError,
    },
}

/// One line of the streamed knowledge validation response.
///
/// A validation streams zero or more progress events and terminates with the
/// `finished` event, which carries the same response as the non-streamed
/// validation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JsonValidationEvent {
    Progress { validated: u64, total: u64 },
    Finished { result: JsonValidationResponse },
}

/// The JSON representation of an [`InvalidKnowledgeError`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JsonInvalidKnowledgeError {
    BaseAtomNotPropertyConstructor {
        atom: JsonAtom,
    },
    BaseConstraintNotPinned {
        atom: JsonAtom,
    },
    InvalidStatement {
        atom: JsonAtom,
        property: JsonObject,
        cause: Box<JsonInvalidPropertyError>,
    },
}

/// The JSON representation of an [`InvalidObjectError`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JsonInvalidObjectError {
    NotAPropertyConstructor {
        constructor: JsonObject,
    },
    InvalidConstructor {
        construction: JsonObject,
        cause: Box<Self>,
    },
    InvalidValue {
        construction: JsonObject,
        cause: Box<Self>,
    },
    InvalidCompositeProperty {
        composite: JsonObject,
        property: JsonObject,
        cause: Box<JsonInvalidPropertyError>,
    },
}

/// The JSON representation of an [`InvalidPropertyError`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JsonInvalidPropertyError {
    InvalidObject {
        property: JsonObject,
        cause: Box<JsonInvalidObjectError>,
    },
    DoesNotBelong {
        object: JsonObject,
        property: JsonObject,
    },
    MissingNonConstructedPropertyConstraint {
        property: JsonObject,
    },
    RejectedByConstraint {
        object: JsonObject,
        property: JsonObject,
        constraint: JsonObject,
    },
}

impl From<InvalidKnowledgeError> for JsonInvalidKnowledgeError {
    fn from(value: InvalidKnowledgeError) -> Self {
        match value {
            InvalidKnowledgeError::BaseAtomNotPropertyConstructor { atom } => {
                Self::BaseAtomNotPropertyConstructor {
                    atom: JsonAtom(atom.0),
                }
            }
            InvalidKnowledgeError::BaseConstraintNotPinned { atom } => {
                Self::BaseConstraintNotPinned {
                    atom: JsonAtom(atom.0),
                }
            }
            InvalidKnowledgeError::InvalidStatement {
                atom,
                property,
                source,
            } => Self::InvalidStatement {
                atom: JsonAtom(atom.0),
                property: property.into(),
                cause: Box::new((*source).into()),
            },
        }
    }
}

impl From<InvalidObjectError> for JsonInvalidObjectError {
    fn from(value: InvalidObjectError) -> Self {
        match value {
            InvalidObjectError::NotAPropertyConstructor { constructor } => {
                Self::NotAPropertyConstructor {
                    constructor: constructor.into(),
                }
            }
            InvalidObjectError::InvalidConstructor {
                construction,
                source,
            } => Self::InvalidConstructor {
                construction: Object::from(construction).into(),
                cause: Box::new((*source).into()),
            },
            InvalidObjectError::InvalidValue {
                construction,
                source,
            } => Self::InvalidValue {
                construction: Object::from(construction).into(),
                cause: Box::new((*source).into()),
            },
            InvalidObjectError::InvalidCompositeProperty {
                composite,
                property,
                source,
            } => Self::InvalidCompositeProperty {
                composite: Object::from(composite).into(),
                property: property.into(),
                cause: Box::new((*source).into()),
            },
        }
    }
}

impl From<InvalidPropertyError> for JsonInvalidPropertyError {
    fn from(value: InvalidPropertyError) -> Self {
        match value {
            InvalidPropertyError::InvalidObject { property, source } => Self::InvalidObject {
                property: property.into(),
                cause: Box::new((*source).into()),
            },
            InvalidPropertyError::DoesNotBelong { object, property } => Self::DoesNotBelong {
                object: JsonObject::from(Object::from(object)),
                property: property.into(),
            },
            InvalidPropertyError::MissingNonConstructedPropertyConstraint { property } => {
                Self::MissingNonConstructedPropertyConstraint {
                    property: JsonObject::from(Object::from(property)),
                }
            }
            InvalidPropertyError::RejectedByConstraint {
                object,
                property,
                constraint,
            } => Self::RejectedByConstraint {
                object: JsonObject::from(Object::from(object)),
                property: property.into(),
                constraint: constraint.into(),
            },
        }
    }
}
