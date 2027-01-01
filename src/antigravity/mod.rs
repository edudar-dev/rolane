//! Conversations in the Antigravity desktop app. Only one of its sidecars can create them,
//! so rolane queues a job and its own sidecar takes it from there.

pub mod queue;
pub mod setup;
pub mod sidecar;
