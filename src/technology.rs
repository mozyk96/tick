//! Registry for explicitly selected optimizations. Order is pipeline order.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Technology {
    Fold,
    Sccp,
    Math,
    Dce,
    PruneFunctions,
    TailCall,
    Memory,
    FastDiv,
    Simd,
}

#[derive(Clone, Copy)]
pub enum Stage {
    Ir,
    Selection,
}

pub struct Pass {
    pub technology: Technology,
    pub name: &'static str,
    pub stage: Stage,
    pub requires_analysis: &'static str,
    pub invalidates: &'static str,
    pub budget: &'static str,
    pub target_requirement: Option<&'static str>,
}

pub const PASSES: &[Pass] = &[
    Pass {
        technology: Technology::Sccp,
        name: "sccp",
        stage: Stage::Ir,
        requires_analysis: "executable-edge and local-constant worklist",
        invalidates: "CFG and liveness",
        budget: "bounded; rewrite after convergence only",
        target_requirement: None,
    },
    Pass {
        technology: Technology::Fold,
        name: "const-fold",
        stage: Stage::Ir,
        requires_analysis: "verified IR; block-local constants",
        invalidates: "CFG and liveness",
        budget: "one expression walk",
        target_requirement: None,
    },
    Pass {
        technology: Technology::Math,
        name: "math-opt",
        stage: Stage::Ir,
        requires_analysis: "verified integer bounds",
        invalidates: "value expressions",
        budget: "one expression walk (shared with const-fold)",
        target_requirement: None,
    },
    Pass {
        technology: Technology::Dce,
        name: "dce",
        stage: Stage::Ir,
        requires_analysis: "CFG reachability and backward liveness",
        invalidates: "liveness and call graph",
        budget: "bounded liveness worklist",
        target_requirement: None,
    },
    Pass {
        technology: Technology::PruneFunctions,
        name: "prune-functions",
        stage: Stage::Ir,
        requires_analysis: "direct-call reachability from entry",
        invalidates: "function indices",
        budget: "one reachable call-graph walk plus remapping",
        target_requirement: None,
    },
    Pass {
        technology: Technology::TailCall,
        name: "tail-call",
        stage: Stage::Selection,
        requires_analysis: "self call in return position; staged arguments",
        invalidates: "none (selection only)",
        budget: "one pattern test per return",
        target_requirement: Some("independent native backend"),
    },
    Pass {
        technology: Technology::Memory,
        name: "memory-opt",
        stage: Stage::Selection,
        requires_analysis: "private hidden-result pointer; direct return",
        invalidates: "none (selection only)",
        budget: "one pattern test per return",
        target_requirement: Some("independent native backend"),
    },
    Pass {
        technology: Technology::FastDiv,
        name: "fast-div",
        stage: Stage::Selection,
        requires_analysis: "unsigned constant divisor and exact rounded-up reciprocal proof",
        invalidates: "none (selection only)",
        budget: "one compile-time reciprocal calculation per candidate",
        target_requirement: Some("independent native backend"),
    },
    Pass {
        technology: Technology::Simd,
        name: "simd",
        stage: Stage::Selection,
        requires_analysis: "adjacent independent integer products",
        invalidates: "none (selection only)",
        budget: "one forward scan per block",
        target_requirement: Some(
            "SSE4.1 or AArch64 Advanced SIMD (i32/u32); AVX-512F/DQ/VL for x86-64 i64/u64",
        ),
    },
];

#[derive(Clone, Copy, Default)]
pub struct Technologies(u16);

impl Technologies {
    pub fn contains(self, technology: Technology) -> bool {
        self.0 & (1 << technology as u8) != 0
    }

    pub fn insert(&mut self, technology: Technology) {
        self.0 |= 1 << technology as u8;
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub(crate) fn legacy(release: bool) -> Self {
        let mut set = Self::default();
        if release {
            for technology in [
                Technology::Fold,
                Technology::Math,
                Technology::Dce,
                Technology::PruneFunctions,
            ] {
                set.insert(technology);
            }
        }
        set
    }
}

#[derive(Default)]
pub(crate) struct Report {
    counts: [usize; 9],
    skips: [Option<&'static str>; 9],
}

impl Report {
    pub fn add(&mut self, technology: Technology, count: usize) {
        self.counts[technology as usize] += count;
    }

    pub fn skip(&mut self, technology: Technology, reason: &'static str) {
        self.skips[technology as usize] = Some(reason);
    }

    pub fn explain(&self, selected: Technologies) -> String {
        let mut lines = Vec::new();
        for pass in PASSES
            .iter()
            .filter(|pass| selected.contains(pass.technology))
        {
            let count = self.counts[pass.technology as usize];
            let stage = match pass.stage {
                Stage::Ir => "IR",
                Stage::Selection => "selection",
            };
            let result = if count == 0 {
                "no eligible sites within this pass's budget and target capabilities".into()
            } else {
                format!("{count} transformations")
            };
            let requires = pass
                .target_requirement
                .map_or(String::new(), |r| format!("; requires {r}"));
            let skip = self.skips[pass.technology as usize]
                .map_or(String::new(), |why| format!("; skipped some work: {why}"));
            lines.push(format!(
                "  --{} ({stage}): {result}{requires}{skip}",
                pass.name
            ));
        }
        if lines.is_empty() {
            return "optimization: no technologies enabled".into();
        }
        format!("optimization:\n{}", lines.join("\n"))
    }
}
