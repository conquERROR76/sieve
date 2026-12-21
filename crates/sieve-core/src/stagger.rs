use futures_util::stream::{FuturesUnordered, StreamExt};
use std::future::Future;
use std::time::Duration;

/// Give the preferred route a head start. Drop all losing futures on success.
/// A fast failure starts the next attempt immediately.
pub(crate) async fn first<T, F: Future<Output = Option<T>>>(
    attempts: impl IntoIterator<Item = F>,
    delay: Duration,
) -> Option<T> {
    let mut active = FuturesUnordered::new();
    let mut attempts = attempts.into_iter();
    active.push(attempts.next()?);
    for next in attempts {
        match tokio::time::timeout(delay, active.next()).await {
            Ok(Some(Some(value))) => return Some(value),
            _ => active.push(next),
        }
    }
    while let Some(result) = active.next().await {
        if result.is_some() {
            return result;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fast_primary_avoids_extra_traffic() {
        let jobs = [1, 2].into_iter().map(|i| async move {
            assert_eq!(i, 1);
            Some(i)
        });
        assert_eq!(first(jobs, Duration::from_secs(1)).await, Some(1));
    }

    #[tokio::test]
    async fn stalls_do_not_block_fallback() {
        let jobs = [1, 2, 3].into_iter().map(|i| async move {
            match i {
                1 => std::future::pending().await,
                2 => None,
                _ => Some(i),
            }
        });
        let winner = tokio::time::timeout(
            Duration::from_secs(1),
            first(jobs, Duration::from_millis(10)),
        )
        .await;
        assert_eq!(winner.unwrap(), Some(3));
    }
}
