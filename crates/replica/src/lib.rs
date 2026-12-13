mod client;
mod edit;
mod state;
mod sync;

pub use client::{Client, ClientError};
pub use edit::EditError;
pub use state::{DocumentState, NodeState, State, StateLock, SyncBusy};
pub use sync::{Exchange, PUSH_BATCH, exchange};

pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

pub fn envelope(mutation: orgsync_protocol::Mutation) -> orgsync_protocol::MutationEnvelope {
    orgsync_protocol::MutationEnvelope {
        mutation_id: new_id(),
        mutation,
    }
}
