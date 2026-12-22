// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! How a layout fails: the error elkjs would report, or a limit of the port.

use std::fmt;

/// A failed layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElkError {
    /// A Java exception, as elkjs throws it: GWT gives the JavaScript error the message
    /// `<class name>: <message>` (just the class name when the message is null), and FlowCraft
    /// reports that text.
    Java {
        class: &'static str,
        message: Option<String>,
    },
    /// A JavaScript error elkjs's compiled code raises where Java would not get that far (for
    /// example `Cannot read properties of null (reading 'a')` in `elk.bundled.js`), with its
    /// message.
    Js(String),
    /// An input, option or code path the port does not implement: outside FlowCraft's input
    /// form and option sets. elkjs would not fail here, so this is never an elkjs result.
    Unsupported(String),
}

/// Java exception classes ELK throws on the reached paths.
pub mod class {
    pub const JSON_IMPORT_EXCEPTION: &str = "org.eclipse.elk.graph.json.JsonImportException";
    pub const UNSUPPORTED_GRAPH_EXCEPTION: &str = "org.eclipse.elk.core.UnsupportedGraphException";
    pub const UNSUPPORTED_CONFIGURATION_EXCEPTION: &str =
        "org.eclipse.elk.core.UnsupportedConfigurationException";
    pub const ILLEGAL_ARGUMENT_EXCEPTION: &str = "java.lang.IllegalArgumentException";
    pub const ILLEGAL_STATE_EXCEPTION: &str = "java.lang.IllegalStateException";
    pub const NULL_POINTER_EXCEPTION: &str = "java.lang.NullPointerException";
}

impl ElkError {
    /// A Java exception with a message.
    pub fn java(class: &'static str, message: impl Into<String>) -> Self {
        ElkError::Java {
            class,
            message: Some(message.into()),
        }
    }

    /// `JsonImportException(message)`.
    pub fn json_import(message: impl Into<String>) -> Self {
        Self::java(class::JSON_IMPORT_EXCEPTION, message)
    }

    /// `UnsupportedGraphException(message)`.
    pub fn unsupported_graph(message: impl Into<String>) -> Self {
        Self::java(class::UNSUPPORTED_GRAPH_EXCEPTION, message)
    }

    /// `IllegalArgumentException(message)`.
    pub fn illegal_argument(message: impl Into<String>) -> Self {
        Self::java(class::ILLEGAL_ARGUMENT_EXCEPTION, message)
    }

    /// A limit of the port.
    pub fn unsupported(what: impl Into<String>) -> Self {
        ElkError::Unsupported(what.into())
    }

    /// The `message` of the error elkjs would reject with, as FlowCraft shows it; for
    /// [`ElkError::Unsupported`], a description prefixed with `kegla-elk: `.
    pub fn message(&self) -> String {
        match self {
            ElkError::Java {
                class,
                message: Some(m),
            } => format!("{class}: {m}"),
            ElkError::Java {
                class,
                message: None,
            } => (*class).to_owned(),
            ElkError::Js(m) => m.clone(),
            ElkError::Unsupported(m) => format!("kegla-elk: not supported: {m}"),
        }
    }

    /// Whether elkjs could fail this way (everything but [`ElkError::Unsupported`]).
    pub fn is_elkjs_error(&self) -> bool {
        !matches!(self, ElkError::Unsupported(_))
    }
}

impl fmt::Display for ElkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for ElkError {}
