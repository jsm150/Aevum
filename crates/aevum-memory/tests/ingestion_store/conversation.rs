use std::time::UNIX_EPOCH;

use aevum_memory::{
    ConversationContext, Source, SourceId, SourceMetadata, SourceReadError, Speaker,
};

use super::{InMemoryStore, submit};

fn turn(id: u64, thread: &str, seq: u64) -> Source {
    Source::new(
        SourceId::new(id),
        Speaker::User,
        format!("발화 {id}"),
        SourceMetadata {
            thread_id: thread.into(),
            seq,
            said_at: UNIX_EPOCH,
        },
    )
}

async fn conversation(sources: impl IntoIterator<Item = Source>) -> InMemoryStore {
    let store = InMemoryStore::default();
    for source in sources {
        submit(store.at(120), 3, source).await.unwrap();
    }
    store
}

// 수신 순서와 발화 순서가 달라도 같은 스레드에서 열람 가능한 직전 발화만 골라 대화 순서로 반환한다.
#[tokio::test]
async fn recent_sources_follow_thread_order_and_skip_unreadable_turns_before_limiting() {
    let earlier = turn(50, "a", 2);
    let later = turn(20, "a", 4);
    let current = turn(30, "a", 7);
    let store = conversation([
        later.clone(),
        turn(10, "a", 1),
        turn(11, "a", 8),
        turn(12, "b", 6),
        current.clone(),
        turn(13, "a", 6),
        turn(14, "a", 5),
        earlier.clone(),
    ])
    .await;
    store.mark_deleted(SourceId::new(13)).await;
    store.records.lock().await.revoked.insert(SourceId::new(14));
    let before = store.snapshot().await;

    let context = ConversationContext::load(&store, current.id(), 2)
        .await
        .unwrap();

    assert_eq!(context.source(), &current);
    assert_eq!(context.recent_sources(), [earlier, later]);
    assert_eq!(store.snapshot().await, before);
}

// 같은 스레드에 선행 발화가 없으면 다른 스레드에 앞선 발화가 있어도 최근 발화 목록은 비어 있다.
#[tokio::test]
async fn other_threads_cannot_supply_missing_history() {
    let current = turn(2, "a", 2);
    let store = conversation([turn(1, "b", 1), current.clone(), turn(3, "a", 3)]).await;

    let context = ConversationContext::load(&store, current.id(), 3)
        .await
        .unwrap();

    assert_eq!(context.source(), &current);
    assert!(context.recent_sources().is_empty());
}

// 최근 발화 수가 0이면 선행 발화 조회를 건너뛰고 분석 대상 원문만 반환한다.
#[tokio::test]
async fn zero_recent_limit_loads_only_the_analysis_source() {
    let current = turn(2, "a", 2);
    let mut store = conversation([turn(1, "a", 1), current.clone()]).await;
    store.fail_recent = true;

    let context = ConversationContext::load(&store, current.id(), 0)
        .await
        .unwrap();

    assert_eq!(context.source(), &current);
    assert!(context.recent_sources().is_empty());
}

// 분석 대상의 열람 권한이 회수되면 다른 원문이 남아 있어도 문맥을 반환하지 않는다.
#[tokio::test]
async fn unavailable_analysis_source_stops_context_loading() {
    let current = turn(2, "a", 2);
    let store = conversation([turn(1, "a", 1), current.clone()]).await;
    store.records.lock().await.revoked.insert(current.id());

    assert_eq!(
        ConversationContext::load(&store, current.id(), 1).await,
        Err(SourceReadError::Unavailable(current.id()))
    );
}

// 분석 대상이나 최근 발화 조회 중 저장소 장애가 발생하면 부분 문맥을 반환하지 않고 오류를 전달한다.
#[tokio::test]
async fn storage_failures_do_not_produce_partial_context() {
    let current = turn(2, "a", 2);
    let mut store = conversation([turn(1, "a", 1), current.clone()]).await;

    for (fail_read, fail_recent) in [(true, false), (false, true)] {
        store.fail_read = fail_read;
        store.fail_recent = fail_recent;
        assert_eq!(
            ConversationContext::load(&store, current.id(), 1).await,
            Err(SourceReadError::StorageFailure(current.id()))
        );
    }
}
