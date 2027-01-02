use std::collections::HashSet;

use aevum_memory::{
    ProcessingJob,
    ProcessingStage::{AnalyzeSource, EmbedSource},
    SourceId,
};

// 원문 분석과 임베딩 생성 작업은 각각 지정한 원문 ID, 처리 단계, 파이프라인 버전을 유지한다.
#[test]
fn job_preserves_source_stage_and_pipeline_version() {
    let source_id = SourceId::new(41);
    for stage in [AnalyzeSource, EmbedSource] {
        let job = ProcessingJob::new(source_id, stage, 3);

        assert_eq!(job.source_id(), source_id);
        assert_eq!(job.stage(), stage);
        assert_eq!(job.pipeline_version(), 3);
    }
}

// 같은 원문의 분석과 임베딩 생성은 별개 작업이며 같은 단계, 원문, 버전의 재시도만 중복으로 처리한다.
#[test]
fn job_identity_distinguishes_reprocessing_from_retries() {
    let source_id = SourceId::new(41);
    let other_id = SourceId::new(42);
    let mut jobs = HashSet::new();

    for stage in [AnalyzeSource, EmbedSource] {
        assert!(jobs.insert(ProcessingJob::new(source_id, stage, 3)));
        assert!(!jobs.insert(ProcessingJob::new(source_id, stage, 3)));
        assert!(jobs.insert(ProcessingJob::new(other_id, stage, 3)));
        assert!(jobs.insert(ProcessingJob::new(source_id, stage, 4)));
    }
}
