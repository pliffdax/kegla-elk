// Copyright (c) 2026 the Kegla authors.
// SPDX-License-Identifier: EPL-2.0

//! The Java platform as elkjs 0.11.1 runs it: Java library classes as emulated by GWT 2.11.0,
//! not as the JDK implements them. Module paths follow the Java packages, so that a ported
//! `import java.util.HashMap;` becomes `use crate::java::util::HashMap;`.

pub mod lang;
pub mod util;
