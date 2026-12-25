//! Compile-time choice. No local settings, network response, or mutable runtime flag
//! can move an installed stable launcher into the integration channel.
pub const PREVIEW: bool = cfg!(feature = "integration-preview");
pub const PROFILE: &str = if PREVIEW {
    "AtomicIntegration26.4"
} else {
    "Atomic"
};
pub const EXE: &str = if PREVIEW {
    "Atomic-26.4-Preview.exe"
} else {
    "Atomic.exe"
};
pub const TAG: &str = if PREVIEW {
    "atomic-integration-26.4-win-"
} else {
    "atomic-standalone-win-"
};
pub const UPDATE_STORE: &str = if PREVIEW {
    ".atomic-integration-26.4-updates"
} else {
    ".atomic-standalone-updates"
};
pub const TITLE: &str = if PREVIEW {
    concat!("Atomic Preview 26.4 #", env!("ATOMIC_RELEASE_BUILD"))
} else {
    concat!(
        "Atomic ",
        env!("CARGO_PKG_VERSION"),
        " #",
        env!("ATOMIC_RELEASE_BUILD")
    )
};
