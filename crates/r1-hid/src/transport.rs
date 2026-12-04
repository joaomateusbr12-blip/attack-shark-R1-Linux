use std::collections::VecDeque;

use r1_protocol::ConnectionMode;

use crate::error::HidError;

/// Abstract HID communication backend (`hidraw`, `rusb`, or `MockTransport`).
pub trait HidTransport {
    fn mode(&self) -> ConnectionMode;
    fn backend_name(&self) -> &'static str;
    fn send_feature_report(&mut self, data: &[u8]) -> Result<(), HidError>;
    fn get_feature_report(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, HidError>;
    fn read_input_report(&mut self, timeout_ms: i32) -> Result<Option<Vec<u8>>, HidError>;
}

/// Deterministic in-memory transport used for unit and integration testing without hardware.
#[derive(Debug)]
pub struct MockTransport {
    pub mode: ConnectionMode,
    pub sent_features: Vec<Vec<u8>>,
    pub feature_responses: VecDeque<Result<Vec<u8>, HidError>>,
    pub input_reports: VecDeque<Result<Option<Vec<u8>>, HidError>>,
    pub fail_next_sends: usize,
}

impl MockTransport {
    /// Create a mock transport for `mode`.
    #[must_use]
    pub fn new(mode: ConnectionMode) -> Self {
        Self {
            mode,
            sent_features: Vec::new(),
            feature_responses: VecDeque::new(),
            input_reports: VecDeque::new(),
            fail_next_sends: 0,
        }
    }

    /// Push a `GetFeature` response onto the queue.
    pub fn push_feature(&mut self, data: Vec<u8>) {
        self.feature_responses.push_back(Ok(data));
    }

    /// Push an input report onto the interrupt IN queue.
    pub fn push_input(&mut self, data: Option<Vec<u8>>) {
        self.input_reports.push_back(Ok(data));
    }
}

impl HidTransport for MockTransport {
    fn mode(&self) -> ConnectionMode {
        self.mode
    }

    fn backend_name(&self) -> &'static str {
        "mock"
    }

    fn send_feature_report(&mut self, data: &[u8]) -> Result<(), HidError> {
        if self.fail_next_sends > 0 {
            self.fail_next_sends -= 1;
            return Err(HidError::Transport(
                "simulated transient send failure".to_owned(),
            ));
        }
        self.sent_features.push(data.to_vec());
        Ok(())
    }

    fn get_feature_report(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, HidError> {
        match self.feature_responses.pop_front() {
            Some(Ok(mut resp)) => {
                if resp.len() < len {
                    resp.resize(len, 0);
                }
                Ok(resp)
            }
            Some(Err(e)) => Err(e),
            None => Err(HidError::Transport(format!(
                "mock had no feature response queued for report 0x{report_id:02x}"
            ))),
        }
    }

    fn read_input_report(&mut self, _timeout_ms: i32) -> Result<Option<Vec<u8>>, HidError> {
        match self.input_reports.pop_front() {
            Some(res) => res,
            None => Ok(None),
        }
    }
}
