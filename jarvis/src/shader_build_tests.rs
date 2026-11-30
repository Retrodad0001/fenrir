use super::{determine_rebuild_based_on_stamps, is_output_older_than_source};
use crate::RebuildDecisionKind;

#[test]
fn given_sources_changed_after_failed_rebuild_when_rebuild_is_decided_then_shader_is_rebuilt() {
    const CURRENT_FAILED_SOURCE_NS: i64 = 5_000;
    const CURRENT_NEWEST_SOURCE_NS: i64 = 7_000;
    const CURRENT_OUTPUT_NS: i64 = 4_000;
    let decision = determine_rebuild_based_on_stamps(
        CURRENT_NEWEST_SOURCE_NS,
        CURRENT_OUTPUT_NS,
        Some(CURRENT_FAILED_SOURCE_NS),
    );

    const EXPECTED_DECISION: RebuildDecisionKind = RebuildDecisionKind::Rebuild;
    assert_eq!(
        decision, EXPECTED_DECISION,
        "the decision for sources changed after a failed rebuild should be {EXPECTED_DECISION:?}, it is {decision:?}"
    );
}

#[test]
fn given_missing_output_when_it_is_compared_with_its_source_then_it_is_older() {
    const CURRENT_OUTPUT_NS: i64 = 0;
    const CURRENT_SOURCE_NS: i64 = 5_000;
    let older = is_output_older_than_source(CURRENT_SOURCE_NS, CURRENT_OUTPUT_NS);

    const EXPECTED_OLDER: bool = true;
    assert_eq!(
        older, EXPECTED_OLDER,
        "that a missing output is older than its source should be {EXPECTED_OLDER}, it is {older}"
    );
}

#[test]
fn given_missing_output_without_failed_rebuild_when_rebuild_is_decided_then_shader_is_rebuilt() {
    const CURRENT_NEWEST_SOURCE_NS: i64 = 5_000;
    const CURRENT_OUTPUT_NS: i64 = 0;
    let decision =
        determine_rebuild_based_on_stamps(CURRENT_NEWEST_SOURCE_NS, CURRENT_OUTPUT_NS, None);

    const EXPECTED_DECISION: RebuildDecisionKind = RebuildDecisionKind::Rebuild;
    assert_eq!(
        decision, EXPECTED_DECISION,
        "the decision for a missing output should be {EXPECTED_DECISION:?}, it is {decision:?}"
    );
}

#[test]
fn given_missing_output_without_sources_after_failed_rebuild_when_rebuild_is_decided_then_shader_is_skipped()
 {
    const CURRENT_FAILED_SOURCE_NS: i64 = 0;
    const CURRENT_NEWEST_SOURCE_NS: i64 = 0;
    const CURRENT_OUTPUT_NS: i64 = 0;
    let decision = determine_rebuild_based_on_stamps(
        CURRENT_NEWEST_SOURCE_NS,
        CURRENT_OUTPUT_NS,
        Some(CURRENT_FAILED_SOURCE_NS),
    );

    const EXPECTED_DECISION: RebuildDecisionKind = RebuildDecisionKind::SkipFailed;
    assert_eq!(
        decision, EXPECTED_DECISION,
        "the decision for a missing output without sources after a failed rebuild should be {EXPECTED_DECISION:?}, it is {decision:?}"
    );
}

#[test]
fn given_missing_output_without_sources_when_rebuild_is_decided_then_shader_is_rebuilt() {
    const CURRENT_NEWEST_SOURCE_NS: i64 = 0;
    const CURRENT_OUTPUT_NS: i64 = 0;
    let decision =
        determine_rebuild_based_on_stamps(CURRENT_NEWEST_SOURCE_NS, CURRENT_OUTPUT_NS, None);

    const EXPECTED_DECISION: RebuildDecisionKind = RebuildDecisionKind::Rebuild;
    assert_eq!(
        decision, EXPECTED_DECISION,
        "the decision for a missing output without sources should be {EXPECTED_DECISION:?}, it is {decision:?}"
    );
}

#[test]
fn given_output_newer_than_its_source_when_they_are_compared_then_output_is_not_older() {
    const CURRENT_OUTPUT_NS: i64 = 6_000;
    const CURRENT_SOURCE_NS: i64 = 5_000;
    let older = is_output_older_than_source(CURRENT_SOURCE_NS, CURRENT_OUTPUT_NS);

    const EXPECTED_OLDER: bool = false;
    assert_eq!(
        older, EXPECTED_OLDER,
        "that an output newer than its source is older should be {EXPECTED_OLDER}, it is {older}"
    );
}

#[test]
fn given_sources_unchanged_since_failed_rebuild_when_rebuild_is_decided_then_shader_is_skipped() {
    const CURRENT_FAILED_SOURCE_NS: i64 = 5_000;
    const CURRENT_NEWEST_SOURCE_NS: i64 = 5_000;
    const CURRENT_OUTPUT_NS: i64 = 4_000;
    let decision = determine_rebuild_based_on_stamps(
        CURRENT_NEWEST_SOURCE_NS,
        CURRENT_OUTPUT_NS,
        Some(CURRENT_FAILED_SOURCE_NS),
    );

    const EXPECTED_DECISION: RebuildDecisionKind = RebuildDecisionKind::SkipFailed;
    assert_eq!(
        decision, EXPECTED_DECISION,
        "the decision for sources unchanged since a failed rebuild should be {EXPECTED_DECISION:?}, it is {decision:?}"
    );
}

#[test]
fn given_output_newer_than_its_sources_when_rebuild_is_decided_then_shader_is_not_rebuilt() {
    const CURRENT_FAILED_SOURCE_NS: i64 = 5_000;
    const CURRENT_NEWEST_SOURCE_NS: i64 = 5_000;
    const CURRENT_OUTPUT_NS: i64 = 6_000;
    let decision = determine_rebuild_based_on_stamps(
        CURRENT_NEWEST_SOURCE_NS,
        CURRENT_OUTPUT_NS,
        Some(CURRENT_FAILED_SOURCE_NS),
    );

    const EXPECTED_DECISION: RebuildDecisionKind = RebuildDecisionKind::UpToDate;
    assert_eq!(
        decision, EXPECTED_DECISION,
        "the decision for an output newer than its sources should be {EXPECTED_DECISION:?}, it is {decision:?}"
    );
}
