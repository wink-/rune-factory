//! Guided multi-step workflow state machine with per-step validation, optional skips, and jump rules.
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    Pending,
    Active,
    Completed,
    Skipped,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepSpec {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub optional: bool,
}

impl StepSpec {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: String::new(),
            optional: false,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Record {
    Untouched,
    Completed,
    Skipped,
    Error,
}

#[derive(Clone, Debug)]
pub struct Stepper {
    steps: Vec<StepSpec>,
    records: Vec<Record>,
    errors: Vec<Option<String>>,
    current: usize,
    finished: bool,
}

impl Stepper {
    pub fn new(steps: Vec<StepSpec>) -> Result<Self, String> {
        if steps.is_empty() {
            return Err("Provide at least one step".into());
        }
        let mut ids = HashSet::new();
        for step in &steps {
            if step.id.trim().is_empty() || step.title.trim().is_empty() {
                return Err("Step ID and title cannot be blank".into());
            }
            if !ids.insert(step.id.as_str()) {
                return Err(format!("Duplicate step ID {}", step.id));
            }
        }
        let n = steps.len();
        Ok(Self {
            steps,
            records: vec![Record::Untouched; n],
            errors: vec![None; n],
            current: 0,
            finished: false,
        })
    }

    pub fn steps(&self) -> &[StepSpec] {
        &self.steps
    }

    pub fn current(&self) -> usize {
        self.current
    }

    pub fn current_step(&self) -> &StepSpec {
        &self.steps[self.current]
    }

    pub fn is_first(&self) -> bool {
        self.current == 0
    }

    pub fn is_last(&self) -> bool {
        self.current + 1 == self.steps.len()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn status(&self, index: usize) -> StepStatus {
        if index >= self.steps.len() {
            return StepStatus::Pending;
        }
        if !self.finished && index == self.current {
            return if self.records[index] == Record::Error {
                StepStatus::Error
            } else {
                StepStatus::Active
            };
        }
        match self.records[index] {
            Record::Completed => StepStatus::Completed,
            Record::Skipped => StepStatus::Skipped,
            Record::Error => StepStatus::Error,
            Record::Untouched => StepStatus::Pending,
        }
    }

    pub fn error(&self, index: usize) -> Option<&str> {
        self.errors.get(index).and_then(|e| e.as_deref())
    }

    pub fn current_error(&self) -> Option<&str> {
        self.error(self.current)
    }

    pub fn completed_count(&self) -> usize {
        self.records
            .iter()
            .filter(|r| matches!(r, Record::Completed | Record::Skipped))
            .count()
    }

    pub fn progress_fraction(&self) -> f32 {
        if self.finished {
            return 1.0;
        }
        self.completed_count() as f32 / self.steps.len() as f32
    }

    /// Any earlier step can be revisited. A forward jump needs every step before the
    /// target completed or skipped, so a failed required step is never left behind.
    pub fn can_jump(&self, index: usize) -> bool {
        if index >= self.steps.len() {
            return false;
        }
        index <= self.current
            || (0..index).all(|i| matches!(self.records[i], Record::Completed | Record::Skipped))
    }

    pub fn clear_error(&mut self) {
        if self.records[self.current] == Record::Error {
            self.records[self.current] = Record::Untouched;
        }
        self.errors[self.current] = None;
    }

    /// Before the wizard finishes, every earlier completed step is validated again in
    /// order. A value changed after its step was completed therefore cannot ship: the
    /// first failing step becomes current, shows its message and returns `Err`. Skipped
    /// optional steps are not checked again; any other unfinished step blocks.
    fn finish_check(
        &mut self,
        validate: &mut impl FnMut(usize) -> Result<(), String>,
    ) -> Result<(), String> {
        for i in 0..self.current {
            let outcome = match self.records[i] {
                Record::Skipped => Ok(()),
                Record::Completed => validate(i),
                Record::Untouched | Record::Error => {
                    Err(format!("{} still needs attention", self.steps[i].title))
                }
            };
            if let Err(msg) = outcome {
                self.records[i] = Record::Error;
                self.errors[i] = Some(msg.clone());
                self.current = i;
                self.finished = false;
                return Err(msg);
            }
        }
        Ok(())
    }

    /// Validate the current step and continue. `Ok(true)` means the final step completed.
    /// On the final step the earlier completed steps are validated again first.
    pub fn advance(
        &mut self,
        mut validate: impl FnMut(usize) -> Result<(), String>,
    ) -> Result<bool, String> {
        if self.is_last() {
            self.finish_check(&mut validate)?;
        }
        match validate(self.current) {
            Err(msg) => {
                self.records[self.current] = Record::Error;
                self.errors[self.current] = Some(msg.clone());
                self.finished = false;
                Err(msg)
            }
            Ok(()) => {
                self.records[self.current] = Record::Completed;
                self.errors[self.current] = None;
                if self.is_last() {
                    self.finished = true;
                    Ok(true)
                } else {
                    self.current += 1;
                    Ok(false)
                }
            }
        }
    }

    /// Leave an optional step unchecked. Required steps must pass `advance`. Skipping
    /// the final step still runs the same check on earlier completed steps, so it is
    /// not a way around validation.
    pub fn skip(
        &mut self,
        mut validate: impl FnMut(usize) -> Result<(), String>,
    ) -> Result<bool, String> {
        if !self.steps[self.current].optional {
            return Err(format!("{} is required", self.steps[self.current].title));
        }
        if self.is_last() {
            self.finish_check(&mut validate)?;
        }
        self.records[self.current] = Record::Skipped;
        self.errors[self.current] = None;
        if self.is_last() {
            self.finished = true;
            return Ok(true);
        }
        self.current += 1;
        Ok(false)
    }

    pub fn back(&mut self) -> bool {
        if self.finished {
            self.finished = false;
            return true;
        }
        if self.current == 0 {
            return false;
        }
        self.current -= 1;
        true
    }

    pub fn jump(&mut self, index: usize) -> Result<(), String> {
        if index >= self.steps.len() {
            return Err("Step index out of range".into());
        }
        if !self.can_jump(index) {
            return Err("Complete each earlier step before continuing".into());
        }
        self.current = index;
        self.finished = false;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.records.fill(Record::Untouched);
        self.errors.fill(None);
        self.current = 0;
        self.finished = false;
    }
}
