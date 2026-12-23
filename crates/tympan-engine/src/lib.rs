//! The pipeline: source to report and artifacts, including trying suggested fixes before offering them.
//!
//! So far: the report ([`report`]), the catalogue of codes ([`catalogue`]) and the mapping from
//! kernel findings to diagnostics ([`findings`]). The pipeline itself is not written yet.

pub mod catalogue;
pub mod findings;
pub mod report;
