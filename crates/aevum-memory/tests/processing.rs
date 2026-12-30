use std::collections::HashSet;

use aevum_memory::{
    ProcessingJob,
    ProcessingStage::{AnalyzeSource, IndexSource},
    SourceId,
};

// 원문 분석 작업을 만들면 대상 원문 ID와 처리 단계, 파이프라인 버전이 그대로 유지된다.
#[test]
fn analysis_job_preserves_source_stage_and_pipeline_version() {
    let source_id = SourceId::new(41);
    let job = ProcessingJob::new(source_id, AnalyzeSource, 3);

    assert_eq!(job.source_id(), source_id);
    assert_eq!(job.stage(), AnalyzeSource);
    assert_eq!(job.pipeline_version(), 3);
}

// 동일한 분석 요청은 한 작업으로 묶이고 원문, 처리 단계, 파이프라인 버전 중 하나라도 다르면 별개로 남는다.
#[test]
fn job_identity_distinguishes_reprocessing_from_retries() {
    let source_id = SourceId::new(41);
    let other_id = SourceId::new(42);
    let mut jobs = HashSet::new();

    assert!(jobs.insert(ProcessingJob::new(source_id, AnalyzeSource, 3)));
    assert!(!jobs.insert(ProcessingJob::new(source_id, AnalyzeSource, 3)));
    assert!(jobs.insert(ProcessingJob::new(other_id, AnalyzeSource, 3)));
    assert!(jobs.insert(ProcessingJob::new(source_id, IndexSource, 3)));
    assert!(jobs.insert(ProcessingJob::new(source_id, AnalyzeSource, 4)));
}
