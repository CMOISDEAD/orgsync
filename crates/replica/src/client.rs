use std::fmt;
use std::time::Duration;

use orgsync_protocol::{MutationEnvelope, MutationResult, PullResponse, PushRequest, PushResponse};
use ureq::Agent;

#[derive(Debug)]
pub enum ClientError {
    Offline(String),
    Server(String),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Offline(message) => write!(f, "server unreachable: {message}"),
            Self::Server(message) => write!(f, "server error: {message}"),
        }
    }
}

impl std::error::Error for ClientError {}

pub struct Client {
    agent: Agent,
    base: String,
    authorization: String,
}

impl Client {
    pub fn new(server: &str, token: &str) -> Self {
        let agent = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .build()
            .new_agent();
        Self {
            agent,
            base: server.trim_end_matches('/').to_string(),
            authorization: format!("Bearer {token}"),
        }
    }

    pub fn push(&self, mutations: &[MutationEnvelope]) -> Result<Vec<MutationResult>, ClientError> {
        let request = PushRequest {
            mutations: mutations.to_vec(),
        };
        let response: PushResponse = self
            .agent
            .post(format!("{}/v1/sync/push", self.base))
            .header("Authorization", &self.authorization)
            .send_json(&request)
            .map_err(classify)?
            .body_mut()
            .read_json()
            .map_err(classify)?;
        if response.results.len() != mutations.len() {
            return Err(ClientError::Server(
                "push returned a mismatched number of results".into(),
            ));
        }
        Ok(response.results)
    }

    pub fn pull(&self, since: i64) -> Result<PullResponse, ClientError> {
        self.agent
            .get(format!("{}/v1/sync/pull", self.base))
            .header("Authorization", &self.authorization)
            .query("since", since.to_string())
            .call()
            .map_err(classify)?
            .body_mut()
            .read_json()
            .map_err(classify)
    }
}

fn classify(error: ureq::Error) -> ClientError {
    match error {
        ureq::Error::StatusCode(401) => ClientError::Server("unauthorized, check the token".into()),
        ureq::Error::StatusCode(code) => ClientError::Server(format!("status {code}")),
        ureq::Error::Io(_)
        | ureq::Error::Timeout(_)
        | ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed => ClientError::Offline(error.to_string()),
        other => ClientError::Server(other.to_string()),
    }
}
