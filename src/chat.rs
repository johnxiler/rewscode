use std::{
    sync::Arc,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

#[derive(Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ChatError {
    Cancelled,
    TestFailure,
}

pub struct TestProvider {
    token_delay: Duration,
}

impl TestProvider {
    pub fn new(token_delay: Duration) -> Self {
        Self { token_delay }
    }

    pub fn stream(
        &self,
        prompt: &str,
        cancellation: &CancellationToken,
        mut emit: impl FnMut(&str),
    ) -> Result<(), ChatError> {
        if prompt.trim() == "fail" {
            return Err(ChatError::TestFailure);
        }

        for token in [
            "Hello", " ", "from", " ", "the", " ", "test", " ", "provider", ".",
        ] {
            if cancellation.is_cancelled() {
                return Err(ChatError::Cancelled);
            }
            emit(token);
            if !self.token_delay.is_zero() {
                thread::sleep(self.token_delay);
            }
        }

        if cancellation.is_cancelled() {
            Err(ChatError::Cancelled)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_deterministic_test_response() {
        let provider = TestProvider::new(Duration::ZERO);
        let cancellation = CancellationToken::default();
        let mut response = String::new();

        provider
            .stream("hello", &cancellation, |chunk| response.push_str(chunk))
            .unwrap();

        assert_eq!(response, "Hello from the test provider.");
    }

    #[test]
    fn reports_provider_failure() {
        let provider = TestProvider::new(Duration::ZERO);
        let cancellation = CancellationToken::default();
        let result = provider.stream("fail", &cancellation, |_| {});

        assert_eq!(result, Err(ChatError::TestFailure));
    }

    #[test]
    fn cancellation_stops_further_chunks() {
        let provider = TestProvider::new(Duration::ZERO);
        let cancellation = CancellationToken::default();
        let mut chunks = Vec::<String>::new();

        let result = provider.stream("hello", &cancellation, |chunk| {
            chunks.push(chunk.to_owned());
            cancellation.cancel();
        });

        assert_eq!(result, Err(ChatError::Cancelled));
        assert_eq!(chunks, ["Hello"]);
    }
}
