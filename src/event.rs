//! The kernel's event vocabulary.
//!
//! Every variant carries integer payloads only, which keeps [`Event`] `Copy`
//! and lets the whole kernel operate without heap allocation.

/// A domain event flowing through a QA / agent-evaluation pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Event {
    /// A new test case was found (e.g. discovered from a spec or crawl).
    TestCaseDiscovered {
        /// Id of the discovered case.
        case_id: u64,
    },
    /// A concrete scenario was generated for a known case.
    ScenarioGenerated {
        /// Id of the parent case.
        case_id: u64,
        /// Id of the generated scenario.
        scenario_id: u64,
    },
    /// Execution of a scenario was requested.
    TestExecutionRequested {
        /// Id of the scenario to execute.
        scenario_id: u64,
    },
    /// A scenario executed and passed.
    TestPassed {
        /// Id of the scenario that passed.
        scenario_id: u64,
    },
    /// A scenario executed and failed, with a machine-readable reason code.
    TestFailed {
        /// Id of the scenario that failed.
        scenario_id: u64,
        /// Machine-readable failure reason code.
        reason_code: u32,
    },
    /// A bug was detected during a scenario, with a severity (0 = lowest).
    BugDetected {
        /// Id of the scenario in which the bug was found.
        scenario_id: u64,
        /// Bug severity (0 = lowest).
        severity: u8,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_variants_construct() {
        let _ = Event::TestCaseDiscovered { case_id: 1 };
        let _ = Event::ScenarioGenerated {
            case_id: 1,
            scenario_id: 2,
        };
        let _ = Event::TestExecutionRequested { scenario_id: 2 };
        let _ = Event::TestPassed { scenario_id: 2 };
        let _ = Event::TestFailed {
            scenario_id: 2,
            reason_code: 7,
        };
        let _ = Event::BugDetected {
            scenario_id: 2,
            severity: 9,
        };
    }

    #[test]
    fn events_compare_by_value() {
        assert_eq!(
            Event::TestPassed { scenario_id: 5 },
            Event::TestPassed { scenario_id: 5 }
        );
        assert_ne!(
            Event::TestPassed { scenario_id: 5 },
            Event::TestPassed { scenario_id: 6 }
        );
    }

    #[test]
    fn event_is_copy() {
        let e = Event::BugDetected {
            scenario_id: 1,
            severity: 3,
        };
        let f = e; // Copy
        assert_eq!(e, f);
    }
}
