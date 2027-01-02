//! 도메인 객체에서 역참조 색인을 한 번 만들고 조회 결과와 장애를 검증하는 테스트 저장소.

use std::{collections::HashMap, sync::Mutex};

use aevum_memory::{
    Claim, ClaimId, ClaimReadError, ClaimReader, Segment, SegmentId, SegmentReadError,
    SegmentReader, Source, SourceId, SourceReadError, SourceReader,
};

/// 검색 과정에서 저장소에 일괄 조회를 요청한 ID 목록.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Batch {
    Sources(Vec<SourceId>),
    Claims(Vec<ClaimId>),
    Segments(Vec<SegmentId>),
}

#[derive(Default)]
pub(super) struct InMemoryStore {
    batches: Mutex<Vec<Batch>>,
    sources: HashMap<SourceId, Result<Source, SourceReadError>>,
    claims: HashMap<ClaimId, Result<Claim, ClaimReadError>>,
    segments: HashMap<SegmentId, Result<Segment, SegmentReadError>>,
    claims_by_source: HashMap<SourceId, Vec<ClaimId>>,
    segments_by_source: HashMap<SourceId, Vec<SegmentId>>,
    segments_by_claim: HashMap<ClaimId, Vec<SegmentId>>,
}

impl InMemoryStore {
    pub(super) fn new(
        sources: impl IntoIterator<Item = Source>,
        claims: impl IntoIterator<Item = Claim>,
        segments: impl IntoIterator<Item = Segment>,
    ) -> Self {
        let mut store = Self::default();
        for source in sources {
            assert!(store.sources.insert(source.id(), Ok(source)).is_none());
        }
        for claim in claims {
            for link in claim.evidence() {
                assert!(store.sources.contains_key(&link.source_id()));
                store
                    .claims_by_source
                    .entry(link.source_id())
                    .or_default()
                    .push(claim.id());
            }
            assert!(store.claims.insert(claim.id(), Ok(claim)).is_none());
        }
        for segment in segments {
            for &id in segment.sources() {
                assert!(store.sources.contains_key(&id));
                store
                    .segments_by_source
                    .entry(id)
                    .or_default()
                    .push(segment.id());
            }
            for link in segment.claims() {
                assert!(store.claims.contains_key(&link.claim_id()));
                store
                    .segments_by_claim
                    .entry(link.claim_id())
                    .or_default()
                    .push(segment.id());
            }
            assert!(store.segments.insert(segment.id(), Ok(segment)).is_none());
        }
        store
    }

    pub(super) fn take_batches(&self) -> Vec<Batch> {
        std::mem::take(&mut *self.batches.lock().unwrap())
    }

    // 색인 생성 후 참조 누락이나 저장소 장애를 모의한다.
    pub(super) fn set_source_error(&mut self, error: SourceReadError) {
        let (SourceReadError::Unavailable(id) | SourceReadError::StorageFailure(id)) = error;
        self.sources.insert(id, Err(error));
    }

    pub(super) fn set_claim_error(&mut self, error: ClaimReadError) {
        let (ClaimReadError::Unavailable(id) | ClaimReadError::StorageFailure(id)) = error;
        self.claims.insert(id, Err(error));
    }

    pub(super) fn set_segment_error(&mut self, error: SegmentReadError) {
        let (SegmentReadError::Unavailable(id) | SegmentReadError::StorageFailure(id)) = error;
        self.segments.insert(id, Err(error));
    }

    fn checked_segment_ids(&self, ids: &[SegmentId]) -> Result<Vec<SegmentId>, SegmentReadError> {
        let mut result = Vec::new();
        for id in ids {
            match self.segments.get(id) {
                Some(Ok(_)) => result.push(*id),
                Some(Err(error)) => return Err(*error),
                None => return Err(SegmentReadError::Unavailable(*id)),
            }
        }
        Ok(result)
    }
}

impl SourceReader for InMemoryStore {
    async fn read_source(&self, id: SourceId) -> Result<Source, SourceReadError> {
        self.sources
            .get(&id)
            .cloned()
            .unwrap_or(Err(SourceReadError::Unavailable(id)))
    }

    async fn read_sources(&self, ids: &[SourceId]) -> Vec<Result<Source, SourceReadError>> {
        self.batches
            .lock()
            .unwrap()
            .push(Batch::Sources(ids.to_vec()));
        let mut results = Vec::with_capacity(ids.len());
        for &id in ids {
            results.push(self.read_source(id).await);
        }
        results
    }
}

impl ClaimReader for InMemoryStore {
    async fn read_claim(&self, id: ClaimId) -> Result<Claim, ClaimReadError> {
        self.claims
            .get(&id)
            .cloned()
            .unwrap_or(Err(ClaimReadError::Unavailable(id)))
    }

    async fn read_claims(&self, ids: &[ClaimId]) -> Vec<Result<Claim, ClaimReadError>> {
        self.batches
            .lock()
            .unwrap()
            .push(Batch::Claims(ids.to_vec()));
        let mut results = Vec::with_capacity(ids.len());
        for &id in ids {
            results.push(self.read_claim(id).await);
        }
        results
    }

    async fn read_claim_ids_by_source(
        &self,
        id: SourceId,
    ) -> Result<Vec<ClaimId>, SourceReadError> {
        self.read_source(id).await?;
        let mut result = Vec::new();
        for claim_id in self.claims_by_source.get(&id).into_iter().flatten() {
            match self.claims.get(claim_id) {
                Some(Ok(_)) => result.push(*claim_id),
                Some(Err(_)) | None => {
                    return Err(SourceReadError::StorageFailure(id));
                }
            }
        }
        Ok(result)
    }
}

impl SegmentReader for InMemoryStore {
    async fn read_segment(&self, id: SegmentId) -> Result<Segment, SegmentReadError> {
        self.segments
            .get(&id)
            .cloned()
            .unwrap_or(Err(SegmentReadError::Unavailable(id)))
    }

    async fn read_segments(&self, ids: &[SegmentId]) -> Vec<Result<Segment, SegmentReadError>> {
        self.batches
            .lock()
            .unwrap()
            .push(Batch::Segments(ids.to_vec()));
        let mut results = Vec::with_capacity(ids.len());
        for &id in ids {
            results.push(self.read_segment(id).await);
        }
        results
    }

    async fn read_segment_ids_by_source(
        &self,
        id: SourceId,
    ) -> Result<Vec<SegmentId>, SourceReadError> {
        self.read_source(id).await?;
        let ids = self
            .segments_by_source
            .get(&id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        self.checked_segment_ids(ids)
            .map_err(|_| SourceReadError::StorageFailure(id))
    }

    async fn read_segment_ids_by_claim(
        &self,
        id: ClaimId,
    ) -> Result<Vec<SegmentId>, ClaimReadError> {
        self.read_claim(id).await?;
        let ids = self
            .segments_by_claim
            .get(&id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        self.checked_segment_ids(ids)
            .map_err(|_| ClaimReadError::StorageFailure(id))
    }
}
